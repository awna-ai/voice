//! VL1.4: on Linux the sandbox has no route out, and its one way to Claude is the bridge to
//! Voice's egress proxy, whose host allow-list still decides every connection. Needs bubblewrap
//! and `cc`; `VOICE_REQUIRE_SANDBOX=1` makes a skip a failure.
#![cfg(target_os = "linux")]

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};
use voice_agent::{
    egress::Egress,
    sandbox::{self, Launch, RunFolder},
};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "voice-egress-linux-{}-{}-a-name-long-enough-that-the-socket-path-passes-108-bytes",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        // Private, as Voice's app folder is: the profile's parent must be (VL1.3a).
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        Self(fs::canonicalize(path).unwrap())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn skip(why: &str) -> bool {
    let skip = format!("egress_linux: skipped, {why}");
    assert!(
        std::env::var("VOICE_REQUIRE_SANDBOX").as_deref() != Ok("1"),
        "{skip}"
    );
    eprintln!("{skip}");
    false
}

fn ready() -> bool {
    if !Path::new(sandbox::BWRAP).is_file() {
        return skip("bubblewrap is not installed");
    }
    if sandbox::landlock_abi() < 1 {
        return skip("this kernel has no Landlock");
    }
    match Command::new("cc").arg("--version").output() {
        Ok(output) if output.status.success() => true,
        _ => skip("cc is not installed"),
    }
}

const PROBE: &str = r#"#include <arpa/inet.h>
#include <errno.h>
#include <netinet/in.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>
static int dial(const char *address, int port) {
    struct sockaddr_in target = {0};
    target.sin_family = AF_INET;
    target.sin_port = htons(port);
    inet_pton(AF_INET, address, &target.sin_addr);
    int socket_fd = socket(AF_INET, SOCK_STREAM, 0);
    if (connect(socket_fd, (struct sockaddr *)&target, sizeof target) < 0) {
        int error = errno;
        close(socket_fd);
        return -error;
    }
    return socket_fd;
}
int main(void) {
    int out = dial("1.1.1.1", 443);
    printf("out %d\n", out < 0 ? -out : 0);
    const char *proxy = getenv("HTTPS_PROXY");
    const char *colon = proxy ? strrchr(proxy, ':') : NULL;
    int bridge = colon ? dial("127.0.0.1", atoi(colon + 1)) : -1;
    if (bridge < 0) {
        printf("proxy unreachable %d\n", -bridge);
        return 0;
    }
    const char *request = "CONNECT 127.0.0.1:1 HTTP/1.1\r\n\r\n";
    if (write(bridge, request, strlen(request)) < 0) return 1;
    char answer[64] = {0};
    ssize_t got = read(bridge, answer, sizeof answer - 1);
    printf("proxy %.3s\n", got > 12 ? answer + 9 : "none");
    return 0;
}
"#;

#[test]
fn the_sandbox_reaches_only_the_egress_proxy_through_the_bridge() {
    if !ready() {
        return;
    }
    let scratch = Scratch::new();
    let source = scratch.0.join("egress-probe.c");
    let program = scratch.0.join("egress-probe");
    fs::write(&source, PROBE).unwrap();
    let output = Command::new("cc")
        .arg(&source)
        .arg("-o")
        .arg(&program)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let profile = scratch.0.join("profile");
    fs::create_dir(&profile).unwrap();
    fs::set_permissions(&profile, fs::Permissions::from_mode(0o700)).unwrap();
    let egress = Egress::start().unwrap();
    let launch = Launch::new(
        &program,
        &profile,
        &scratch.0.join("home"),
        RunFolder::Fresh,
        egress.port(),
        false,
    )
    .unwrap();
    let socket = launch
        .egress_socket()
        .expect("a sandboxed launch has a relay")
        .to_owned();
    // Longer than a Unix socket's address may be: the relay and the bridge must not care.
    assert!(socket.as_os_str().len() > 108, "{socket:?}");
    assert_eq!(
        fs::symlink_metadata(&socket).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let output = launch.command(&[]).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let lines: Vec<String> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        lines,
        [
            // No route out of the sandbox's own network.
            format!("out {}", libc::ENETUNREACH),
            // The bridge reached the proxy, and its allow-list refused a target it doesn't list.
            "proxy 403".to_owned(),
        ]
    );
    drop(launch);
    assert!(!socket.exists());
    egress.stop();
}
