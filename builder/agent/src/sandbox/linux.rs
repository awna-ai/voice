//! Linux's sandbox: bubblewrap with the argument list the VL1.1 spike measured against each rule
//! of claude-code.sb (docs/spikes/VL1-linux-sandbox.md), narrowed as that spike asks. The masks
//! for password and key names (VL1.3b), the execute limit (VL1.3c), the egress bridge (VL1.4) and
//! the sign-in callback (VL1.5) are not here yet: until VL1.4 the sandbox has no network at all.

use super::HELPER;
use std::{
    ffi::{CString, OsString},
    fs,
    os::unix::{ffi::OsStrExt, fs::PermissionsExt},
    path::Path,
};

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
/// `/etc/ssl/private`.
const SETTINGS: [&str; 12] = [
    "/etc/ld.so.cache",
    "/etc/ld.so.conf",
    "/etc/ld.so.conf.d",
    "/etc/passwd",
    "/etc/group",
    "/etc/nsswitch.conf",
    "/etc/hosts",
    "/etc/localtime",
    "/etc/ssl/certs",
    "/etc/ssl/openssl.cnf",
    "/etc/ca-certificates",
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
