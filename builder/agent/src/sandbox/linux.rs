//! Linux's sandbox: bubblewrap with the argument list the VL1.1 spike measured against each rule
//! of claude-code.sb (docs/spikes/VL1-linux-sandbox.md), narrowed as that spike asks, with the
//! password-and-key masks (VL1.3b). The execute limit (VL1.3c), the egress bridge (VL1.4) and
//! the sign-in callback (VL1.5) are not here yet: until VL1.4 the sandbox has no network at all.

use super::HELPER;
use std::{
    ffi::{CString, OsString},
    fs,
    os::unix::{ffi::OsStrExt, fs::PermissionsExt},
    path::{Path, PathBuf},
};
use voice_core::deny::DenyList;

/// What covers one password-or-key name found in a writable folder when the sandbox starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mask {
    /// A folder: an empty read-only tmpfs over it.
    Folder(PathBuf),
    /// Anything else: /dev/null bound read-only over it, so opening it fails.
    File(PathBuf),
}

/// Why the mask scan refused the launch.
#[derive(Debug)]
pub enum MaskError {
    /// A folder or entry couldn't be read.
    Scan,
    /// A link carries a denied name; bubblewrap can't place a mask on a link.
    Link(PathBuf),
}

/// Every entry under the given folders whose path matches Seatbelt's denied names and sequences
/// (`voice_core::deny`'s built-in list, the one claude-code.sb repeats), as the masks bubblewrap
/// places at launch. Seatbelt matches each access; this is a snapshot of what exists now. Never
/// follows a link, never looks inside a masked folder, and refuses on any read error. `kept` is
/// the one regular file left open: the profile's own `.credentials.json`, as claude-code.sb allows.
pub fn masks(folders: &[&Path], kept: &Path) -> Result<Vec<Mask>, MaskError> {
    let deny = DenyList::builtin();
    let mut found = Vec::new();
    let mut pending: Vec<PathBuf> = folders
        .iter()
        .rev()
        .map(|folder| folder.to_path_buf())
        .collect();
    while let Some(folder) = pending.pop() {
        let listing = match fs::read_dir(&folder) {
            Ok(listing) => listing,
            // A folder below a root that is gone since it was listed has nothing left to mask.
            Err(error) if !folders.contains(&folder.as_path()) && gone(&error) => continue,
            Err(_) => return Err(MaskError::Scan),
        };
        let mut entries = listing
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| MaskError::Scan)?;
        entries.sort();
        let mut below = Vec::new();
        for path in entries {
            // Claude Code makes and removes files in the profile as it runs (VL1.3b's Verifier
            // measured it), and a launch may scan while another runs: gone is nothing to mask.
            let kind = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata.file_type(),
                Err(error) if gone(&error) => continue,
                Err(_) => return Err(MaskError::Scan),
            };
            // The whole path, written as bwrap will see it: a sequence may begin in the folder's
            // own path, and every folder above this entry is known not to match.
            if deny.denied_relative(&path) {
                if kind.is_symlink() {
                    return Err(MaskError::Link(path));
                }
                if kind.is_dir() {
                    found.push(Mask::Folder(path));
                } else if !(kind.is_file() && path == kept) {
                    found.push(Mask::File(path));
                }
            } else if kind.is_dir() {
                below.push(path);
            }
        }
        pending.extend(below.into_iter().rev());
    }
    Ok(found)
}

fn gone(error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::NotFound
}

/// System code, read-only. Never `/usr` whole: `/usr/local`, `/usr/src` and `/usr/include` stay out.
const SYSTEM: [&str; 6] = [
    "/usr/bin",
    "/usr/lib",
    "/usr/libexec",
    "/usr/sbin",
    "/usr/share",
    "/usr/lib64",
];

/// The `/etc` entries Claude Code needs, read-only. A closed list: never `/etc` whole, and never
/// `/etc/ssl/private`. No certificate folder either: their entries are `*.pem` links, which
/// Seatbelt's names deny and bubblewrap can't mask, and Claude Code 2.1.292 reached the API with
/// no `/etc/ssl` at all (VL1.3b, measured on the Debian 13 build server).
const SETTINGS: [&str; 10] = [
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
];

/// bubblewrap's arguments before `--` and the program. `exists` decides which optional system
/// paths are bound, so the list a test sees is the list that runs. Only paths and flags: the list
/// is readable inside the sandbox at /proc/1/cmdline.
pub fn bwrap_arguments(
    program: &Path,
    profile: &Path,
    run: &Path,
    sign_in: bool,
    masks: &[Mask],
    exists: impl Fn(&Path) -> bool,
) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = [
        "--unshare-all",
        "--unshare-user",
        "--disable-userns",
        "--die-with-parent",
        "--new-session",
        "--cap-drop",
        "ALL",
    ]
    .map(OsString::from)
    .into();
    for folder in SYSTEM.map(Path::new) {
        if exists(folder) {
            bind(&mut arguments, "--ro-bind", folder);
        }
    }
    let mut links = vec![
        ("usr/bin", "/bin"),
        ("usr/lib", "/lib"),
        ("usr/sbin", "/sbin"),
    ];
    if exists(Path::new("/usr/lib64")) {
        links.push(("usr/lib64", "/lib64"));
    }
    for (target, link) in links {
        arguments.extend(["--symlink", target, link].map(OsString::from));
    }
    for entry in SETTINGS.map(Path::new) {
        if exists(entry) {
            bind(&mut arguments, "--ro-bind", entry);
        }
    }
    arguments.extend(["--dev", "/dev", "--proc", "/proc"].map(OsString::from));
    bind(&mut arguments, "--bind", profile);
    bind(&mut arguments, "--bind", run);
    // Over the writable folders they sit in, so a later bind can't uncover them.
    for mask in masks {
        match mask {
            Mask::Folder(folder) => {
                arguments.push("--tmpfs".into());
                arguments.push(folder.into());
                arguments.push("--remount-ro".into());
                arguments.push(folder.into());
            }
            Mask::File(file) => {
                arguments.extend(["--ro-bind".into(), "/dev/null".into(), file.into()]);
            }
        }
    }
    // After the writable folders, so the program stays read-only even inside one of them.
    bind(&mut arguments, "--ro-bind", program);
    if sign_in {
        // Seatbelt's "the helper can't be changed": bound read-only over itself, so the child
        // can write the sign-in link beside it but never rewrite or remove the helper.
        bind(&mut arguments, "--ro-bind", &run.join(HELPER));
    }
    arguments.extend(["--remount-ro", "/dev", "--remount-ro", "/", "--chdir"].map(OsString::from));
    arguments.push(run.into());
    arguments
}

fn bind(arguments: &mut Vec<OsString>, flag: &str, path: &Path) {
    arguments.extend([flag.into(), path.into(), path.into()]);
}

/// Whether bubblewrap is installed: a regular file someone may run.
pub(crate) fn bwrap_ready(path: &Path) -> bool {
    fs::metadata(path)
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

/// A 64-bit little-endian ELF executable or shared object for this computer's machine.
pub(crate) fn native_elf(header: &[u8; 20]) -> bool {
    let machine = if cfg!(target_arch = "x86_64") {
        Some(62)
    } else if cfg!(target_arch = "aarch64") {
        Some(183)
    } else {
        None
    };
    header[..4] == *b"\x7fELF"
        && header[4] == 2
        && header[5] == 1
        && header[6] == 1
        && matches!(u16::from_le_bytes([header[16], header[17]]), 2 | 3)
        && machine == Some(u16::from_le_bytes([header[18], header[19]]))
}

/// Whether the path has an extended POSIX access list (or a default one, which a folder hands to
/// what is made in it), without following a final link. Linux keeps no attribute for a list that
/// only repeats the mode bits.
pub fn has_acl(path: &Path) -> std::io::Result<bool> {
    let path = CString::new(path.as_os_str().as_bytes())?;
    for name in [c"system.posix_acl_access", c"system.posix_acl_default"] {
        // SAFETY: path and name are live, null-terminated strings; a null buffer with size 0
        // asks only for the attribute's size and writes nothing.
        let size =
            unsafe { libc::lgetxattr(path.as_ptr(), name.as_ptr(), std::ptr::null_mut(), 0) };
        if size >= 0 {
            return Ok(true);
        }
        let error = std::io::Error::last_os_error();
        match error.raw_os_error() {
            Some(libc::ENODATA | libc::ENOTSUP) => (),
            Some(libc::ENOENT) => return Ok(false),
            _ => return Err(error),
        }
    }
    Ok(false)
}

/// Remove the path's POSIX access and default lists, without following a final link.
pub(crate) fn clear_acl(path: &Path) -> std::io::Result<()> {
    let path = CString::new(path.as_os_str().as_bytes())?;
    for name in [c"system.posix_acl_access", c"system.posix_acl_default"] {
        // SAFETY: path and name are live, null-terminated strings.
        if unsafe { libc::lremovexattr(path.as_ptr(), name.as_ptr()) } != 0 {
            let error = std::io::Error::last_os_error();
            if !matches!(error.raw_os_error(), Some(libc::ENODATA | libc::ENOTSUP)) {
                return Err(error);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(class: u8, data: u8, kind: u16, machine: u16) -> [u8; 20] {
        let mut header = [0; 20];
        header[..4].copy_from_slice(b"\x7fELF");
        header[4] = class;
        header[5] = data;
        header[6] = 1;
        header[16..18].copy_from_slice(&kind.to_le_bytes());
        header[18..20].copy_from_slice(&machine.to_le_bytes());
        header
    }

    #[test]
    fn elf_must_be_64_bit_little_endian_runnable_and_this_machine() {
        let (own, other) = if cfg!(target_arch = "x86_64") {
            (62, 183)
        } else {
            (183, 62)
        };
        assert!(native_elf(&header(2, 1, 2, own)));
        assert!(native_elf(&header(2, 1, 3, own)));
        assert!(!native_elf(&header(2, 1, 2, other)));
        assert!(!native_elf(&header(1, 1, 2, own)));
        assert!(!native_elf(&header(2, 2, 2, own)));
        assert!(!native_elf(&header(2, 1, 1, own)));
        let mut version = header(2, 1, 2, own);
        version[6] = 0;
        assert!(!native_elf(&version));
        let mut magic = header(2, 1, 2, own);
        magic[0] = 0;
        assert!(!native_elf(&magic));
    }

    struct Scratch(PathBuf);
    impl Scratch {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "voice-masks-{name}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn file(&self, relative: &str) -> PathBuf {
            let path = self.0.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "invented decoy").unwrap();
            path
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ =
                fs::set_permissions(self.0.join("run/locked"), fs::Permissions::from_mode(0o700));
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn masks_cover_every_denied_name_and_sequence_but_the_profiles_own_login() {
        let scratch = Scratch::new("cover");
        let (profile, run) = (scratch.0.join("profile"), scratch.0.join("run"));
        let kept = scratch.file("profile/.credentials.json");
        scratch.file("profile/notes.md");
        scratch.file("profile/projects/x/.env.local");
        scratch.file("run/.ssh/id_decoy");
        scratch.file("run/.ssh/inner/.aws/config");
        scratch.file("run/server.PEM");
        scratch.file("run/.credentials.json");
        scratch.file("run/.config/gh/hosts.yml");
        scratch.file("run/.config/other/settings.json");
        scratch.file("run/Library/Keychains/login.keychain");
        scratch.file("run/plain.txt");
        let found = masks(&[&profile, &run], &kept).unwrap();
        // Each folder's own entries in name order, then the folders below it.
        assert_eq!(
            found,
            [
                Mask::File(profile.join("projects/x/.env.local")),
                Mask::File(run.join(".credentials.json")),
                Mask::Folder(run.join(".ssh")),
                Mask::File(run.join("server.PEM")),
                Mask::Folder(run.join(".config/gh")),
                Mask::Folder(run.join("Library/Keychains")),
            ]
        );
    }

    #[test]
    fn a_folder_named_like_the_login_is_masked_even_in_the_profile() {
        let scratch = Scratch::new("login-folder");
        let profile = scratch.0.join("profile");
        scratch.file("profile/.credentials.json/inside");
        let kept = profile.join(".credentials.json");
        assert_eq!(
            masks(&[&profile], &kept).unwrap(),
            [Mask::Folder(kept.clone())]
        );
    }

    #[test]
    fn a_sequence_may_begin_in_the_folders_own_path() {
        let scratch = Scratch::new("sequence");
        let run = scratch.0.join(".docker");
        scratch.file(".docker/config.json");
        assert_eq!(
            masks(&[&run], Path::new("/nowhere")).unwrap(),
            [Mask::File(run.join("config.json"))]
        );
    }

    #[test]
    fn masks_refuse_a_link_with_a_denied_name_and_never_follow_another() {
        let scratch = Scratch::new("links");
        let run = scratch.0.join("run");
        scratch.file("outside/.ssh/id_decoy");
        fs::create_dir(&run).unwrap();
        std::os::unix::fs::symlink(scratch.0.join("outside"), run.join("plain")).unwrap();
        assert_eq!(masks(&[&run], Path::new("/nowhere")).unwrap(), []);
        std::os::unix::fs::symlink(scratch.0.join("outside/.ssh"), run.join(".ssh")).unwrap();
        assert!(matches!(
            masks(&[&run], Path::new("/nowhere")),
            Err(MaskError::Link(link)) if link == run.join(".ssh")
        ));
    }

    #[test]
    fn an_entry_gone_since_the_folder_was_listed_is_not_a_failure() {
        let scratch = Scratch::new("churn");
        let run = scratch.0.join("run");
        scratch.file("run/server.pem");
        let stop = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let mut n = 0u64;
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    let file = run.join(format!("tmp.{}", n % 64));
                    let folder = run.join(format!("dir.{}", n % 64));
                    let _ = fs::write(&file, "x");
                    let _ = fs::create_dir(&folder);
                    let _ = fs::remove_file(&file);
                    let _ = fs::remove_dir(&folder);
                    n += 1;
                }
            });
            for _ in 0..300 {
                let found = masks(&[&run], Path::new("/nowhere"));
                let ok =
                    matches!(&found, Ok(found) if found == &[Mask::File(run.join("server.pem"))]);
                // Stop the churn before a failing assert, so the scope's join can't hang.
                stop.store(!ok, std::sync::atomic::Ordering::Relaxed);
                assert!(ok, "{found:?}");
            }
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        });
    }

    #[test]
    fn masks_refuse_when_a_folder_cant_be_read() {
        let scratch = Scratch::new("unreadable");
        let run = scratch.0.join("run");
        scratch.file("run/locked/a.txt");
        fs::set_permissions(run.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_dir(run.join("locked")).is_ok() {
            eprintln!("masks: skipped, this account reads a mode-000 folder (root)");
            return;
        }
        assert!(matches!(
            masks(&[&run], Path::new("/nowhere")),
            Err(MaskError::Scan)
        ));
        assert!(matches!(
            masks(&[&scratch.0.join("missing")], Path::new("/nowhere")),
            Err(MaskError::Scan)
        ));
    }

    #[test]
    fn masks_sit_over_the_writable_folders_and_under_the_program_and_root_remount() {
        let (program, profile, run) = (
            Path::new("/opt/claude"),
            Path::new("/p/profile"),
            Path::new("/p/run"),
        );
        let found = [
            Mask::Folder(run.join(".ssh")),
            Mask::File(run.join("server.pem")),
        ];
        let arguments = bwrap_arguments(program, profile, run, false, &found, |_| false);
        let text: Vec<&str> = arguments.iter().map(|a| a.to_str().unwrap()).collect();
        let at = |window: &[&str]| {
            text.windows(window.len())
                .position(|w| w == window)
                .unwrap_or_else(|| panic!("{window:?} not in {text:?}"))
        };
        let run_bind = at(&["--bind", "/p/run", "/p/run"]);
        let folder = at(&["--tmpfs", "/p/run/.ssh", "--remount-ro", "/p/run/.ssh"]);
        let file = at(&["--ro-bind", "/dev/null", "/p/run/server.pem"]);
        let program_bind = at(&["--ro-bind", "/opt/claude", "/opt/claude"]);
        let root = at(&["--remount-ro", "/"]);
        assert!(run_bind < folder && folder < file && file < program_bind && program_bind < root);
        let none = bwrap_arguments(program, profile, run, false, &[], |_| false);
        assert_eq!(none.len() + 7, arguments.len());
    }

    #[test]
    fn bwrap_must_be_a_file_someone_may_run() {
        let folder = std::env::temp_dir().join(format!("voice-bwrap-ready-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("bwrap");
        fs::write(&file, "x").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!bwrap_ready(&file));
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(bwrap_ready(&file));
        assert!(!bwrap_ready(&folder));
        assert!(!bwrap_ready(&folder.join("missing")));
        fs::remove_dir_all(folder).unwrap();
    }
}
