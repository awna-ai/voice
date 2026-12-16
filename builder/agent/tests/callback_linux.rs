//! VL1.5: the host callback listener reaches only Claude Code inside the sandbox. Needs bubblewrap
//! and `cc`; `VOICE_REQUIRE_SANDBOX=1` makes a skip a failure.
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Read, Write},
    net::{Ipv4Addr, Shutdown, TcpListener, TcpStream},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};
use voice_agent::{
    claude::SignIn,
    egress::Egress,
    sandbox::{self, Launch, Link, RunFolder},
};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "voice-callback-linux-{}-{}-a-name-long-enough-that-the-socket-path-passes-108-bytes",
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
    let skip = format!("callback_linux: skipped, {why}");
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
#include <netinet/in.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <unistd.h>
int main(int argc, char **argv) {
    if (argc < 2) return 1;
    int port = atoi(argv[argc - 1]);
    int listener = socket(AF_INET, SOCK_STREAM, 0);
    struct sockaddr_in address = {0};
    address.sin_family = AF_INET;
    address.sin_port = htons(port);
    address.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    if (listener < 0 || bind(listener, (struct sockaddr *)&address, sizeof address) || listen(listener, 1)) return 2;
    char link[1024];
    snprintf(link, sizeof link, "https://platform.claude.com/oauth/authorize?client_id=9d1c250a-e61b-44d9-88ed-5944d1962f5e&response_type=code&redirect_uri=http%%3A%%2F%%2Flocalhost%%3A%d%%2Fcallback&state=x", port);
    const char *browser = getenv("BROWSER");
    if (!browser) return 3;
    pid_t child = fork();
    if (child < 0) return 4;
    if (!child) {
        char *args[] = {(char *)browser, link, NULL};
        execv(browser, args);
        _exit(5);
    }
    int status;
    if (waitpid(child, &status, 0) < 0 || !WIFEXITED(status) || WEXITSTATUS(status)) return 6;
    int client = accept(listener, NULL, NULL);
    if (client < 0) return 7;
    char request[4096] = {0};
    size_t used = 0;
    while (used < sizeof request - 1) {
        ssize_t got = read(client, request + used, 1);
        if (got <= 0) return 8;
        used += got;
        if (used >= 4 && !memcmp(request + used - 4, "\r\n\r\n", 4)) break;
    }
    char method[16], path[2048];
    if (sscanf(request, "%15s %2047s", method, path) != 2) return 9;
    char response[4096];
    int size = snprintf(response, sizeof response, "HTTP/1.0 200 OK\r\n\r\nprobe got %s", path);
    size_t sent = 0;
    while (sent < (size_t)size) {
        ssize_t count = write(client, response + sent, size - sent);
        if (count <= 0) return 10;
        sent += count;
    }
    /* Keep the parent alive until the browser has read the reply: its exit ends the bridge. */
    if (shutdown(client, SHUT_WR)) return 11;
    char rest[256];
    while (read(client, rest, sizeof rest) > 0) {}
    close(client);
    close(listener);
    return 0;
}
"#;

// A failed assertion must not leave the sandbox's program running.
struct Probe(std::process::Child);
impl Drop for Probe {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn the_browser_callback_reaches_the_sign_in_program_inside_the_sandbox() {
    if !ready() {
        return;
    }
    let scratch = Scratch::new();
    let source = scratch.0.join("callback-probe.c");
    let program = scratch.0.join("callback-probe");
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
    let free = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let egress = Egress::start().unwrap();
    let launch = Launch::new(
        &program,
        &profile,
        &scratch.0.join("home"),
        RunFolder::Fresh,
        egress.port(),
        true,
    )
    .unwrap();
    let sockets: Vec<_> = fs::read_dir(launch.run_folder())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("callback-")
        })
        .collect();
    assert_eq!(sockets.len(), 1);
    assert!(sockets[0].as_os_str().len() > 108);
    let mut probe = Probe(launch.command(&[&port.to_string()]).spawn().unwrap());
    let started = Instant::now();
    let link = loop {
        match launch.sign_in_link(SignIn::Console) {
            Link::Ready(link) => break link,
            Link::Refused => panic!("the probe's sign-in link was refused"),
            Link::NotYet => (),
        }
        assert!(
            probe.0.try_wait().unwrap().is_none(),
            "the probe ended before signing in"
        );
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "no sign-in link"
        );
        thread::sleep(Duration::from_millis(10));
    };
    launch.open_callback(&link).unwrap();
    let mut browser = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    browser
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    browser
        .write_all(b"GET /callback?code=made-up&state=x HTTP/1.0\r\n\r\n")
        .unwrap();
    let mut reply = String::new();
    browser.read_to_string(&mut reply).unwrap();
    browser.shutdown(Shutdown::Write).unwrap();
    assert!(
        reply.contains("probe got /callback?code=made-up&state=x"),
        "{reply:?}"
    );
    let started = Instant::now();
    let status = loop {
        if let Some(status) = probe.0.try_wait().unwrap() {
            break status;
        }
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the probe did not exit"
        );
        thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(status.code(), Some(0));
    assert!(!sockets[0].exists());
    drop(probe);
    drop(launch);
    egress.stop();
}
