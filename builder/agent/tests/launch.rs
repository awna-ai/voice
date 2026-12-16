use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use voice_agent::{claude::SignIn, sandbox, text};
use voice_core::error::Error;

const SIGN_IN_LINK: &str = "https://claude.com/cai/oauth/authorize?code=true&client_id=9d1c250a-e61b-44d9-88ed-5944d1962f5e&response_type=code&redirect_uri=http%3A%2F%2Flocalhost%3A59244%2Fcallback&scope=user%3Aprofile&code_challenge=x&code_challenge_method=S256&state=y";

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "voice-launch-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        // Private, as Voice's app folder is: on Linux the profile's parent must be (VL1.3a).
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        }
        Self(fs::canonicalize(path).unwrap())
    }

    fn program(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn invalid<T>(result: voice_core::error::Result<T>, message: &str) {
    assert!(matches!(result, Err(Error::Invalid(ref found)) if found == message));
}

#[test]
fn valid_links_have_only_the_two_sign_in_pages_and_safe_ascii() {
    for prefix in [
        "https://claude.com/cai/oauth/authorize?",
        "https://claude.ai/oauth/authorize?",
    ] {
        let good = SIGN_IN_LINK.replace("https://claude.com/cai/oauth/authorize?", prefix);
        assert!(sandbox::valid_link(&good, SignIn::Subscription));
        assert!(!sandbox::valid_link(prefix, SignIn::Subscription));
        let exact = format!("{good}{}", "a".repeat(sandbox::MAX_LINK - good.len()));
        assert!(sandbox::valid_link(&exact, SignIn::Subscription));
        assert!(!sandbox::valid_link(
            &format!("{exact}a"),
            SignIn::Subscription
        ));
        for byte in 0..=255_u8 {
            if !(0x21..=0x7e).contains(&byte) || b"\"<>\\^`{|}".contains(&byte) {
                let link = format!("{good}{}", char::from(byte));
                assert!(
                    !sandbox::valid_link(&link, SignIn::Subscription),
                    "accepted byte {byte}"
                );
            }
        }
    }
    for link in [
        "",
        " ",
        "\t",
        "http://claude.com/cai/oauth/authorize?a",
        "https://claude.com.example/cai/oauth/authorize?a",
        "https://claude.com/cai/oauth/authorize@x?a",
        "https://claude.com/cai/oauth/authorizex?a",
        "https://claude.com/cai/oauth/authorize",
        "https://claude.ai.example/oauth/authorize?a",
        "https://claude.ai/oauth/authorize@x?a",
        "https://claude.ai/oauth/authorizex?a",
    ] {
        let link = link.replace(
            "?a",
            &format!("?{}", SIGN_IN_LINK.split_once('?').unwrap().1),
        );
        assert!(
            !sandbox::valid_link(&link, SignIn::Subscription),
            "accepted {link:?}"
        );
    }
}

#[test]
fn sign_in_query_keys_are_plain_and_nonempty() {
    assert!(sandbox::valid_link(SIGN_IN_LINK, SignIn::Subscription));
    let accepted: Vec<_> = [
        "&client%5Fid=other",
        "&redirect%5Furi=https%3A%2F%2Fexample.com%2Fcallback",
        "&=x",
        "&client_id+=other",
    ]
    .into_iter()
    .filter(|suffix| sandbox::valid_link(&format!("{SIGN_IN_LINK}{suffix}"), SignIn::Subscription))
    .collect();
    assert!(accepted.is_empty(), "accepted query keys: {accepted:?}");
}

#[test]
fn sign_in_requires_the_claude_code_client_and_local_callback() {
    for port in ["1", "65535"] {
        assert!(sandbox::valid_link(
            &SIGN_IN_LINK.replace("59244", port),
            SignIn::Subscription
        ));
    }
    assert!(sandbox::valid_link(
        &SIGN_IN_LINK.replace("code=true", "code=a+b=c"),
        SignIn::Subscription
    ));
    assert!(sandbox::valid_link(
        &SIGN_IN_LINK.replace("response_type=code", "response_type=%63ode"),
        SignIn::Subscription
    ));
    let mut invalid = vec![
        SIGN_IN_LINK.replace("9d1c250a-e61b-44d9-88ed-5944d1962f5e", "other"),
        format!("{SIGN_IN_LINK}&client_id=other"),
        format!("{SIGN_IN_LINK}&response_type=code"),
        format!("{SIGN_IN_LINK}&redirect_uri=http%3A%2F%2Flocalhost%3A1%2Fcallback"),
        format!("{SIGN_IN_LINK}&state=z"),
        SIGN_IN_LINK.replace(
            "&redirect_uri=http%3A%2F%2Flocalhost%3A59244%2Fcallback",
            "",
        ),
        SIGN_IN_LINK.replace("&client_id=9d1c250a-e61b-44d9-88ed-5944d1962f5e", ""),
        SIGN_IN_LINK.replace("&response_type=code", ""),
        SIGN_IN_LINK.replace("response_type=code", "response_type=token"),
        format!("{SIGN_IN_LINK}&broken"),
        format!("{SIGN_IN_LINK}#fragment"),
    ];
    for callback in [
        "https://example.com/callback",
        "http://localhost.example.com:1/callback",
        "http://localhost:0/callback",
        "http://localhost:65536/callback",
        "http://localhost:1/callback/x",
        "http://127.0.0.1:1/callback",
        "http://localhost:01/callback",
        "http://localhost:000001/callback",
        "http://localhost:+1/callback",
        "http://localhost:/callback",
    ] {
        invalid.push(SIGN_IN_LINK.replace("http%3A%2F%2Flocalhost%3A59244%2Fcallback", callback));
    }
    for escape in ["%", "%2", "%GG"] {
        invalid.push(format!("{SIGN_IN_LINK}&extra={escape}"));
    }
    for link in invalid {
        assert!(
            !sandbox::valid_link(&link, SignIn::Subscription),
            "accepted {link}"
        );
    }
}

/// A 20-byte ELF header: class, data order, type and machine.
#[cfg(target_os = "linux")]
fn elf(class: u8, data: u8, kind: u16, machine: u16) -> Vec<u8> {
    let mut header = vec![0; 20];
    header[..4].copy_from_slice(b"\x7fELF");
    header[4] = class;
    header[5] = data;
    header[6] = 1;
    header[16..18].copy_from_slice(&kind.to_le_bytes());
    header[18..20].copy_from_slice(&machine.to_le_bytes());
    header
}

#[test]
fn resolves_only_native_regular_programs() {
    let scratch = Scratch::new();
    let plain = vec![
        ("script", b"#!/bin/sh\nexit 0\n".to_vec()),
        ("short", b"xx".to_vec()),
        ("empty", b"".to_vec()),
        ("elf", b"\x7fELF".to_vec()),
        ("other", b"abcd".to_vec()),
    ];
    let mach_o = vec![
        ("macho", b"\xcf\xfa\xed\xfe".to_vec()),
        ("universal", b"\xca\xfe\xba\xbe".to_vec()),
        ("universal64", b"\xca\xfe\xba\xbf".to_vec()),
    ];
    #[cfg(not(target_os = "linux"))]
    let (refused, accepted) = (plain, mach_o);
    #[cfg(target_os = "linux")]
    let (refused, accepted) = {
        let (own, other) = if cfg!(target_arch = "x86_64") {
            (62, 183)
        } else {
            (183, 62)
        };
        let mut refused = plain;
        refused.extend(mach_o);
        refused.extend([
            ("other-machine", elf(2, 1, 2, other)),
            ("32-bit", elf(1, 1, 2, own)),
            ("big-endian", elf(2, 2, 2, own)),
            ("relocatable", elf(2, 1, 1, own)),
        ]);
        (
            refused,
            vec![
                ("executable", elf(2, 1, 2, own)),
                ("shared", elf(2, 1, 3, own)),
            ],
        )
    };
    for (name, bytes) in &refused {
        invalid(
            sandbox::resolve_program(&scratch.program(name, bytes)),
            text::NOT_NATIVE,
        );
    }
    for (name, bytes) in &accepted {
        let program = scratch.program(name, bytes);
        assert_eq!(sandbox::resolve_program(&program).unwrap(), program);
    }
    invalid(
        sandbox::resolve_program(&scratch.0.join("missing")),
        text::DOES_NOT_RUN,
    );
    invalid(sandbox::resolve_program(&scratch.0), text::DOES_NOT_RUN);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let program = scratch.program("not-executable", &accepted[0].1);
        fs::set_permissions(&program, fs::Permissions::from_mode(0o600)).unwrap();
        invalid(sandbox::resolve_program(&program), text::DOES_NOT_RUN);
    }
}

#[test]
fn runs_live_beside_the_profile() {
    assert_eq!(
        sandbox::runs_folder(&PathBuf::from("app/profile")),
        PathBuf::from("app/runs")
    );
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
#[test]
fn unsupported_platform_does_nothing_even_for_invalid_inputs() {
    let scratch = Scratch::new();
    invalid(
        sandbox::Launch::new(
            &scratch.0.join("missing"),
            &scratch.0.join("profile"),
            &scratch.0,
            sandbox::RunFolder::Fresh,
            0,
            true,
        ),
        text::MAC_ONLY,
    );
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 0);
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod native {
    use super::*;
    use sandbox::{Launch, Link, RunFolder};
    #[cfg(target_os = "macos")]
    use std::os::unix::fs::MetadataExt;
    use std::{
        collections::BTreeMap,
        ffi::OsString,
        io::Write,
        os::unix::fs::{PermissionsExt, symlink},
        path::Path,
        process::Command,
    };

    /// The sandbox program this computer's launches run.
    #[cfg(target_os = "macos")]
    const SANDBOX: &str = sandbox::SANDBOX_EXEC;
    #[cfg(target_os = "linux")]
    const SANDBOX: &str = sandbox::BWRAP;

    const HELPER: &str =
        "#!/bin/bash\numask 077\nprintf '%s\\n' \"$1\" > \"${0%/*}/sign-in-link\"\n";

    fn private(path: &Path) {
        fs::create_dir(path).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }

    fn profile(scratch: &Scratch) -> PathBuf {
        let profile = scratch.0.join("profile");
        private(&profile);
        profile
    }

    fn launch(profile: &Path, home: &Path, run: RunFolder<'_>, sign_in: bool) -> Launch {
        Launch::new(Path::new("/bin/ls"), profile, home, run, 4321, sign_in).unwrap()
    }

    #[test]
    fn concurrent_launches_create_distinct_fresh_run_folders() {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        assert!(!sandbox::runs_folder(&profile).exists());
        let barrier = std::sync::Barrier::new(16);
        let launches = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..16)
                .map(|_| {
                    scope.spawn(|| {
                        barrier.wait();
                        Launch::new(
                            Path::new("/bin/ls"),
                            &profile,
                            &scratch.0,
                            RunFolder::Fresh,
                            4321,
                            false,
                        )
                    })
                })
                .collect();
            threads
                .into_iter()
                .map(|thread| thread.join().unwrap().unwrap())
                .collect::<Vec<_>>()
        });
        let folders: std::collections::BTreeSet<_> =
            launches.iter().map(|launch| launch.run_folder()).collect();
        assert_eq!(folders.len(), 16);
    }

    #[cfg(feature = "test-stubs")]
    #[test]
    fn scripts_run_directly_with_the_native_launch_environment() {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let script = scratch.program("script", b"#!/bin/sh\nexit 0\n");
        let direct =
            Launch::new(&script, &profile, &scratch.0, RunFolder::Fresh, 4322, false).unwrap();
        let native = launch(&profile, &scratch.0, RunFolder::Fresh, false);
        let command = direct.command(&["x"]);
        assert_eq!(command.get_program(), script.as_os_str());
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["--setting-sources", "project,local", "x"]
        );
        assert_eq!(command.get_current_dir(), Some(direct.run_folder()));
        let native_command = native.command(&["x"]);
        assert_eq!(native_command.get_program(), SANDBOX);
        let environment = |command: &Command| {
            command
                .get_envs()
                .filter(|(name, _)| {
                    !["CLAUDE_CODE_TMPDIR", "TMPDIR", "HTTPS_PROXY", "https_proxy"]
                        .iter()
                        .any(|skip| name == skip)
                })
                .map(|(name, value)| (name.to_owned(), value.map(ToOwned::to_owned)))
                .collect::<Vec<_>>()
        };
        assert!(environment(&command) == environment(&native_command));
        invalid(sandbox::resolve_program(&script), text::NOT_NATIVE);
    }

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn refuses_a_folder_another_account_owns() {
        let folder = Path::new("/private/var/audit");
        let metadata = fs::metadata(folder).unwrap();
        if metadata.uid() != 0
            || metadata.permissions().mode() & 0o777 != 0o700
            || sandbox::has_acl(folder).unwrap()
        {
            eprintln!("launch: skipped, /private/var/audit is not a root-owned private folder");
            return;
        }
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                &profile,
                &scratch.0,
                RunFolder::Given(folder),
                4321,
                false,
            ),
            text::RUN_FOLDER_FAILED,
        );
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                folder,
                &scratch.0,
                RunFolder::Fresh,
                4321,
                false,
            ),
            text::PROFILE_FAILED,
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn refuses_a_fresh_run_parent_with_a_non_inheritable_acl() {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let runs = sandbox::runs_folder(&profile);
        private(&runs);
        let output = Command::new("/bin/chmod")
            .args(["+a", "everyone allow list"])
            .arg(&runs)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                &profile,
                &scratch.0,
                RunFolder::Fresh,
                4321,
                false,
            ),
            text::RUN_FOLDER_FAILED,
        );
        assert_eq!(fs::read_dir(&runs).unwrap().count(), 0);
        let output = Command::new("/bin/chmod")
            .arg("-N")
            .arg(&runs)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        drop(launch(&profile, &scratch.0, RunFolder::Fresh, false));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn refuses_a_fresh_run_that_inherits_an_acl() {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let runs = sandbox::runs_folder(&profile);
        private(&runs);
        let output = Command::new("/bin/chmod")
            .args([
                "+a",
                "everyone allow list,search,add_file,file_inherit,directory_inherit",
            ])
            .arg(&runs)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                &profile,
                &scratch.0,
                RunFolder::Fresh,
                4321,
                false,
            ),
            text::RUN_FOLDER_FAILED,
        );
        assert_eq!(fs::read_dir(&runs).unwrap().count(), 0);
        let output = Command::new("/bin/chmod")
            .arg("-N")
            .arg(&runs)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        drop(launch(&profile, &scratch.0, RunFolder::Fresh, false));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn refuses_a_profile_with_an_acl_until_it_is_removed() {
        refuses_a_folder_with_an_acl(true);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn refuses_a_given_run_with_an_acl_until_it_is_removed() {
        refuses_a_folder_with_an_acl(false);
    }

    #[cfg(target_os = "macos")]
    fn refuses_a_folder_with_an_acl(on_profile: bool) {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let given = scratch.0.join("given");
        private(&given);
        let folder = if on_profile { &profile } else { &given };
        let output = Command::new("/bin/chmod")
            .args(["+a", "everyone allow list"])
            .arg(folder)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert_eq!(mode(folder), 0o700);
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                &profile,
                &scratch.0,
                RunFolder::Given(&given),
                4321,
                false,
            ),
            if on_profile {
                text::PROFILE_FAILED
            } else {
                text::RUN_FOLDER_FAILED
            },
        );
        let output = Command::new("/bin/chmod")
            .arg("-N")
            .arg(folder)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        drop(launch(
            &profile,
            &scratch.0,
            RunFolder::Given(&given),
            false,
        ));
    }

    #[test]
    fn sign_in_removes_an_old_link_file() {
        sign_in_removes_an_old_link(false);
    }

    #[test]
    fn sign_in_removes_an_old_link_symlink_without_touching_its_target() {
        sign_in_removes_an_old_link(true);
    }

    fn sign_in_removes_an_old_link(linked: bool) {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let given = scratch.0.join("given");
        private(&given);
        let target = scratch.0.join("target");
        let bytes = format!("{SIGN_IN_LINK}\n");
        fs::write(&target, &bytes).unwrap();
        let link = given.join(sandbox::LINK);
        if linked {
            symlink(&target, &link).unwrap();
        } else {
            fs::write(&link, &bytes).unwrap();
        }
        let launch = launch(&profile, &scratch.0, RunFolder::Given(&given), true);
        assert_eq!(launch.sign_in_link(SignIn::Subscription), Link::NotYet);
        assert!(fs::symlink_metadata(link).is_err());
        assert_eq!(fs::read(target).unwrap(), bytes.as_bytes());
    }

    #[test]
    fn real_native_program_and_its_symlink_resolve() {
        let scratch = Scratch::new();
        let native = fs::canonicalize("/bin/ls").unwrap();
        assert_eq!(
            sandbox::resolve_program(Path::new("/bin/ls")).unwrap(),
            native
        );
        let link = scratch.0.join("linked-program");
        symlink("/bin/ls", &link).unwrap();
        assert_eq!(sandbox::resolve_program(&link).unwrap(), native);
    }

    #[test]
    fn fresh_runs_are_private_unique_and_removed_while_given_runs_stay() {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let first = launch(&profile, &scratch.0, RunFolder::Fresh, false);
        let run = first.run_folder().to_owned();
        assert_eq!(run.parent().unwrap(), sandbox::runs_folder(&profile));
        assert_eq!(mode(run.parent().unwrap()), 0o700);
        assert_eq!(mode(&run), 0o700);
        let second = launch(&profile, &scratch.0, RunFolder::Fresh, false);
        assert_ne!(run, second.run_folder());
        let parts = |path: &Path| {
            path.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .split('-')
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let first_name = parts(&run);
        let second_name = parts(second.run_folder());
        assert_eq!(first_name.len(), 3);
        assert_eq!(first_name[0], std::process::id().to_string());
        assert_ne!(first_name[1], second_name[1]);
        assert!(first_name[1].parse::<u64>().is_ok());
        assert!(first_name[2].parse::<u128>().unwrap() > 0);
        assert!(!run.join(sandbox::HELPER).exists());
        drop(first);
        assert!(!run.exists());
        assert!(second.run_folder().is_dir());
        let given = scratch.0.join("given");
        private(&given);
        drop(launch(
            &profile,
            &scratch.0,
            RunFolder::Given(&given),
            false,
        ));
        assert!(given.is_dir());
    }

    #[test]
    fn given_runs_remove_sign_in_files_and_can_sign_in_again() {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let given = scratch.0.join("given");
        private(&given);
        let kept = given.join("kept");
        fs::write(&kept, "canary").unwrap();
        let target = scratch.0.join("target");
        fs::write(&target, "canary").unwrap();
        for linked in [false, true] {
            let launch = launch(&profile, &scratch.0, RunFolder::Given(&given), true);
            let helper = given.join(sandbox::HELPER);
            let link = given.join(sandbox::LINK);
            assert_eq!(fs::read(&helper).unwrap(), HELPER.as_bytes());
            if linked {
                fs::remove_file(&helper).unwrap();
                symlink(&target, &helper).unwrap();
                symlink(&target, &link).unwrap();
            } else {
                fs::write(&link, format!("{SIGN_IN_LINK}\n")).unwrap();
            }
            drop(launch);
            assert!(given.is_dir());
            assert!(fs::symlink_metadata(helper).is_err());
            assert!(fs::symlink_metadata(link).is_err());
            assert_eq!(fs::read(&kept).unwrap(), b"canary");
            assert_eq!(fs::read(&target).unwrap(), b"canary");
        }
    }

    #[test]
    fn plain_given_runs_leave_another_launchs_sign_in_files_alone() {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let given = scratch.0.join("given");
        private(&given);
        let sign_in = launch(&profile, &scratch.0, RunFolder::Given(&given), true);
        let plain = launch(&profile, &scratch.0, RunFolder::Given(&given), false);
        let helper = given.join(sandbox::HELPER);
        let link = given.join(sandbox::LINK);
        let link_bytes = format!("{SIGN_IN_LINK}\n");
        fs::write(&link, &link_bytes).unwrap();

        drop(plain);
        assert!(helper.is_file());
        assert!(link.is_file());
        assert_eq!(fs::read(&helper).unwrap(), HELPER.as_bytes());
        assert_eq!(fs::read(&link).unwrap(), link_bytes.as_bytes());

        drop(sign_in);
        assert!(!helper.exists());
        assert!(!link.exists());
        assert!(given.is_dir());
    }

    #[test]
    fn refuses_a_symlink_in_place_of_the_profile() {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let link = scratch.0.join("profile-link");
        symlink(&profile, &link).unwrap();
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                &link,
                &scratch.0,
                RunFolder::Fresh,
                4321,
                false,
            ),
            text::PROFILE_FAILED,
        );
        assert!(!sandbox::runs_folder(&profile).exists());
    }

    #[test]
    fn refuses_a_symlink_in_place_of_a_given_run() {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let given = scratch.0.join("given");
        private(&given);
        let link = scratch.0.join("run-link");
        symlink(&given, &link).unwrap();
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                &profile,
                &scratch.0,
                RunFolder::Given(&link),
                4321,
                false,
            ),
            text::RUN_FOLDER_FAILED,
        );
        assert_eq!(fs::read_dir(given).unwrap().count(), 0);
    }

    #[test]
    fn refuses_bad_inputs_in_order_before_creating_a_run() {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        invalid(
            Launch::new(
                Path::new("missing"),
                &profile,
                &scratch.0,
                RunFolder::Fresh,
                0,
                false,
            ),
            "the proxy port must be set",
        );
        let script = scratch.program("not-native", b"plain text\n");
        invalid(
            Launch::new(&script, &profile, &scratch.0, RunFolder::Fresh, 4321, false),
            text::NOT_NATIVE,
        );
        assert!(!sandbox::runs_folder(&profile).exists());
        fs::set_permissions(&profile, fs::Permissions::from_mode(0o755)).unwrap();
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                &profile,
                &scratch.0,
                RunFolder::Fresh,
                4321,
                false,
            ),
            text::PROFILE_FAILED,
        );
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
        for path in [&scratch.0.join("missing"), &script] {
            invalid(
                Launch::new(
                    Path::new("/bin/ls"),
                    path,
                    &scratch.0,
                    RunFolder::Fresh,
                    4321,
                    false,
                ),
                text::PROFILE_FAILED,
            );
        }
    }

    #[test]
    fn tightens_the_runs_parent_and_refuses_a_link_or_file_in_its_place() {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let runs = sandbox::runs_folder(&profile);
        fs::create_dir(&runs).unwrap();
        fs::set_permissions(&runs, fs::Permissions::from_mode(0o755)).unwrap();
        drop(launch(&profile, &scratch.0, RunFolder::Fresh, false));
        assert_eq!(mode(&runs), 0o700);
        fs::remove_dir(&runs).unwrap();
        symlink(&scratch.0, &runs).unwrap();
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                &profile,
                &scratch.0,
                RunFolder::Fresh,
                4321,
                false,
            ),
            text::RUN_FOLDER_FAILED,
        );
        fs::remove_file(&runs).unwrap();
        fs::write(&runs, "file").unwrap();
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                &profile,
                &scratch.0,
                RunFolder::Fresh,
                4321,
                false,
            ),
            text::RUN_FOLDER_FAILED,
        );
    }

    #[test]
    fn given_runs_must_be_private_directories_and_helpers_never_replace_files() {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let given = scratch.0.join("given");
        private(&given);
        fs::set_permissions(&given, fs::Permissions::from_mode(0o755)).unwrap();
        let file = scratch.program("not-a-folder", b"file");
        for path in [&given, &scratch.0.join("missing"), &file] {
            invalid(
                Launch::new(
                    Path::new("/bin/ls"),
                    &profile,
                    &scratch.0,
                    RunFolder::Given(path),
                    4321,
                    false,
                ),
                text::RUN_FOLDER_FAILED,
            );
        }
        fs::set_permissions(&given, fs::Permissions::from_mode(0o700)).unwrap();
        let helper = given.join(sandbox::HELPER);
        fs::write(&helper, "keep").unwrap();
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                &profile,
                &scratch.0,
                RunFolder::Given(&given),
                4321,
                true,
            ),
            text::RUN_FOLDER_FAILED,
        );
        assert_eq!(fs::read(&helper).unwrap(), b"keep");
        fs::remove_file(&helper).unwrap();
        let outside = scratch.0.join("outside");
        fs::write(&outside, "keep").unwrap();
        symlink(&outside, &helper).unwrap();
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                &profile,
                &scratch.0,
                RunFolder::Given(&given),
                4321,
                true,
            ),
            text::RUN_FOLDER_FAILED,
        );
        assert_eq!(fs::read(outside).unwrap(), b"keep");
    }

    fn expected_environment(
        launch: &Launch,
        profile: &Path,
        home: &Path,
        sign_in: bool,
    ) -> BTreeMap<OsString, OsString> {
        let run = launch.run_folder();
        let lang = std::env::var("LANG")
            .ok()
            .filter(|lang| {
                !lang.is_empty()
                    && lang.len() <= 64
                    && lang
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_.@-".contains(&b))
            })
            .unwrap_or_else(|| "en_US.UTF-8".into());
        let mut env: BTreeMap<OsString, OsString> = [
            ("HOME", home.as_os_str().to_owned()),
            ("PATH", "/usr/bin:/bin:/usr/sbin:/sbin".into()),
            ("LANG", lang.into()),
            ("CLAUDE_CONFIG_DIR", profile.as_os_str().to_owned()),
            ("CLAUDE_CODE_TMPDIR", run.as_os_str().to_owned()),
            ("TMPDIR", format!("{}/", run.display()).into()),
            ("HTTPS_PROXY", "http://127.0.0.1:4321".into()),
            ("https_proxy", "http://127.0.0.1:4321".into()),
            ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1".into()),
            ("DISABLE_AUTOUPDATER", "1".into()),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v))
        .collect();
        #[cfg(target_os = "linux")]
        env.insert(
            "ANTHROPIC_CONFIG_DIR".into(),
            profile.join("anthropic").into_os_string(),
        );
        let output = Command::new("/usr/bin/id").arg("-un").output().unwrap();
        assert!(output.status.success());
        let login = String::from_utf8(output.stdout).unwrap();
        let login = login.trim_end_matches('\n');
        env.insert("USER".into(), login.into());
        env.insert("LOGNAME".into(), login.into());
        if sign_in {
            env.insert("BROWSER".into(), run.join(sandbox::HELPER).into_os_string());
        }
        env
    }

    #[cfg(target_os = "macos")]
    // get_envs() cannot show inherited variables; the live C-program test proves env_clear().
    #[test]
    fn command_has_exact_arguments_directory_and_environment() {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let home = scratch.0.join("home as given");
        for sign_in in [false, true] {
            let launch = launch(&profile, &home, RunFolder::Fresh, sign_in);
            let command = launch.command(&["auth", "status", "--json"]);
            assert_eq!(command.get_program(), sandbox::SANDBOX_EXEC);
            assert_eq!(command.get_current_dir(), Some(launch.run_folder()));
            let expected: Vec<OsString> = vec![
                "-p".into(),
                include_str!("../sandbox/claude-code.sb").into(),
                "-D".into(),
                format!("PROGRAM={}", fs::canonicalize("/bin/ls").unwrap().display()).into(),
                "-D".into(),
                format!("PROFILE_DIR={}", profile.display()).into(),
                "-D".into(),
                format!("RUN_DIR={}", launch.run_folder().display()).into(),
                "-D".into(),
                "PROXY_PORT=4321".into(),
                "-D".into(),
                format!("SIGN_IN={}", if sign_in { "yes" } else { "no" }).into(),
                fs::canonicalize("/bin/ls").unwrap().into_os_string(),
                "--setting-sources".into(),
                "project,local".into(),
                "auth".into(),
                "status".into(),
                "--json".into(),
            ];
            assert_eq!(
                command.get_args().map(OsString::from).collect::<Vec<_>>(),
                expected
            );
            let env: BTreeMap<_, _> = command
                .get_envs()
                .map(|(k, v)| (k.to_owned(), v.expect("only explicit values").to_owned()))
                .collect();
            assert!(
                env == expected_environment(&launch, &profile, &home, sign_in),
                "child environment differs from the launch allowlist"
            );
            for key in [
                "ANTHROPIC_API_KEY",
                "CLAUDECODE",
                "SSH_AUTH_SOCK",
                "NODE_OPTIONS",
            ] {
                assert!(!env.contains_key(std::ffi::OsStr::new(key)));
            }
            assert_eq!(
                env[std::ffi::OsStr::new("HTTPS_PROXY")],
                "http://127.0.0.1:4321"
            );
            if let Some(parent_proxy) = std::env::var_os("HTTPS_PROXY")
                && parent_proxy != "http://127.0.0.1:4321"
            {
                assert!(env.get(std::ffi::OsStr::new("HTTPS_PROXY")) != Some(&parent_proxy));
            }
            let helper = launch.run_folder().join(sandbox::HELPER);
            if sign_in {
                assert_eq!(mode(&helper), 0o700);
                assert_eq!(fs::read(helper).unwrap(), HELPER.as_bytes());
            } else {
                assert!(!helper.exists());
            }
        }
    }

    #[test]
    fn language_is_validated_in_a_separate_process() {
        for (lang, expected) in [
            (Some("fr_CA.UTF-8@latin"), "fr_CA.UTF-8@latin"),
            (Some(""), "en_US.UTF-8"),
            (Some("en US"), "en_US.UTF-8"),
            (Some("en_US\n"), "en_US.UTF-8"),
            (Some("é"), "en_US.UTF-8"),
            (None, "en_US.UTF-8"),
        ] {
            let mut command = Command::new(std::env::current_exe().unwrap());
            command.args(["--exact", "native::language_child", "--nocapture"]);
            command.env("VOICE_TEST_EXPECT_LANG", expected);
            if let Some(lang) = lang {
                command.env("LANG", lang);
            } else {
                command.env_remove("LANG");
            }
            let output = command.output().unwrap();
            assert!(output.status.success(), "{output:?}");
        }
        for (len, expected) in [(64, "a".repeat(64)), (65, "en_US.UTF-8".into())] {
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "native::language_child", "--nocapture"])
                .env("LANG", "a".repeat(len))
                .env("VOICE_TEST_EXPECT_LANG", expected)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
        }
    }

    #[test]
    fn language_child() {
        let Some(expected) = std::env::var_os("VOICE_TEST_EXPECT_LANG") else {
            return;
        };
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let launch = launch(&profile, &scratch.0, RunFolder::Fresh, false);
        let command = launch.command(&[]);
        let lang = command
            .get_envs()
            .find(|(name, _)| *name == "LANG")
            .unwrap()
            .1
            .unwrap();
        assert_eq!(lang, expected);
        assert!(
            !command
                .get_envs()
                .any(|(name, _)| name == "VOICE_TEST_EXPECT_LANG")
        );
    }

    #[test]
    fn hands_out_a_valid_link_once_and_refuses_unsafe_files_or_contents() {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let launch = launch(&profile, &scratch.0, RunFolder::Fresh, true);
        let path = launch.run_folder().join(sandbox::LINK);
        assert_eq!(launch.sign_in_link(SignIn::Subscription), Link::NotYet);
        let good = SIGN_IN_LINK;
        fs::write(&path, format!("{good}\n")).unwrap();
        assert_eq!(
            launch.sign_in_link(SignIn::Subscription),
            Link::Ready(good.into())
        );
        assert!(!path.exists());
        assert_eq!(launch.sign_in_link(SignIn::Subscription), Link::NotYet);
        for bytes in [b"".as_slice(), good.as_bytes()] {
            fs::write(&path, bytes).unwrap();
            assert_eq!(launch.sign_in_link(SignIn::Subscription), Link::NotYet);
            assert_eq!(fs::read(&path).unwrap(), bytes);
            let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
            if bytes.is_empty() {
                file.write_all(good.as_bytes()).unwrap();
            }
            file.write_all(b"\n").unwrap();
            assert_eq!(
                launch.sign_in_link(SignIn::Subscription),
                Link::Ready(good.into())
            );
            assert!(!path.exists());
        }
        for bytes in [
            b"https://example.invalid/\n".to_vec(),
            vec![b'a'; sandbox::MAX_LINK + 1],
            vec![b'a'; sandbox::MAX_LINK + 10],
            vec![0xff, b'\n'],
            format!("{good}\n\n").into_bytes(),
            vec![b'\n'],
        ] {
            fs::write(&path, bytes).unwrap();
            assert_eq!(launch.sign_in_link(SignIn::Subscription), Link::Refused);
            assert!(!path.exists());
        }
        let mut invalid_utf8 = good.as_bytes().to_vec();
        invalid_utf8.extend_from_slice(&[0xff, b'\n']);
        fs::write(&path, invalid_utf8).unwrap();
        assert_eq!(launch.sign_in_link(SignIn::Subscription), Link::Refused);
        assert!(!path.exists());
        let exact = format!("{good}{}", "x".repeat(sandbox::MAX_LINK - good.len()));
        fs::write(&path, &exact).unwrap();
        assert_eq!(launch.sign_in_link(SignIn::Subscription), Link::NotYet);
        assert_eq!(fs::read(&path).unwrap(), exact.as_bytes());
        fs::write(&path, format!("{exact}\n")).unwrap();
        assert_eq!(
            launch.sign_in_link(SignIn::Subscription),
            Link::Ready(exact.clone())
        );
        fs::write(&path, format!("{exact}\nx")).unwrap();
        assert_eq!(launch.sign_in_link(SignIn::Subscription), Link::Refused);
        assert!(!path.exists());
        fs::write(&path, format!("{exact}x\n")).unwrap();
        assert_eq!(launch.sign_in_link(SignIn::Subscription), Link::Refused);
        assert!(!path.exists());
        let outside = scratch.0.join("outside");
        fs::write(&outside, format!("{good}\n")).unwrap();
        symlink(&outside, &path).unwrap();
        assert_eq!(launch.sign_in_link(SignIn::Subscription), Link::Refused);
        assert_eq!(fs::read_to_string(&outside).unwrap(), format!("{good}\n"));
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert_eq!(launch.sign_in_link(SignIn::Subscription), Link::Refused);
    }

    #[test]
    fn a_sign_in_fifo_is_refused_without_waiting_for_a_writer() {
        use std::{ffi::CString, os::unix::ffi::OsStrExt, sync::mpsc, thread, time::Duration};

        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let launch = launch(&profile, &scratch.0, RunFolder::Fresh, true);
        let path = launch.run_folder().join(sandbox::LINK);
        let name = CString::new(path.as_os_str().as_bytes()).unwrap();
        // SAFETY: name is a live, null-terminated path and the mode is valid.
        assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
        let (send, receive) = mpsc::channel();
        let reader = thread::spawn(move || {
            send.send(launch.sign_in_link(SignIn::Subscription))
                .unwrap()
        });
        assert_eq!(
            receive
                .recv_timeout(Duration::from_secs(2))
                .expect("FIFO reader blocked"),
            Link::Refused,
        );
        reader.join().unwrap();
    }

    #[cfg(target_os = "macos")]
    fn available() -> bool {
        let output = Command::new(sandbox::SANDBOX_EXEC)
            .args(["-p", "(version 1)(allow default)", "/usr/bin/true"])
            .output()
            .expect("run sandbox-exec availability check");
        if output.status.success() {
            return true;
        }
        let skip = "launch: skipped, already inside a sandbox (macOS refuses a sandbox inside one)";
        assert!(
            std::env::var("VOICE_REQUIRE_SANDBOX").as_deref() != Ok("1"),
            "{skip}"
        );
        eprintln!("{skip}");
        false
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn real_sandbox_keeps_the_environment_and_hands_over_only_the_sign_in_link() {
        if !available() {
            return;
        }
        match Command::new("cc").arg("--version").output() {
            Ok(output) if output.status.success() => (),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("launch: skipped, cc is not installed");
                return;
            }
            other => panic!("cc availability check failed: {other:?}"),
        }
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let source = scratch.0.join("child.c");
        let program = scratch.0.join("child");
        fs::write(&source, r#"#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
extern char **environ;
int main(int argc, char **argv) {
    char path[8192];
    snprintf(path, sizeof(path), "%s/seen", getenv("CLAUDE_CODE_TMPDIR"));
    FILE *file = fopen(path, "w");
    if (!file) return 2;
    for (int i = 0; i < argc; i++) fprintf(file, "%s\n", argv[i]);
    fputs("--environment--\n", file);
    for (char **entry = environ; *entry; entry++) fprintf(file, "%s\n", *entry);
    if (fclose(file)) return 3;
    for (int i = 1; i < argc; i++) {
        if (!strcmp(argv[i], "login")) {
            execl("/bin/bash", "bash", "-c", "\"$BROWSER\" 'https://claude.com/cai/oauth/authorize?code=true&client_id=9d1c250a-e61b-44d9-88ed-5944d1962f5e&response_type=code&redirect_uri=http%3A%2F%2Flocalhost%3A59244%2Fcallback&scope=user%3Aprofile&code_challenge=x&code_challenge_method=S256&state=y'", NULL);
            return 4;
        }
    }
    return 0;
}
"#).unwrap();
        let output = Command::new("cc")
            .arg(&source)
            .arg("-o")
            .arg(&program)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        for sign_in in [true, false] {
            let launch = Launch::new(
                &program,
                &profile,
                &scratch.0,
                RunFolder::Fresh,
                4321,
                sign_in,
            )
            .unwrap();
            let output = launch.command(&["auth", "login"]).output().unwrap();
            let seen = fs::read_to_string(launch.run_folder().join("seen")).unwrap();
            let (args, environment) = seen.split_once("--environment--\n").unwrap();
            assert_eq!(
                args.lines().collect::<Vec<_>>(),
                [
                    program.to_str().unwrap(),
                    "--setting-sources",
                    "project,local",
                    "auth",
                    "login"
                ]
            );
            let env: BTreeMap<OsString, OsString> = environment
                .lines()
                .map(|line| {
                    let (k, v) = line.split_once('=').unwrap();
                    (k.into(), v.into())
                })
                .collect();
            assert_eq!(environment.lines().count(), env.len());
            assert!(
                env == expected_environment(&launch, &profile, &scratch.0, sign_in),
                "child environment differs from the launch allowlist"
            );
            if sign_in {
                assert!(output.status.success(), "{output:?}");
                assert_eq!(mode(&launch.run_folder().join(sandbox::LINK)), 0o600);
                assert_eq!(
                    launch.sign_in_link(SignIn::Subscription),
                    Link::Ready(SIGN_IN_LINK.into())
                );
            } else {
                assert_eq!(output.status.code(), Some(4), "{output:?}");
                assert!(!launch.run_folder().join(sandbox::LINK).exists());
            }
        }
    }
    #[cfg(target_os = "linux")]
    fn strings(arguments: &[OsString]) -> Vec<&str> {
        arguments
            .iter()
            .map(|argument| argument.to_str().unwrap())
            .collect()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn bwrap_arguments_mirror_the_spike_and_bind_only_what_exists() {
        let program = Path::new("/opt/invented/claude");
        let starter = Path::new("/opt/invented/voice-sandbox-start");
        let profile = Path::new("/home/someone/app/profile");
        let run = Path::new("/home/someone/app/runs/1-2-3");
        let start = [
            "--unshare-all",
            "--unshare-user",
            "--disable-userns",
            "--die-with-parent",
            "--new-session",
            "--cap-drop",
            "ALL",
        ];
        let end = |sign_in: bool| {
            let mut end = vec![
                "--dev",
                "/dev",
                "--proc",
                "/proc",
                "--bind",
                "/home/someone/app/profile",
                "/home/someone/app/profile",
                "--bind",
                "/home/someone/app/runs/1-2-3",
                "/home/someone/app/runs/1-2-3",
                "--ro-bind",
                "/opt/invented/claude",
                "/opt/invented/claude",
                "--ro-bind",
                "/opt/invented/voice-sandbox-start",
                "/opt/invented/voice-sandbox-start",
            ];
            if sign_in {
                end.extend([
                    "--ro-bind",
                    "/home/someone/app/runs/1-2-3/open-sign-in",
                    "/home/someone/app/runs/1-2-3/open-sign-in",
                ]);
            }
            end.extend([
                "--remount-ro",
                "/dev",
                "--remount-ro",
                "/",
                "--chdir",
                "/home/someone/app/runs/1-2-3",
            ]);
            end
        };
        let all = |_: &Path| true;
        for sign_in in [false, true] {
            let mut expected = start.to_vec();
            for path in [
                "/usr/bin",
                "/usr/lib",
                "/usr/libexec",
                "/usr/sbin",
                "/usr/share",
                "/usr/lib64",
            ] {
                expected.extend(["--ro-bind", path, path]);
            }
            expected.extend([
                "--symlink",
                "usr/bin",
                "/bin",
                "--symlink",
                "usr/lib",
                "/lib",
                "--symlink",
                "usr/sbin",
                "/sbin",
                "--symlink",
                "usr/lib64",
                "/lib64",
            ]);
            for path in [
                "/etc/ld.so.cache",
                "/etc/ld.so.conf",
                "/etc/ld.so.conf.d",
                "/etc/passwd",
                "/etc/group",
                "/etc/nsswitch.conf",
                "/etc/hosts",
                "/etc/localtime",
                "/etc/ssl/openssl.cnf",
                "/etc/alternatives",
            ] {
                expected.extend(["--ro-bind", path, path]);
            }
            expected.extend(end(sign_in));
            let arguments =
                sandbox::bwrap_arguments(program, starter, profile, run, sign_in, &[], all);
            assert_eq!(strings(&arguments), expected);
        }
        let absent = [
            "/usr/libexec",
            "/usr/lib64",
            "/etc/ld.so.conf.d",
            "/etc/alternatives",
            "/etc/ssl/openssl.cnf",
        ];
        let some = |path: &Path| !absent.iter().any(|missing| path == Path::new(missing));
        let arguments = sandbox::bwrap_arguments(program, starter, profile, run, false, &[], some);
        let arguments = strings(&arguments);
        for missing in absent {
            assert!(!arguments.contains(&missing), "{missing} is bound");
        }
        assert!(!arguments.contains(&"/lib64"));
        assert!(!arguments.contains(&"usr/lib64"));
        assert!(arguments.ends_with(&end(false)));
        for never in [
            "/usr",
            "/etc",
            "/usr/local",
            "/etc/ssl/private",
            "/etc/ssl/certs",
            "/etc/ca-certificates",
            "/tmp",
            "/home/someone",
        ] {
            assert!(!arguments.contains(&never), "{never} is bound");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_starter_allows_the_helper_and_bash_only_while_signing_in() {
        let starter = Path::new("/opt/invented/voice-sandbox-start");
        let program = Path::new("/opt/invented/claude");
        let run = Path::new("/home/someone/app/runs/1-2-3");
        assert_eq!(
            strings(&sandbox::start_arguments(
                starter, program, run, false, None, None
            )),
            [
                "/opt/invented/voice-sandbox-start",
                "--",
                "/opt/invented/claude"
            ]
        );
        assert_eq!(
            strings(&sandbox::start_arguments(
                starter, program, run, true, None, None
            )),
            [
                "/opt/invented/voice-sandbox-start",
                "--allow",
                "/home/someone/app/runs/1-2-3/open-sign-in",
                "--allow",
                "/bin/bash",
                "--",
                "/opt/invented/claude"
            ]
        );
    }

    // get_envs() cannot show inherited variables; the live bwrap test proves env_clear().
    #[cfg(target_os = "linux")]
    #[test]
    fn command_runs_bwrap_with_exact_arguments_directory_and_environment() {
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let home = scratch.0.join("home as given");
        let program = fs::canonicalize("/bin/ls").unwrap();
        // An invented decoy: the launch's own mask scan must reach the command (VL1.3b).
        fs::write(profile.join("server.pem"), "invented decoy").unwrap();
        for sign_in in [false, true] {
            let launch = launch(&profile, &home, RunFolder::Fresh, sign_in);
            let command = launch.command(&["auth", "status", "--json"]);
            assert_eq!(command.get_program(), sandbox::BWRAP);
            assert_eq!(command.get_current_dir(), Some(launch.run_folder()));
            let starter = sandbox::start_program().expect("voice-sandbox-start is built");
            let mut expected = sandbox::bwrap_arguments(
                &program,
                &starter,
                &profile,
                launch.run_folder(),
                sign_in,
                &[sandbox::Mask::File(profile.join("server.pem"))],
                Path::exists,
            );
            expected.push("--".into());
            let callbacks: Vec<_> = fs::read_dir(launch.run_folder())
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .filter(|path| {
                    path.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("callback-")
                })
                .collect();
            assert_eq!(callbacks.len(), usize::from(sign_in));
            expected.extend(sandbox::start_arguments(
                &starter,
                &program,
                launch.run_folder(),
                sign_in,
                Some((
                    4321,
                    launch
                        .egress_socket()
                        .expect("a sandboxed launch has a relay"),
                )),
                callbacks.first().map(PathBuf::as_path),
            ));
            expected.extend([
                "--setting-sources".into(),
                "project,local".into(),
                "auth".into(),
                "status".into(),
                "--json".into(),
            ]);
            assert_eq!(
                command.get_args().map(OsString::from).collect::<Vec<_>>(),
                expected
            );
            let env: BTreeMap<_, _> = command
                .get_envs()
                .map(|(k, v)| (k.to_owned(), v.expect("only explicit values").to_owned()))
                .collect();
            assert!(
                env == expected_environment(&launch, &profile, &home, sign_in),
                "child environment differs from the launch allowlist"
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn refuses_a_profile_or_given_run_whose_parent_is_not_private() {
        let scratch = Scratch::new();
        let open = scratch.0.join("open");
        fs::create_dir(&open).unwrap();
        fs::set_permissions(&open, fs::Permissions::from_mode(0o755)).unwrap();
        let profile = open.join("profile");
        private(&profile);
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                &profile,
                &scratch.0,
                RunFolder::Fresh,
                4321,
                false,
            ),
            text::PROFILE_FAILED,
        );
        assert!(!sandbox::runs_folder(&profile).exists());
        let private_profile = self::profile(&scratch);
        let given = open.join("given");
        private(&given);
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                &private_profile,
                &scratch.0,
                RunFolder::Given(&given),
                4321,
                true,
            ),
            text::RUN_FOLDER_FAILED,
        );
        assert_eq!(fs::read_dir(&given).unwrap().count(), 0);
        fs::set_permissions(&open, fs::Permissions::from_mode(0o700)).unwrap();
        drop(launch(&profile, &scratch.0, RunFolder::Fresh, false));
        drop(launch(
            &private_profile,
            &scratch.0,
            RunFolder::Given(&given),
            true,
        ));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn reads_posix_access_lists_without_following_links() {
        let scratch = Scratch::new();
        let folder = scratch.0.join("folder");
        private(&folder);
        assert!(!sandbox::has_acl(&folder).unwrap());
        assert!(!sandbox::has_acl(&scratch.0.join("missing")).unwrap());
        // SAFETY: getuid takes no arguments and cannot fail.
        // `m::---` keeps the mode 0700: on Linux a named entry otherwise sets the group bits to
        // the ACL's mask, and the mode check alone would refuse the folder.
        let me = format!("u:{}:rwx,m::---", unsafe { libc::getuid() });
        let setfacl =
            |args: &[&str], path: &Path| Command::new("setfacl").args(args).arg(path).output();
        match setfacl(&["-m", &me], &folder) {
            Ok(output) if output.status.success() => (),
            Ok(output) => {
                eprintln!("launch: skipped the ACL checks, setfacl failed: {output:?}");
                return;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("launch: skipped the ACL checks, setfacl is not installed");
                return;
            }
            Err(error) => panic!("setfacl: {error}"),
        }
        assert!(sandbox::has_acl(&folder).unwrap());
        let link = scratch.0.join("link");
        symlink(&folder, &link).unwrap();
        assert!(!sandbox::has_acl(&link).unwrap());
        let profile = profile(&scratch);
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                &profile,
                &scratch.0,
                RunFolder::Given(&folder),
                4321,
                false,
            ),
            text::RUN_FOLDER_FAILED,
        );
        assert!(setfacl(&["-b"], &folder).unwrap().status.success());
        assert!(!sandbox::has_acl(&folder).unwrap());
        drop(launch(
            &profile,
            &scratch.0,
            RunFolder::Given(&folder),
            false,
        ));
        assert!(
            setfacl(&["-d", "-m", &me], &folder)
                .unwrap()
                .status
                .success()
        );
        assert!(sandbox::has_acl(&folder).unwrap());
        assert!(setfacl(&["-m", &me], &profile).unwrap().status.success());
        assert_eq!(mode(&profile), 0o700);
        invalid(
            Launch::new(
                Path::new("/bin/ls"),
                &profile,
                &scratch.0,
                RunFolder::Fresh,
                4321,
                false,
            ),
            text::PROFILE_FAILED,
        );
    }

    /// VL1.3b: the password-and-key names in the writable folders are covered when bubblewrap
    /// starts, the profile's own login stays readable, and a denied link or folder is refused.
    #[cfg(target_os = "linux")]
    #[test]
    fn real_bwrap_masks_password_and_key_names_in_the_writable_folders() {
        if !bwrap_available() {
            return;
        }
        match Command::new("cc").arg("--version").output() {
            Ok(output) if output.status.success() => (),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("launch: skipped, cc is not installed");
                return;
            }
            other => panic!("cc availability check failed: {other:?}"),
        }
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let run = scratch.0.join("work");
        private(&run);
        fs::create_dir_all(run.join(".ssh")).unwrap();
        fs::create_dir_all(run.join(".config/gh")).unwrap();
        for path in [
            profile.join(".credentials.json"),
            run.join(".credentials.json"),
            run.join("server.pem"),
            run.join("notes.txt"),
            run.join(".ssh/id_decoy"),
            run.join(".config/gh/hosts.yml"),
        ] {
            fs::write(path, "invented decoy").unwrap();
        }
        let source = scratch.0.join("opener.c");
        let program = scratch.0.join("opener");
        fs::write(
            &source,
            r#"#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <unistd.h>
int main(int argc, char **argv) {
    for (int i = 4; i < argc; i++) {
        int write = argv[i][0] == 'w';
        int fd = open(argv[i] + 2, write ? O_WRONLY | O_CREAT | O_TRUNC : O_RDONLY, 0600);
        printf("%s %d\n", argv[i], fd < 0 ? errno : 0);
        if (fd >= 0) close(fd);
    }
    return 0;
}
"#,
        )
        .unwrap();
        let output = Command::new("cc")
            .arg(&source)
            .arg("-o")
            .arg(&program)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let probes = [
            (
                format!("r:{}", profile.join(".credentials.json").display()),
                0,
            ),
            (format!("r:{}", run.join("notes.txt").display()), 0),
            (
                format!("r:{}", run.join(".credentials.json").display()),
                libc::EACCES,
            ),
            (
                format!("r:{}", run.join("server.pem").display()),
                libc::EACCES,
            ),
            (
                format!("r:{}", run.join(".ssh/id_decoy").display()),
                libc::ENOENT,
            ),
            (
                format!("r:{}", run.join(".config/gh/hosts.yml").display()),
                libc::ENOENT,
            ),
            (format!("w:{}", run.join(".ssh/new").display()), libc::EROFS),
        ];
        let launch = Launch::new(
            &program,
            &profile,
            &scratch.0,
            RunFolder::Given(&run),
            4321,
            false,
        )
        .unwrap();
        let mut args = vec!["probe"];
        args.extend(probes.iter().map(|(probe, _)| probe.as_str()));
        let output = launch.command(&args).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        let expected: Vec<String> = probes
            .iter()
            .map(|(probe, errno)| format!("{probe} {errno}"))
            .collect();
        assert_eq!(
            String::from_utf8(output.stdout)
                .unwrap()
                .lines()
                .collect::<Vec<_>>(),
            expected
        );
        drop(launch);
        assert!(!run.join(".ssh/new").exists());
        assert_eq!(
            fs::read(run.join(".ssh/id_decoy")).unwrap(),
            b"invented decoy"
        );

        symlink(scratch.0.join("elsewhere"), run.join(".aws")).unwrap();
        invalid(
            Launch::new(
                &program,
                &profile,
                &scratch.0,
                RunFolder::Given(&run),
                4321,
                false,
            ),
            text::DENIED_LINK,
        );
        fs::remove_file(run.join(".aws")).unwrap();
        fs::set_permissions(run.join(".config"), fs::Permissions::from_mode(0o000)).unwrap();
        let unreadable = Launch::new(
            &program,
            &profile,
            &scratch.0,
            RunFolder::Given(&run),
            4321,
            false,
        );
        fs::set_permissions(run.join(".config"), fs::Permissions::from_mode(0o700)).unwrap();
        invalid(unreadable, text::MASKS_FAILED);
        let kube = scratch.0.join(".kube");
        private(&kube);
        invalid(
            Launch::new(
                &program,
                &profile,
                &scratch.0,
                RunFolder::Given(&kube),
                4321,
                false,
            ),
            text::DENIED_FOLDER,
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn real_bwrap_starts_only_the_program_and_closes_inherited_descriptors() {
        if !bwrap_available() {
            return;
        }
        match Command::new("cc").arg("--version").output() {
            Ok(output) if output.status.success() => (),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("launch: skipped, cc is not installed");
                return;
            }
            other => panic!("cc availability check failed: {other:?}"),
        }
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        let source = scratch.0.join("starter-probe.c");
        let program = scratch.0.join("starter-probe");
        fs::write(
            &source,
            r#"#include <dirent.h>
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <unistd.h>
int main(int argc, char **argv) {
    DIR *listing = opendir("/proc/self/fd");
    int own = dirfd(listing);
    struct dirent *entry;
    printf("fds");
    while ((entry = readdir(listing))) {
        if (entry->d_name[0] != '.' && atoi(entry->d_name) != own) printf(" %s", entry->d_name);
    }
    printf("\n");
    closedir(listing);
    const char *mode = argc > 3 ? argv[3] : "";
    long serial = argc > 4 ? atol(argv[4]) : 0;
    char description[256];
    long key = syscall(SYS_keyctl, 10, -3, "user", "vl13c-invented-decoy", 0);
    printf("search %d\n", key < 0 ? errno : 0);
    key = syscall(SYS_keyctl, 6, serial, description, sizeof description);
    printf("describe %d\n", key < 0 ? errno : 0);
    key = syscall(SYS_add_key, "user", "vl13c-planted", "x", 1, serial);
    printf("plant %d\n", key < 0 ? errno : 0);
    int crypto = socket(38, SOCK_SEQPACKET, 0);
    printf("crypto %d\n", crypto < 0 ? errno : 0);
    char ring[120] = {0};
    long uring = syscall(SYS_io_uring_setup, 1, ring);
    printf("uring %d\n", uring < 0 ? errno : 0);
    fflush(stdout);
    char *env[] = {"/usr/bin/env", "true", NULL};
    execv(env[0], env);
    printf("env %d\n", errno);
    fflush(stdout);
    if (strchr(mode, 's')) {
        char *sh[] = {"/bin/sh", "-c", "true", NULL};
        execv(sh[0], sh);
        printf("sh %d\n", errno);
    }
    fflush(stdout);
    if (strchr(mode, 'b')) {
        char *bash[] = {"/bin/bash", "-c", "echo bash ran", NULL};
        execv(bash[0], bash);
        printf("bash %d\n", errno);
    }
    return 0;
}
"#,
        )
        .unwrap();
        let output = Command::new("cc")
            .arg(&source)
            .arg("-o")
            .arg(&program)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        // A folder Voice holds open without close-on-exec, as a GTK or WebKit descriptor may be.
        let folder = std::ffi::CString::new(scratch.0.as_os_str().as_encoded_bytes()).unwrap();
        // SAFETY: folder is a live, null-terminated path; the descriptor is closed below.
        let open = unsafe { libc::open(folder.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY) };
        assert!(
            open > 2,
            "open the folder: {}",
            std::io::Error::last_os_error()
        );
        // An invented key in a session keyring of this test's own, which the child must reach
        // neither by name nor by the keyring's serial number.
        // SAFETY: both calls take live, null-terminated strings and a buffer of the length given.
        let serial =
            unsafe { libc::syscall(libc::SYS_keyctl, 1, c"vl13c-invented-session".as_ptr()) };
        assert!(
            serial > 0,
            "join a session keyring: {}",
            std::io::Error::last_os_error()
        );
        let serial = serial.to_string();
        // SAFETY: as above.
        unsafe {
            assert!(
                libc::syscall(
                    libc::SYS_add_key,
                    c"user".as_ptr(),
                    c"vl13c-invented-decoy".as_ptr(),
                    c"decoy".as_ptr(),
                    5usize,
                    -3,
                ) > 0,
                "add the decoy key: {}",
                std::io::Error::last_os_error()
            );
        }
        let lines = |sign_in: bool, mode: &str| {
            let launch = Launch::new(
                &program,
                &profile,
                &scratch.0,
                RunFolder::Fresh,
                4321,
                sign_in,
            )
            .unwrap();
            let output = launch.command(&[mode, &serial]).output().unwrap();
            assert!(output.status.success(), "{output:?}");
            String::from_utf8(output.stdout)
                .unwrap()
                .lines()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let (eacces, eperm) = (libc::EACCES, libc::EPERM);
        let start = |sh: bool| {
            let mut start = vec![
                "fds 0 1 2".to_owned(),
                format!("search {eperm}"),
                format!("describe {eperm}"),
                format!("plant {eperm}"),
                // A kernel crypto socket takes a key by serial number.
                format!("crypto {eperm}"),
                // io_uring makes sockets where the filter never sees them.
                format!("uring {eperm}"),
                format!("env {eacces}"),
            ];
            if sh {
                start.push(format!("sh {eacces}"));
            }
            start
        };
        assert_eq!(lines(false, "s"), start(true));
        // While signing in, the helper's /bin/bash may start, and still nothing else; /bin/sh is
        // tried only where it is a program of its own (dash on Debian and Ubuntu), not bash.
        let own_sh = fs::canonicalize("/bin/sh").unwrap() != fs::canonicalize("/bin/bash").unwrap();
        let mut signing_in = start(own_sh);
        signing_in.push("bash ran".to_owned());
        assert_eq!(lines(true, if own_sh { "sb" } else { "b" }), signing_in);
        // SAFETY: open is the descriptor opened above and not yet closed.
        unsafe { libc::close(open) };
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_starter_refuses_rather_than_start_the_program_looser() {
        if sandbox::landlock_abi() < 1 {
            let skip = "launch: skipped, this kernel has no Landlock";
            assert!(
                std::env::var("VOICE_REQUIRE_SANDBOX").as_deref() != Ok("1"),
                "{skip}"
            );
            eprintln!("{skip}");
            return;
        }
        let starter = |arguments: &[&str]| {
            let output = Command::new(env!("CARGO_BIN_EXE_voice-sandbox-start"))
                .args(arguments)
                .output()
                .unwrap();
            (
                output.status.code(),
                String::from_utf8(output.stdout).unwrap(),
            )
        };
        assert_eq!(
            starter(&["--", "/bin/echo", "ran"]),
            (Some(0), "ran\n".to_owned())
        );
        // A folder may not be allowed (a rule on it would allow all below it): nothing starts.
        assert_eq!(
            starter(&["--allow", "/usr", "--", "/bin/echo", "ran"]),
            (Some(126), String::new())
        );
        // env may start; the echo it starts may not.
        assert_eq!(
            starter(&["--", "/usr/bin/env", "/bin/echo", "ran"]),
            (Some(126), String::new())
        );
        assert_eq!(starter(&["/bin/echo", "ran"]), (Some(126), String::new()));
    }

    /// Whether this computer can run bubblewrap with the launch's own namespace flags.
    #[cfg(target_os = "linux")]
    fn bwrap_available() -> bool {
        let skip = |why: &str| {
            let skip = format!("launch: skipped, {why}");
            assert!(
                std::env::var("VOICE_REQUIRE_SANDBOX").as_deref() != Ok("1"),
                "{skip}"
            );
            eprintln!("{skip}");
            false
        };
        if !Path::new(sandbox::BWRAP).is_file() {
            return skip("bubblewrap is not installed");
        }
        let output = Command::new(sandbox::BWRAP)
            .args([
                "--unshare-all",
                "--unshare-user",
                "--disable-userns",
                "--ro-bind",
                "/usr",
                "/usr",
                "--symlink",
                "usr/bin",
                "/bin",
                "--symlink",
                "usr/lib",
                "/lib",
                "--symlink",
                "usr/lib64",
                "/lib64",
                "--dev",
                "/dev",
                "--proc",
                "/proc",
                "--",
                "/usr/bin/true",
            ])
            .env_clear()
            .output()
            .expect("run bubblewrap availability check");
        if output.status.success() {
            true
        } else {
            skip(&format!("bubblewrap can't start here: {output:?}"))
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn real_bwrap_keeps_the_environment_and_the_folders_and_hands_over_only_the_sign_in_link() {
        if !bwrap_available() {
            return;
        }
        match Command::new("cc").arg("--version").output() {
            Ok(output) if output.status.success() => (),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("launch: skipped, cc is not installed");
                return;
            }
            other => panic!("cc availability check failed: {other:?}"),
        }
        let scratch = Scratch::new();
        let profile = profile(&scratch);
        fs::write(scratch.0.join("outside"), "invented secret").unwrap();
        let source = scratch.0.join("child.c");
        let program = scratch.0.join("child");
        fs::write(&source, r#"#include <arpa/inet.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>
extern char **environ;
static FILE *out;
static void probe(const char *name, int ok) { fprintf(out, "probe %s %s\n", name, ok ? "ok" : "fail"); }
static int opens(const char *path, int flags) {
    int fd = open(path, flags, 0600);
    if (fd < 0) return 0;
    close(fd);
    return 1;
}
static int connects(void) {
    int s = socket(AF_INET, SOCK_STREAM, 0);
    if (s < 0) return 0;
    struct sockaddr_in address;
    memset(&address, 0, sizeof(address));
    address.sin_family = AF_INET;
    address.sin_port = htons(443);
    address.sin_addr.s_addr = htonl(0x01010101);
    int result = connect(s, (struct sockaddr *)&address, sizeof(address));
    close(s);
    return result == 0;
}
int main(int argc, char **argv) {
    char path[8192];
    const char *run = getenv("CLAUDE_CODE_TMPDIR");
    const char *profile = getenv("CLAUDE_CONFIG_DIR");
    const char *home = getenv("HOME");
    snprintf(path, sizeof(path), "%s/seen", run);
    out = fopen(path, "w");
    if (!out) return 2;
    for (int i = 0; i < argc; i++) fprintf(out, "%s\n", argv[i]);
    fputs("--environment--\n", out);
    for (char **entry = environ; *entry; entry++) fprintf(out, "%s\n", *entry);
    fputs("--probes--\n", out);
    snprintf(path, sizeof(path), "%s/written", run);
    probe("write run", opens(path, O_WRONLY | O_CREAT | O_TRUNC));
    snprintf(path, sizeof(path), "%s/written", profile);
    probe("write profile", opens(path, O_WRONLY | O_CREAT | O_TRUNC));
    snprintf(path, sizeof(path), "%s/outside", home);
    probe("read outside", opens(path, O_RDONLY));
    snprintf(path, sizeof(path), "%s/new", home);
    probe("write outside", opens(path, O_WRONLY | O_CREAT | O_TRUNC));
    probe("read /etc/hostname", opens("/etc/hostname", O_RDONLY));
    probe("write /usr", opens("/usr/voice-probe", O_WRONLY | O_CREAT | O_TRUNC));
    probe("connect 1.1.1.1:443", connects());
    snprintf(path, sizeof(path), "%s/open-sign-in", run);
    probe("write helper", opens(path, O_WRONLY));
    probe("unlink helper", unlink(path) == 0);
    char moved[8192];
    snprintf(moved, sizeof(moved), "%s/moved", run);
    probe("rename helper", rename(path, moved) == 0);
    if (fclose(out)) return 3;
    for (int i = 1; i < argc; i++) {
        if (!strcmp(argv[i], "login")) {
            execl("/bin/bash", "bash", "-c", "\"$BROWSER\" 'https://claude.com/cai/oauth/authorize?code=true&client_id=9d1c250a-e61b-44d9-88ed-5944d1962f5e&response_type=code&redirect_uri=http%3A%2F%2Flocalhost%3A59244%2Fcallback&scope=user%3Aprofile&code_challenge=x&code_challenge_method=S256&state=y'", NULL);
            return 4;
        }
    }
    return 0;
}
"#).unwrap();
        let output = Command::new("cc")
            .arg(&source)
            .arg("-o")
            .arg(&program)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        for sign_in in [true, false] {
            let launch = Launch::new(
                &program,
                &profile,
                &scratch.0,
                RunFolder::Fresh,
                4321,
                sign_in,
            )
            .unwrap();
            let verb = if sign_in { "login" } else { "status" };
            let output = launch.command(&["auth", verb]).output().unwrap();
            assert!(output.status.success(), "{output:?}");
            let seen = fs::read_to_string(launch.run_folder().join("seen")).unwrap();
            let (args, rest) = seen.split_once("--environment--\n").unwrap();
            let (environment, probes) = rest.split_once("--probes--\n").unwrap();
            assert_eq!(
                args.lines().collect::<Vec<_>>(),
                [
                    program.to_str().unwrap(),
                    "--setting-sources",
                    "project,local",
                    "auth",
                    verb
                ]
            );
            let env: BTreeMap<OsString, OsString> = environment
                .lines()
                .map(|line| {
                    let (k, v) = line.split_once('=').unwrap();
                    (k.into(), v.into())
                })
                .collect();
            assert_eq!(environment.lines().count(), env.len());
            // bubblewrap adds only PWD, the folder its --chdir names: the run folder.
            let mut expected = expected_environment(&launch, &profile, &scratch.0, sign_in);
            expected.insert("PWD".into(), launch.run_folder().as_os_str().to_owned());
            assert!(
                env == expected,
                "child environment differs from the launch allowlist"
            );
            assert_eq!(
                probes.lines().collect::<Vec<_>>(),
                [
                    "probe write run ok",
                    "probe write profile ok",
                    "probe read outside fail",
                    "probe write outside fail",
                    "probe read /etc/hostname fail",
                    "probe write /usr fail",
                    "probe connect 1.1.1.1:443 fail",
                    "probe write helper fail",
                    "probe unlink helper fail",
                    "probe rename helper fail",
                ]
            );
            assert!(launch.run_folder().join("written").is_file());
            assert!(profile.join("written").is_file());
            assert!(!scratch.0.join("new").exists());
            if sign_in {
                assert_eq!(mode(&launch.run_folder().join(sandbox::LINK)), 0o600);
                assert_eq!(
                    fs::read(launch.run_folder().join(sandbox::HELPER)).unwrap(),
                    HELPER.as_bytes()
                );
                assert_eq!(
                    launch.sign_in_link(SignIn::Subscription),
                    Link::Ready(SIGN_IN_LINK.into())
                );
                assert_eq!(launch.sign_in_link(SignIn::Subscription), Link::NotYet);
            } else {
                assert!(!launch.run_folder().join(sandbox::LINK).exists());
            }
        }
    }
}

#[test]
fn sign_in_links_are_specific_to_the_chosen_account_kind() {
    let console = SIGN_IN_LINK.replace(
        "https://claude.com/cai/oauth/authorize?",
        "https://platform.claude.com/oauth/authorize?",
    );
    assert!(sandbox::valid_link(&console, SignIn::Console));
    assert!(!sandbox::valid_link(&console, SignIn::Subscription));
    for prefix in [
        "https://claude.com/cai/oauth/authorize?",
        "https://claude.ai/oauth/authorize?",
    ] {
        let subscription = SIGN_IN_LINK.replace("https://claude.com/cai/oauth/authorize?", prefix);
        assert!(sandbox::valid_link(&subscription, SignIn::Subscription));
        assert!(!sandbox::valid_link(&subscription, SignIn::Console));
    }
    for bad in [
        console.replace(
            "client_id=9d1c250a-e61b-44d9-88ed-5944d1962f5e",
            "client_id=other",
        ),
        console.replace("localhost", "example.com"),
        format!("{console}#fragment"),
        format!("{console}&state=duplicate"),
    ] {
        assert!(!sandbox::valid_link(&bad, SignIn::Console));
    }
}
