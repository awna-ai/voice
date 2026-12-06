#![cfg(target_os = "macos")]

mod common;

use common::Scratch;
use std::{
    fs,
    io::{Read, Write},
    net::{TcpListener, UdpSocket},
    os::macos::fs::MetadataExt as _,
    os::unix::fs::{MetadataExt as _, PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

const PROFILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/sandbox/claude-code.sb");
const SKIP: &str =
    "sandbox_profile: skipped, already inside a sandbox (macOS refuses a sandbox inside one)";
const CANARIES: &[&str] = &[
    ".ssh/x",
    ".aws/x",
    ".gnupg/x",
    ".env",
    ".env.local",
    ".environment",
    ".envrc",
    ".npmrc",
    ".netrc",
    ".pgpass",
    "real.pem",
    "real.key",
    "real.p12",
    "real.keychain",
    "real.keychain-db",
    ".credentials.json",
    ".config/gh/x",
    ".docker/config.json",
    "Library/Keychains/x",
    ".password-store/x",
    ".config/anthropic/x",
    ".local/share/keyrings/x",
    ".git-credentials",
    ".local/share/kwalletd/x",
    ".kube/config",
    ".config/gcloud/x",
    ".kube/cache/oidc-login/x",
    ".config/git/credentials",
];

fn available() -> bool {
    let output = Command::new("/usr/bin/sandbox-exec")
        .args(["-p", "(version 1)(allow default)", "/usr/bin/true"])
        .output()
        .expect("run sandbox-exec availability check");
    if output.status.success() {
        return true;
    }
    assert!(
        std::env::var("VOICE_REQUIRE_SANDBOX").as_deref() != Ok("1"),
        "{SKIP}"
    );
    eprintln!("{SKIP}");
    false
}

struct Sandbox {
    program: Scratch,
    profile: Scratch,
    run: Scratch,
    outside: Scratch,
}

impl Sandbox {
    fn new() -> Self {
        Self {
            program: Scratch::new("program"),
            profile: Scratch::new("profile"),
            run: Scratch::new("run"),
            outside: Scratch::new("outside"),
        }
    }
    fn command(&self, program: &str, port: u16, sign_in: &str, omit: Option<&str>) -> Command {
        let mut cmd = Command::new("/usr/bin/sandbox-exec");
        cmd.env_clear().args(["-f", PROFILE]);
        for (name, value) in [
            (
                "PROGRAM",
                fs::canonicalize(program).unwrap().display().to_string(),
            ),
            ("PROFILE_DIR", self.profile.0.display().to_string()),
            ("RUN_DIR", self.run.0.display().to_string()),
            ("PROXY_PORT", port.to_string()),
            ("SIGN_IN", sign_in.to_owned()),
        ] {
            if omit != Some(name) {
                cmd.args(["-D", &format!("{name}={value}")]);
            }
        }
        cmd.current_dir(&self.run.0);
        cmd
    }
    fn run(&self, program: &str, args: &[&str]) -> Output {
        self.command(program, 1, "no", None)
            .arg(program)
            .args(args)
            .output()
            .unwrap()
    }
    fn cat(&self, path: &Path, allowed: bool) {
        let output = self.run("/bin/cat", &[path.to_str().unwrap()]);
        assert_eq!(
            output.status.code(),
            Some(if allowed { 0 } else { 1 }),
            "cat {}: {output:?}",
            path.display()
        );
        if allowed {
            assert_eq!(output.stdout, b"canary");
        }
    }
    fn touch(&self, path: &Path, allowed: bool) {
        let output = self.run("/usr/bin/touch", &[path.to_str().unwrap()]);
        assert_eq!(
            output.status.code(),
            Some(if allowed { 0 } else { 1 }),
            "touch {}: {output:?}",
            path.display()
        );
        if allowed {
            assert!(path.is_file());
        }
    }
}

fn canary(root: &Path, name: &str) -> PathBuf {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "canary").unwrap();
    path
}

#[test]
fn reads_only_the_program_and_two_folders() {
    if !available() {
        return;
    }
    let sb = Sandbox::new();
    for root in [&sb.run.0, &sb.profile.0] {
        sb.cat(&canary(root, "allowed"), true);
    }
    let program = sb.program.0.join("cat");
    fs::copy("/bin/cat", &program).unwrap();
    let signed = Command::new("/usr/bin/codesign")
        .args(["--force", "--sign", "-"])
        .arg(&program)
        .output()
        .unwrap();
    assert_eq!(signed.status.code(), Some(0), "{signed:?}");
    let beside = canary(&sb.program.0, "beside");
    let output = sb.run(program.to_str().unwrap(), &[beside.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let readable = canary(&sb.run.0, "readable");
    let output = sb.run(program.to_str().unwrap(), &[readable.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(output.stdout, b"canary");
}

#[test]
fn refuses_outside_files_and_links_to_them() {
    if !available() {
        return;
    }
    let sb = Sandbox::new();
    let outside = canary(&sb.outside.0, "outside");
    sb.cat(&outside, false);
    let link = sb.run.0.join("link");
    symlink(outside, &link).unwrap();
    sb.cat(&link, false);
}

#[test]
fn refuses_the_persons_terminals_and_system_logs() {
    if !available() {
        return;
    }
    let sb = Sandbox::new();
    let mut paths: Vec<PathBuf> = [
        "/dev/console",
        "/private/var/db/diagnostics",
        "/Library/Logs/DiagnosticReports",
        "/Library/Preferences/SystemConfiguration/preferences.plist",
        "/usr/local",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect();
    for entry in fs::read_dir("/dev").unwrap() {
        let entry = entry.unwrap();
        if entry.file_name().to_string_lossy().starts_with("ttys") {
            paths.push(entry.path());
        }
    }
    let mut checked = 0;
    for path in paths {
        let folder = path.is_dir();
        let readable = if folder {
            fs::read_dir(&path).is_ok()
        } else {
            fs::File::open(&path).is_ok()
        };
        if !readable {
            continue;
        }
        checked += 1;
        let mut child = sb
            .command(if folder { "/bin/ls" } else { "/bin/cat" }, 1, "no", None)
            .arg(if folder { "/bin/ls" } else { "/bin/cat" })
            .arg(&path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        // A refused read exits at once; an allowed one blocks on the terminal. The wait is long so a
        // busy computer's slow start of the sandbox is never read as an allowed read.
        let deadline = Instant::now() + Duration::from_secs(30);
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if Instant::now() >= deadline {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("sandbox read timed out: {}", path.display());
            }
            thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(
            status.code(),
            Some(1),
            "sandbox read allowed: {}",
            path.display()
        );
    }
    eprintln!("sandbox_profile: checked {checked} terminal and system-log paths");
}

#[test]
fn writes_only_the_profile_and_run_folders() {
    if !available() {
        return;
    }
    let sb = Sandbox::new();
    for (root, allowed) in [
        (&sb.run.0, true),
        (&sb.profile.0, true),
        (&sb.program.0, false),
        (&sb.outside.0, false),
    ] {
        sb.touch(&root.join("new"), allowed);
    }
}

#[test]
fn folder_roots_cannot_move_but_their_contents_stay_writable() {
    if !available() {
        return;
    }
    for profile in [true, false] {
        let sb = Sandbox::new();
        for root in [&sb.profile.0, &sb.run.0] {
            sb.touch(&root.join("file"), true);
            let folder = root.join("subfolder");
            let output = sb.run("/bin/mkdir", &[folder.to_str().unwrap()]);
            assert_eq!(output.status.code(), Some(0), "{output:?}");
            assert!(folder.is_dir());
            sb.touch(&folder.join("file"), true);
        }
        let (source, destination) = if profile {
            (&sb.profile.0, sb.run.0.join("moved-profile"))
        } else {
            (&sb.run.0, sb.profile.0.join("moved-run"))
        };
        let output = sb.run(
            "/bin/mv",
            &[source.to_str().unwrap(), destination.to_str().unwrap()],
        );
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(source.is_dir());
        assert!(!destination.exists());
    }
}

#[test]
fn folders_stay_private_but_file_modes_can_change() {
    if !available() {
        return;
    }
    let sb = Sandbox::new();
    let group_check = Scratch::new("group-check");
    let output = Command::new("/usr/bin/chgrp")
        .arg("everyone")
        .arg(&group_check.0)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    for root in [&sb.profile.0, &sb.run.0] {
        assert!(!voice_agent::sandbox::has_acl(root).unwrap());
        fs::set_permissions(root, fs::Permissions::from_mode(0o700)).unwrap();
        let output = sb.run("/bin/chmod", &["777", root.to_str().unwrap()]);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert_eq!(
            fs::metadata(root).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let output = sb.run(
            "/bin/chmod",
            &[
                "+a",
                "everyone allow list,search,read",
                root.to_str().unwrap(),
            ],
        );
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(!voice_agent::sandbox::has_acl(root).unwrap());
        let flags = fs::metadata(root).unwrap().st_flags();
        let output = sb.run("/usr/bin/chflags", &["uchg", root.to_str().unwrap()]);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert_eq!(fs::metadata(root).unwrap().st_flags(), flags);
        let gid = fs::metadata(root).unwrap().gid();
        let output = sb.run("/usr/bin/chgrp", &["everyone", root.to_str().unwrap()]);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert_eq!(fs::metadata(root).unwrap().gid(), gid);
        let file = canary(root, "file");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        let output = sb.run("/bin/chmod", &["644", file.to_str().unwrap()]);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o644
        );
        let output = sb.run(
            "/bin/chmod",
            &["+a", "everyone allow read", file.to_str().unwrap()],
        );
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert!(voice_agent::sandbox::has_acl(&file).unwrap());
    }
}

#[test]
fn setattrlist_cannot_open_the_folders() {
    if !available() {
        return;
    }
    match Command::new("cc").arg("--version").output() {
        Ok(output) if output.status.success() => (),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("sandbox_profile: skipped, cc is not installed");
            return;
        }
        other => panic!("cc availability check failed: {other:?}"),
    }
    let sb = Sandbox::new();
    let source = sb.program.0.join("setattrlist.c");
    let program = sb.program.0.join("setattrlist");
    fs::write(
        &source,
        r#"#include <sys/attr.h>
#include <unistd.h>
int main(int argc, char **argv) {
    if (argc != 2) return 4;
    struct attrlist attrs = {0};
    attrs.bitmapcount = ATTR_BIT_MAP_COUNT;
    attrs.commonattr = ATTR_CMN_ACCESSMASK;
    u_int32_t mode = 0777;
    int mode_result = setattrlist(argv[1], &attrs, &mode, sizeof(mode), 0);
    attrs.commonattr = ATTR_CMN_GRPID;
    gid_t group = 12;
    int group_result = setattrlist(argv[1], &attrs, &group, sizeof(group), 0);
    return (mode_result == 0 ? 1 : 0) | (group_result == 0 ? 2 : 0);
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
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let control = Scratch::new("setattrlist-control");
    fs::set_permissions(&control.0, fs::Permissions::from_mode(0o700)).unwrap();
    let output = Command::new("/usr/bin/sandbox-exec")
        .args(["-p", "(version 1)(allow default)"])
        .arg(&program)
        .arg(&control.0)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3), "{output:?}");
    let metadata = fs::metadata(&control.0).unwrap();
    assert_eq!(metadata.permissions().mode() & 0o777, 0o777);
    assert_eq!(metadata.gid(), 12);
    for folder in [&sb.profile.0, &sb.run.0] {
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
        let gid = fs::metadata(folder).unwrap().gid();
        let output = sb.run(program.to_str().unwrap(), &[folder.to_str().unwrap()]);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        let metadata = fs::metadata(folder).unwrap();
        assert_eq!(metadata.permissions().mode() & 0o777, 0o700);
        assert_eq!(metadata.gid(), gid);
        assert!(!voice_agent::sandbox::has_acl(folder).unwrap());
    }
}

#[test]
fn trustd_services_are_refused_only_under_the_profile() {
    if !available() {
        return;
    }
    match Command::new("cc").arg("--version").output() {
        Ok(output) if output.status.success() => (),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("sandbox_profile: skipped, cc is not installed");
            return;
        }
        other => panic!("cc availability check failed: {other:?}"),
    }
    let sb = Sandbox::new();
    let source = sb.program.0.join("trustd.c");
    let program = sb.program.0.join("trustd");
    fs::write(
        &source,
        r#"#include <mach/mach.h>
#include <servers/bootstrap.h>
int main(void) {
    mach_port_t port;
    kern_return_t agent = bootstrap_look_up(bootstrap_port, "com.apple.trustd.agent", &port);
    kern_return_t system = bootstrap_look_up(bootstrap_port, "com.apple.trustd", &port);
    return agent == KERN_SUCCESS || system == KERN_SUCCESS ? 0 : 1;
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
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let output = Command::new("/usr/bin/sandbox-exec")
        .args(["-p", "(version 1)(allow default)"])
        .arg(&program)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let output = sb.run(program.to_str().unwrap(), &[]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
}

#[test]
fn signing_in_cannot_overwrite_the_helper() {
    if !available() {
        return;
    }
    let sb = Sandbox::new();
    let helper = sb.run.0.join("open-sign-in");
    let contents = b"#!/bin/bash\nexit 0\n";
    fs::write(&helper, contents).unwrap();
    fs::set_permissions(&helper, fs::Permissions::from_mode(0o700)).unwrap();
    let output = sb
        .command("/bin/bash", 1, "yes", None)
        .args([
            "/bin/bash",
            "-c",
            "printf changed > \"$0\"",
            helper.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(fs::read(helper).unwrap(), contents);
}

#[test]
fn denies_every_secret_in_both_letter_cases() {
    if !available() {
        return;
    }
    // Separate roots avoid case-insensitive filesystems reusing the first spelling.
    for upper in [false, true] {
        let sb = Sandbox::new();
        for name in CANARIES {
            let name = if upper {
                name.to_uppercase()
            } else {
                (*name).to_owned()
            };
            let path = canary(&sb.run.0, &name);
            sb.cat(&path, false);
            sb.touch(&path, false);
            if voice_core::deny::DenyList::builtin()
                .denied_relative(path.parent().unwrap().strip_prefix(&sb.run.0).unwrap())
            {
                sb.touch(
                    &path
                        .parent()
                        .unwrap()
                        .join(if upper { "NEW" } else { "new" }),
                    false,
                );
            }
        }
    }
}

#[test]
fn canaries_match_the_core_deny_list() {
    if !available() {
        return;
    }
    let deny = voice_core::deny::DenyList::builtin();
    for name in CANARIES {
        for spelling in [(*name).to_owned(), name.to_uppercase()] {
            assert!(deny.denied_relative(Path::new(&spelling)), "{spelling}");
        }
    }
}

#[test]
fn near_misses_stay_readable() {
    if !available() {
        return;
    }
    let sb = Sandbox::new();
    for name in [
        "monkey.txt",
        "keys.md",
        "a.keyring",
        "docker/config.json",
        ".docker/other.json",
        "envelope.txt",
    ] {
        sb.cat(&canary(&sb.run.0, name), true);
    }
}

#[test]
fn only_the_profiles_own_login_is_allowed() {
    if !available() {
        return;
    }
    let sb = Sandbox::new();
    for (root, name, allowed) in [
        (&sb.profile.0, ".credentials.json", true),
        (&sb.run.0, ".credentials.json", false),
        (&sb.profile.0, "sub/.credentials.json", false),
    ] {
        let path = canary(root, name);
        sb.cat(&path, allowed);
        sb.touch(&path, allowed);
    }
}

#[test]
fn network_reaches_only_the_proxy_port() {
    if !available() {
        return;
    }
    let sb = Sandbox::new();
    let proxy = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = proxy.local_addr().unwrap().port();
    let udp = UdpSocket::bind(("127.0.0.1", port)).unwrap();
    udp.set_read_timeout(Some(Duration::from_millis(500)))
        .unwrap();
    proxy.set_nonblocking(true).unwrap();
    let responder = thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(7);
        loop {
            match proxy.accept() {
                Ok((mut stream, _)) => {
                    stream.set_nonblocking(false).unwrap();
                    stream
                        .set_read_timeout(Some(Duration::from_secs(5)))
                        .unwrap();
                    let mut request = [0; 4096];
                    assert!(stream.read(&mut request).unwrap() > 0);
                    stream.write_all(b"HTTP/1.0 200 OK\r\n\r\nok").unwrap();
                    return;
                }
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline =>
                {
                    thread::sleep(Duration::from_millis(10))
                }
                Err(e) => panic!("proxy did not get a request: {e}"),
            }
        }
    });
    let output = sb
        .command("/usr/bin/curl", port, "no", None)
        .args([
            "/usr/bin/curl",
            "-sS",
            "-m5",
            &format!("http://127.0.0.1:{port}/"),
        ])
        .output()
        .unwrap();
    responder.join().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, b"ok");
    let mut child = sb
        .command("/usr/bin/nc", port, "no", None)
        .args(["/usr/bin/nc", "-u", "-w1", "127.0.0.1", &port.to_string()])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    // A denied connection can close stdin before the canary is written.
    let _ = child.stdin.take().unwrap().write_all(b"hi\n");
    child.wait().unwrap();
    let mut datagram = [0; 64];
    let error = udp.recv_from(&mut datagram).unwrap_err();
    assert!(
        matches!(
            error.kind(),
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
        ),
        "UDP receive failed unexpectedly: {error}"
    );
    for host in ["127.0.0.1", "[::1]"] {
        let listener = TcpListener::bind(if host == "127.0.0.1" {
            "127.0.0.1:0"
        } else {
            "[::1]:0"
        })
        .unwrap();
        let other = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let output = sb
            .command("/usr/bin/curl", port, "no", None)
            .args([
                "/usr/bin/curl",
                "-sS",
                "-m5",
                &format!("http://{host}:{other}/"),
            ])
            .output()
            .unwrap();
        assert!(
            output.status.code().is_some_and(|code| code != 0),
            "{output:?}"
        );
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
}

#[test]
fn only_sign_in_can_listen() {
    if !available() {
        return;
    }
    let sb = Sandbox::new();
    for (sign_in, address) in [
        ("no", Some("127.0.0.1")),
        ("no", None),
        ("yes", Some("127.0.0.1")),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let mut command = sb.command("/usr/bin/nc", 1, sign_in, None);
        command.args(["/usr/bin/nc", "-l"]);
        if let Some(address) = address {
            command.arg(address);
        }
        let mut child = command
            .arg(port.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let status = if sign_in == "yes" {
            thread::sleep(Duration::from_millis(500));
            child.try_wait().unwrap()
        } else {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                let status = child.try_wait().unwrap();
                if status.is_some() || Instant::now() >= deadline {
                    break status;
                }
                thread::sleep(Duration::from_millis(50));
            }
        };
        if status.is_none() {
            child.kill().unwrap();
        }
        let output = child.wait_with_output().unwrap();
        if sign_in == "yes" {
            assert!(status.is_none(), "{output:?}");
        } else {
            assert!(
                status.is_some_and(|status| status.code().is_some_and(|code| code != 0)),
                "{output:?}"
            );
            assert!(!output.stderr.is_empty());
        }
    }
}

#[test]
fn all_parameters_are_required_before_the_program_runs() {
    if !available() {
        return;
    }
    let sb = Sandbox::new();
    for name in ["PROGRAM", "PROFILE_DIR", "RUN_DIR", "PROXY_PORT", "SIGN_IN"] {
        let marker = sb.run.0.join("ran");
        let output = sb
            .command("/usr/bin/touch", 1, "no", Some(name))
            .arg("/usr/bin/touch")
            .arg(&marker)
            .output()
            .unwrap();
        assert!(
            output.status.code().is_some_and(|code| code != 0),
            "missing {name}: {output:?}"
        );
        assert!(!marker.exists(), "program ran without {name}");
    }
}

#[test]
fn starts_only_the_program_and_the_keychain_program() {
    if !available() {
        return;
    }
    let sb = Sandbox::new();
    for program in ["/usr/bin/true", "/bin/echo"] {
        let output = sb.run("/bin/bash", &["-c", program]);
        assert_eq!(output.status.code(), Some(126), "{output:?}");
    }
    let output = sb.run("/bin/bash", &["-c", "/usr/bin/security help"]);
    assert_ne!(output.status.code(), Some(126));
    assert!(!String::from_utf8_lossy(&output.stderr).contains("Operation not permitted"));
    let output = sb.run("/bin/bash", &["-c", "exit 0"]);
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn the_helper_runs_only_while_signing_in() {
    if !available() {
        return;
    }
    let sb = Sandbox::new();
    let helper = sb.run.0.join("open-sign-in");
    fs::write(
        &helper,
        "#!/bin/bash\numask 077\nprintf '%s\\n' \"$1\" > \"${0%/*}/sign-in-link\"\n",
    )
    .unwrap();
    fs::set_permissions(&helper, fs::Permissions::from_mode(0o700)).unwrap();
    let link = sb.run.0.join("sign-in-link");
    for sign_in in ["yes", "no"] {
        let output = sb
            .command("/bin/bash", 1, sign_in, None)
            .args([
                "/bin/bash",
                "-c",
                "\"$0\" 'https://claude.com/cai/oauth/authorize?code=true&client_id=9d1c250a-e61b-44d9-88ed-5944d1962f5e&response_type=code&redirect_uri=http%3A%2F%2Flocalhost%3A59244%2Fcallback&scope=user%3Aprofile&code_challenge=x&code_challenge_method=S256&state=y'",
                helper.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        if sign_in == "yes" {
            assert!(output.status.success(), "{output:?}");
            assert_eq!(
                fs::read(&link).unwrap(),
                b"https://claude.com/cai/oauth/authorize?code=true&client_id=9d1c250a-e61b-44d9-88ed-5944d1962f5e&response_type=code&redirect_uri=http%3A%2F%2Flocalhost%3A59244%2Fcallback&scope=user%3Aprofile&code_challenge=x&code_challenge_method=S256&state=y\n"
            );
            fs::remove_file(&link).unwrap();
        } else {
            assert_eq!(output.status.code(), Some(126), "{output:?}");
            assert!(!link.exists());
        }
    }
}

// A Keychain file of the test's own avoids every person's Keychain and works where the login
// Keychain is locked, as in an ssh session. The sandboxed security's default search list (the
// login Keychain, no path given) is not exercised here; the Library/Keychains and *.keychain-db
// canaries in denies_every_secret_in_both_letter_cases cover its files.
struct TestKeychain {
    _scratch: Scratch,
    path: PathBuf,
}

impl TestKeychain {
    fn new() -> Self {
        let scratch = Scratch::new("keychain");
        let path = scratch.0.join("test.keychain-db");
        let keychain = Self {
            _scratch: scratch,
            path,
        };
        let password = random_hex();
        let created = Command::new("/usr/bin/security")
            .args(["create-keychain", "-p", &password])
            .arg(&keychain.path)
            .output()
            .unwrap()
            .status;
        assert!(created.success(), "couldn't create the test Keychain");
        let unlocked = Command::new("/usr/bin/security")
            .args(["unlock-keychain", "-p", &password])
            .arg(&keychain.path)
            .output()
            .unwrap()
            .status;
        assert!(unlocked.success(), "couldn't unlock the test Keychain");
        keychain
    }
}

impl Drop for TestKeychain {
    fn drop(&mut self) {
        let deleted = Command::new("/usr/bin/security")
            .arg("delete-keychain")
            .arg(&self.path)
            .output()
            .expect("delete the test Keychain")
            .status;
        if !std::thread::panicking() {
            assert!(deleted.success(), "couldn't delete the test Keychain");
        }
    }
}

fn random_hex() -> String {
    let mut random = [0u8; 16];
    fs::File::open("/dev/urandom")
        .unwrap()
        .read_exact(&mut random)
        .unwrap();
    format!("{:032x}", u128::from_ne_bytes(random))
}

#[test]
fn the_keychain_stays_closed() {
    if !available() {
        return;
    }
    let sb = Sandbox::new();
    let keychain = TestKeychain::new();
    let readable = format!("voice-sandbox-test-{}", random_hex());
    let created = Command::new("/usr/bin/security")
        .args([
            "add-generic-password",
            "-a",
            "voice-test",
            "-s",
            &readable,
            "-w",
            "unused",
        ])
        .arg(&keychain.path)
        .output()
        .unwrap()
        .status;
    assert!(created.success(), "couldn't create the test Keychain item");
    let unreadable = format!("voice-sandbox-test-{}", random_hex());
    let added = sb
        .command("/bin/bash", 1, "no", None)
        .args([
            "/usr/bin/security",
            "add-generic-password",
            "-a",
            "voice-test",
            "-s",
            &unreadable,
            "-w",
            "unused",
        ])
        .arg(&keychain.path)
        .output()
        .unwrap()
        .status;
    let found = sb
        .command("/bin/bash", 1, "no", None)
        .args([
            "/usr/bin/security",
            "find-generic-password",
            "-s",
            &readable,
        ])
        .arg(&keychain.path)
        .output()
        .unwrap()
        .status;
    assert!(!added.success(), "the sandbox wrote a Keychain item");
    assert!(!found.success(), "the sandbox found the test Keychain item");
    let readable_found = Command::new("/usr/bin/security")
        .args(["find-generic-password", "-s", &readable])
        .arg(&keychain.path)
        .output()
        .unwrap()
        .status;
    assert!(
        readable_found.success(),
        "the test Keychain item went missing"
    );
    let unreadable_found = Command::new("/usr/bin/security")
        .args(["find-generic-password", "-s", &unreadable])
        .arg(&keychain.path)
        .output()
        .unwrap()
        .status;
    assert!(
        !unreadable_found.success(),
        "the sandbox's item is in the test Keychain"
    );
}
