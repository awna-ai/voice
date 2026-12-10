//! A loopback model server for invented provider-choice fixtures.
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

pub fn set_provider(member: &Path, provider: Option<&str>) {
    let file = member.join("member.json");
    let mut value: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    match provider {
        Some(provider) => {
            value["provider"] = json!(provider);
        }
        None => {
            value.as_object_mut().unwrap().remove("provider");
        }
    }
    std::fs::write(file, serde_json::to_vec(&value).unwrap()).unwrap();
}

pub struct FakeServer {
    stop: Arc<AtomicBool>,
    calls: Arc<AtomicUsize>,
    worker: Option<JoinHandle<()>>,
}
impl FakeServer {
    pub fn new(home: &Path, slug: &str, answer: impl Fn(Value) -> Value + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        voice_agent::self_hosted::Server::new(
            &format!("http://{}", listener.local_addr().unwrap()),
            "qwen3:8b",
            false,
        )
        .unwrap()
        .save(home, slug)
        .unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let calls = Arc::new(AtomicUsize::new(0));
        let counting = Arc::clone(&calls);
        let worker = thread::spawn(move || {
            while !stopping.load(Ordering::Relaxed) {
                let mut socket = match listener.accept() {
                    Ok((socket, _)) => socket,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    Err(e) => panic!("{e}"),
                };
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut bytes = vec![];
                loop {
                    let mut b = [0];
                    socket.read_exact(&mut b).unwrap();
                    bytes.push(b[0]);
                    if bytes.ends_with(b"\r\n\r\n") {
                        break;
                    }
                }
                let headers = String::from_utf8(bytes).unwrap().to_ascii_lowercase();
                assert!(headers.starts_with("post /v1/chat/completions "));
                let length: usize = headers
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length:"))
                    .unwrap()
                    .trim()
                    .parse()
                    .unwrap();
                let mut body = vec![0; length];
                socket.read_exact(&mut body).unwrap();
                counting.fetch_add(1, Ordering::Relaxed);
                let output = answer(serde_json::from_slice(&body).unwrap());
                let body = json!({"choices":[{"message":{"content":output.to_string()},"finish_reason":"stop"}]}).to_string();
                write!(
                    socket,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        Self {
            stop,
            calls,
            worker: Some(worker),
        }
    }
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::Relaxed)
    }
}
impl Drop for FakeServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let result = self.worker.take().unwrap().join();
        if !thread::panicking() {
            result.unwrap();
        }
    }
}
