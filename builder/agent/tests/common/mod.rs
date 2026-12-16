#![allow(dead_code)]

use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use voice_agent::{
    claude::Claude,
    ledger::{Cap, Clock, Session},
    provider::Brief,
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(label: &str) -> Self {
        loop {
            let path = std::env::temp_dir().join(format!(
                "voice-agent-{label}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path.canonicalize().unwrap()),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create scratch directory: {error}"),
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The part of every stub that records how it was run, beside itself.
const RECORD: &str = r#"#!/bin/sh
here="$(cd "$(dirname "$0")" && pwd -P)"
n=$(ls "$here" | grep -c '^argv')
for a in "$@"; do printf '%s\n' "$a"; done > "$here/argv$n"
pwd -P > "$here/cwd"
if [ "${ANTHROPIC_API_KEY+x}" != x ]; then
    echo unset
elif [ "$ANTHROPIC_API_KEY" = 'sk-ant-api03-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa' ]; then
    echo match
else
    echo mismatch
fi > "$here/key$n"
(unset ANTHROPIC_API_KEY; env) > "$here/env$n"
printf '%s %s %s\n' "$1" "${CLAUDE_CONFIG_DIR:-}" "${CLAUDECODE+set}" | sed 's/ $/ unset/' >> "$here/profiles"
cat > "$here/stdin"
if [ -n "${CLAUDECODE+x}" ]; then echo set; else echo unset; fi > "$here/claudecode"
if [ -n "${CLAUDE_CODE_ENTRYPOINT+x}" ]; then echo set; else echo unset; fi > "$here/entrypoint"
printf '%s' "${PB_AGENT_TEST_KEEP:-}" > "$here/keep"
"#;

/// A stub `claude` in a folder of its own: `body` runs after the recording part.
pub struct Stub {
    pub folder: Scratch,
}

impl Stub {
    pub fn new(body: &str) -> Self {
        let folder = Scratch::new("stub");
        let program = folder.0.join("claude");
        fs::write(&program, format!("{RECORD}{body}\n")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        Stub { folder }
    }
    /// A stub that prints `reply` and exits with `code`.
    pub fn replying(reply: &str, code: i32) -> Self {
        let stub = Self::new("cat \"$here/reply\"\nexit \"$(cat \"$here/code\")\"");
        fs::write(stub.folder.0.join("reply"), reply).unwrap();
        fs::write(stub.folder.0.join("code"), code.to_string()).unwrap();
        stub
    }
    pub fn program(&self) -> PathBuf {
        self.folder.0.join("claude")
    }
    pub fn claude(&self) -> Claude {
        Claude::at(self.program(), self.profile())
    }
    pub fn profile(&self) -> PathBuf {
        private_profile(&self.folder.0)
    }
    /// The argv of the stub's `n`th run, or `None` when it never ran that often.
    pub fn argv(&self, n: usize) -> Option<Vec<String>> {
        let text = fs::read_to_string(self.folder.0.join(format!("argv{n}"))).ok()?;
        Some(text.lines().map(str::to_owned).collect())
    }
    pub fn ran(&self) -> bool {
        self.argv(0).is_some()
    }
    pub fn file(&self, name: &str) -> String {
        fs::read_to_string(self.folder.0.join(name)).unwrap()
    }
}

/// An `ok` reply carrying `output`, the usage and the cost.
pub fn ok_reply(output: &Value) -> String {
    json!({
        "type": "result", "subtype": "success", "is_error": false, "result": "",
        "session_id": "s-1", "total_cost_usd": 0.0123,
        "usage": {"input_tokens": 1200, "output_tokens": 300, "cache_creation_input_tokens": 7, "cache_read_input_tokens": 9},
        "structured_output": output,
    })
    .to_string()
}

pub fn fixed_time() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_793_000_000)
}

pub fn fixed_clock() -> Clock {
    Box::new(fixed_time)
}

pub fn session(home: &Path) -> Session {
    Session::open_with_clock(home, "wren", Cap::default(), fixed_clock()).unwrap()
}

pub fn state(home: &Path) -> PathBuf {
    home.join(".claude/state/wren")
}

pub fn ledger(home: &Path) -> Option<String> {
    fs::read_to_string(state(home).join("runs.jsonl")).ok()
}

pub fn ledger_lines(home: &Path) -> Vec<Value> {
    ledger(home)
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

pub fn schema() -> Value {
    json!({"type": "object", "properties": {"labels": {"type": "array"}}, "required": ["labels"]})
}

pub fn call<'a>(prompt: &'a str, schema: &'a Value) -> Brief<'a> {
    Brief {
        step: "label",
        system: "Label each record.",
        prompt,
        model: "sonnet",
        schema,
        sources: &[voice_core::ceilings::Source::ClaudeHistory],
    }
}

/// A ledger line for `day` costing `cost`.
pub fn spent_line(day: &str, cost: f64) -> String {
    json!({"at": format!("{day}T12:00:00Z"), "day": day, "agent": "claude-code", "step": "label",
           "model": "sonnet", "outcome": "ok", "seconds": 1.0, "input_tokens": 1, "output_tokens": 1,
           "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0, "cost_usd": cost,
           "cost_from": "claude"})
    .to_string()
}

pub fn seed_ledger(home: &Path, lines: &[String]) {
    let state = state(home);
    fs::create_dir_all(&state).unwrap();
    fs::set_permissions(home.join(".claude"), fs::Permissions::from_mode(0o700)).unwrap();
    fs::set_permissions(
        home.join(".claude/state"),
        fs::Permissions::from_mode(0o700),
    )
    .unwrap();
    fs::set_permissions(&state, fs::Permissions::from_mode(0o700)).unwrap();
    let mut text = lines.join("\n");
    text.push('\n');
    fs::write(state.join("runs.jsonl"), text).unwrap();
    fs::set_permissions(state.join("runs.jsonl"), fs::Permissions::from_mode(0o600)).unwrap();
}

/// A plan status event, with invented session identifiers.
pub fn rate_limit_line(status: &str) -> String {
    json!({"type":"rate_limit_event","rate_limit_info":{"status":status,"resetsAt":1793003600,"rateLimitType":"five_hour","utilization":0.91},"uuid":"event-1","session_id":"s-1"}).to_string()
}

pub fn private_profile(folder: &Path) -> PathBuf {
    let profile = folder.join("profile");
    fs::create_dir_all(&profile).unwrap();
    fs::set_permissions(&profile, fs::Permissions::from_mode(0o700)).unwrap();
    profile
}

pub fn assert_launch_env(stub: &Stub, n: usize, profile: &Path) {
    let text = stub.file(&format!("env{n}"));
    let env: std::collections::HashMap<_, _> = text
        .lines()
        .filter_map(|line| line.split_once('='))
        .collect();
    for name in [
        "ANTHROPIC_API_KEY",
        "CLAUDECODE",
        "CLAUDE_CODE_ENTRYPOINT",
        "ANTHROPIC_BASE_URL",
        "CLAUDE_CODE_USE_BEDROCK",
        "PB_AGENT_TEST_KEEP",
    ] {
        assert!(
            !env.contains_key(name),
            "parent variable reached child: {name}"
        );
    }
    assert!(
        env.get("CLAUDE_CONFIG_DIR")
            .is_some_and(|value| Path::new(value) == profile.canonicalize().unwrap())
    );
    assert!(env.get("HTTPS_PROXY").is_some_and(|value| {
        value
            .strip_prefix("http://127.0.0.1:")
            .and_then(|port| port.parse::<u16>().ok())
            .is_some_and(|port| port != 0)
    }));
    assert!(
        env.get("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC")
            .is_some_and(|value| *value == "1")
    );
}

use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{Arc, atomic::AtomicBool, mpsc},
    thread,
};

#[derive(Debug)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub headers: String,
    pub body: Value,
    pub raw: String,
}
pub struct HttpServer {
    pub url: String,
    requests: mpsc::Receiver<Request>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl HttpServer {
    pub fn new(status: u16, body: String, headers: String, respond: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let (tx, requests) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let worker = thread::spawn(move || {
            while !stopped.load(Ordering::SeqCst) {
                let (mut socket, _) = match listener.accept() {
                    Ok(found) => found,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    Err(error) => panic!("accept: {error}"),
                };
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut bytes = Vec::new();
                let end = loop {
                    let mut byte = [0];
                    if socket.read_exact(&mut byte).is_err() {
                        return;
                    }
                    bytes.push(byte[0]);
                    if bytes.ends_with(b"\r\n\r\n") {
                        break bytes.len();
                    }
                };
                let raw_head = String::from_utf8(bytes).unwrap();
                let head = raw_head.to_ascii_lowercase();
                let length = head
                    .lines()
                    .find_map(|line| {
                        line.strip_prefix("content-length:")
                            .and_then(|v| v.trim().parse::<usize>().ok())
                    })
                    .unwrap_or(0);
                let mut payload = vec![0; length];
                socket.read_exact(&mut payload).unwrap();
                let mut line = head[..end].split_whitespace();
                tx.send(Request {
                    method: line.next().unwrap().into(),
                    path: line.next().unwrap().into(),
                    headers: head,
                    raw: format!("{raw_head}{}", String::from_utf8_lossy(&payload)),
                    body: if payload.is_empty() {
                        Value::Null
                    } else {
                        serde_json::from_slice(&payload).unwrap()
                    },
                })
                .unwrap();
                if !respond {
                    while !stopped.load(Ordering::SeqCst) {
                        thread::sleep(Duration::from_millis(5));
                    }
                    return;
                }
                let response = format!(
                    "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes());
            }
        });
        Self {
            url,
            requests,
            stop,
            worker: Some(worker),
        }
    }
    pub fn replying(status: u16, body: Value) -> Self {
        Self::new(status, body.to_string(), String::new(), true)
    }
    pub fn silent() -> Self {
        Self::new(200, String::new(), String::new(), false)
    }
    pub fn request(&self) -> Request {
        self.requests.recv_timeout(Duration::from_secs(3)).unwrap()
    }
    pub fn no_request(&self) {
        assert!(matches!(
            self.requests.recv_timeout(Duration::from_millis(100)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
    }
}
impl Drop for HttpServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.worker.take().unwrap().join().unwrap();
    }
}
pub fn answer() -> Value {
    json!({"choices":[{"message":{"content":"{\"labels\":[\"scope\"]}"},"finish_reason":"stop"}],"usage":{"prompt_tokens":12,"completion_tokens":7}})
}
