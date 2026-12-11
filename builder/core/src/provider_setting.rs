//! Change only the provider in the public member file, never the merged private settings.
use crate::{
    error::{Error, Result},
    install_fs::io,
    json::to_python_json,
    member::{Member, ProviderChoice},
};
use serde_json::Value;
use std::{
    fs,
    io::{Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_BYTES: u64 = 1024 * 1024;

/// Preserve every other key in the raw member file, including its order and permission bits.
pub fn set_provider(member_dir: &Path, choice: ProviderChoice) -> Result<()> {
    let path = member_dir.join("member.json");
    let invalid = |message: &str| Error::Invalid(format!("member.json {message}"));
    let metadata = io(&path, fs::symlink_metadata(&path))?;
    if metadata.is_symlink() || !metadata.is_file() {
        return Err(invalid("must be a plain file, not a symlink"));
    }
    // Check the opened file too, and cap the read if it grows after its metadata was read.
    let file = io(
        &path,
        fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path),
    )?;
    let metadata = io(&path, file.metadata())?;
    if !metadata.is_file() {
        return Err(invalid("must be a plain file"));
    }
    if metadata.len() > MAX_BYTES {
        return Err(invalid("must be no larger than 1 MiB"));
    }
    let mut bytes = Vec::new();
    io(&path, file.take(MAX_BYTES + 1).read_to_end(&mut bytes))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(invalid("must be no larger than 1 MiB"));
    }
    let mut value: Value =
        serde_json::from_slice(&bytes).map_err(|_| invalid("must contain valid JSON"))?;
    let object = value
        .as_object_mut()
        .ok_or_else(|| invalid("must be a JSON object"))?;
    object.insert("provider".into(), Value::String(choice.as_str().into()));
    Member::from_value(value.clone(), "member.json")?;
    let text = to_python_json(&value)?;
    write_member(
        &path,
        text.as_bytes(),
        metadata.permissions().mode() & 0o777,
    )
}

fn temporary_name() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!(
        ".member.json.voice-{}-{nanos}-{counter}",
        std::process::id()
    )
}

fn write_member(path: &Path, bytes: &[u8], mode: u32) -> Result<()> {
    let folder = path.parent().expect("member.json has a parent folder");
    let temporary = folder.join(temporary_name());
    let mut file = io(
        &temporary,
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&temporary),
    )?;
    let result = (|| {
        io(&temporary, file.write_all(bytes))?;
        io(
            &temporary,
            file.set_permissions(fs::Permissions::from_mode(mode)),
        )?;
        io(&temporary, file.sync_all())?;
        io(path, fs::rename(&temporary, path))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result?;
    let folder = io(folder, fs::File::open(folder))?;
    let _ = folder.sync_all();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::set_provider;
    use crate::{
        error::Error,
        json::to_python_json,
        member::{ProviderChoice, provider_choice, read_member},
        test_support::{Scratch, config},
    };
    use serde_json::{Value, json};
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
    };

    fn fixture(scratch: &Scratch) -> Value {
        let mut original = config();
        original["future"] = json!({"nested": [1, null, "kept"]});
        fs::write(
            scratch.path().join("member.json"),
            to_python_json(&original).unwrap(),
        )
        .unwrap();
        original
    }

    #[test]
    fn sets_each_choice_and_reads_it_back() {
        let scratch = Scratch::new();
        fixture(&scratch);
        for choice in [ProviderChoice::ClaudeCode, ProviderChoice::SelfHosted] {
            set_provider(scratch.path(), choice).unwrap();
            let member = read_member(&scratch.path().join("member.json")).unwrap();
            assert_eq!(provider_choice(&member), Some(choice));
        }
    }

    #[test]
    fn preserves_the_raw_object_and_order_without_copying_private_values() {
        let scratch = Scratch::new();
        let mut expected = fixture(&scratch);
        let private = br#"{"filters":{"personal":"private-only-filter"},"name":"Private name"}"#;
        fs::write(scratch.path().join("private.json"), private).unwrap();
        set_provider(scratch.path(), ProviderChoice::SelfHosted).unwrap();
        expected["provider"] = json!("self-hosted");
        let path = scratch.path().join("member.json");
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            to_python_json(&expected).unwrap()
        );
        assert_eq!(
            fs::read(scratch.path().join("private.json")).unwrap(),
            private
        );
        set_provider(scratch.path(), ProviderChoice::ClaudeCode).unwrap();
        expected["provider"] = json!("claude-code");
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            to_python_json(&expected).unwrap()
        );
    }

    #[test]
    fn refuses_a_symlink_without_changing_its_target() {
        let scratch = Scratch::new();
        fixture(&scratch);
        let path = scratch.path().join("member.json");
        let target = scratch.path().join("original.json");
        fs::rename(&path, &target).unwrap();
        let before = fs::read(&target).unwrap();
        symlink(&target, &path).unwrap();
        assert!(matches!(
            set_provider(scratch.path(), ProviderChoice::ClaudeCode),
            Err(Error::Invalid(_))
        ));
        assert!(fs::symlink_metadata(&path).unwrap().is_symlink());
        assert_eq!(fs::read(target).unwrap(), before);
    }

    #[test]
    fn refuses_non_objects_bad_json_and_invalid_members_without_writing() {
        let scratch = Scratch::new();
        let path = scratch.path().join("member.json");
        for text in ["[]", "null", "1", "{", "{}"] {
            fs::write(&path, text).unwrap();
            assert!(
                matches!(
                    set_provider(scratch.path(), ProviderChoice::ClaudeCode),
                    Err(Error::Invalid(_))
                ),
                "{text}"
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
    }

    #[test]
    fn refuses_a_non_file_without_replacing_it() {
        let scratch = Scratch::new();
        let path = scratch.path().join("member.json");
        fs::create_dir(&path).unwrap();
        assert!(matches!(
            set_provider(scratch.path(), ProviderChoice::ClaudeCode),
            Err(Error::Invalid(_))
        ));
        assert!(path.is_dir());
    }

    #[test]
    fn refuses_oversize_but_accepts_exactly_one_mib() {
        let scratch = Scratch::new();
        fixture(&scratch);
        let path = scratch.path().join("member.json");
        let mut bytes = fs::read(&path).unwrap();
        bytes.resize(1024 * 1024, b' ');
        fs::write(&path, &bytes).unwrap();
        set_provider(scratch.path(), ProviderChoice::ClaudeCode).unwrap();
        bytes.push(b' ');
        fs::write(&path, &bytes).unwrap();
        assert!(matches!(
            set_provider(scratch.path(), ProviderChoice::SelfHosted),
            Err(Error::Invalid(_))
        ));
        assert_eq!(fs::read(path).unwrap(), bytes);
    }

    #[test]
    fn temporary_name_uses_the_member_sweep_prefix_and_is_unique() {
        let first = super::temporary_name();
        assert!(first.starts_with(".member.json.voice-"));
        assert_ne!(first, super::temporary_name());
    }

    #[test]
    fn leaves_no_member_or_claude_temporary_files() {
        let scratch = Scratch::new();
        fixture(&scratch);
        set_provider(scratch.path(), ProviderChoice::ClaudeCode).unwrap();
        for entry in fs::read_dir(scratch.path()).unwrap() {
            let name = entry.unwrap().file_name();
            let name = name.to_str().unwrap();
            assert!(!name.starts_with(".member.json.voice-"));
            assert!(!name.starts_with(".CLAUDE.md.voice-"));
        }
    }

    #[test]
    fn an_existing_claude_temporary_file_does_not_block_the_member_write() {
        let scratch = Scratch::new();
        fixture(&scratch);
        let temporary = scratch
            .path()
            .join(format!(".CLAUDE.md.voice-{}", std::process::id()));
        fs::write(&temporary, "kept").unwrap();
        set_provider(scratch.path(), ProviderChoice::SelfHosted).unwrap();
        assert_eq!(fs::read_to_string(temporary).unwrap(), "kept");
        assert_eq!(
            provider_choice(&read_member(&scratch.path().join("member.json")).unwrap()),
            Some(ProviderChoice::SelfHosted)
        );
    }

    #[test]
    fn preserves_permission_bits() {
        let scratch = Scratch::new();
        fixture(&scratch);
        let path = scratch.path().join("member.json");
        for mode in [0o644, 0o600] {
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
            set_provider(scratch.path(), ProviderChoice::ClaudeCode).unwrap();
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                mode
            );
        }
    }
}
