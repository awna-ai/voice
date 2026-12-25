#![cfg(target_os = "macos")]

use std::{
    cell::RefCell,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    process::{Command, Stdio},
    rc::Rc,
    thread,
    time::Duration,
};
use voice_agent::self_hosted::{SelfHosted, Server};

type Hook = Box<dyn FnOnce()>;

thread_local! {
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

// The statically linked standard library resolves this symbol before libc's socket.
#[unsafe(no_mangle)]
extern "C" fn socket(domain: libc::c_int, kind: libc::c_int, protocol: libc::c_int) -> libc::c_int {
    // SAFETY: RTLD_NEXT finds the next definition of the NUL-terminated symbol.
    let symbol = unsafe { libc::dlsym(libc::RTLD_NEXT, c"socket".as_ptr()) };
    if symbol.is_null() {
        std::process::abort();
    }
    // SAFETY: The real socket has this C ABI and signature.
    let real_socket = unsafe {
        std::mem::transmute::<
            *mut libc::c_void,
            unsafe extern "C" fn(libc::c_int, libc::c_int, libc::c_int) -> libc::c_int,
        >(symbol)
    };
    // SAFETY: All three integer arguments are passed unchanged to the real socket.
    let descriptor = unsafe { real_socket(domain, kind, protocol) };
    if descriptor >= 0
        && let Some(hook) = HOOK.with(|cell| cell.borrow_mut().take())
    {
        hook();
    }
    descriptor
}

#[test]
fn a_model_server_answers_the_next_question_while_a_child_started_beside_the_first_still_runs() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        'connections: for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream);
            loop {
                let mut line = String::new();
                loop {
                    line.clear();
                    match reader.read_line(&mut line) {
                        Ok(0) | Err(_) => continue 'connections,
                        Ok(_) if line == "\r\n" => break,
                        Ok(_) => {}
                    }
                }
                let body = r#"{"data":[{"id":"m"}]}"#;
                if write!(
                    reader.get_mut(),
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )
                .is_err()
                {
                    break;
                }
            }
        }
    });

    let child = Rc::new(RefCell::new(None));
    let started = child.clone();
    HOOK.with(|cell| {
        *cell.borrow_mut() = Some(Box::new(move || {
            *started.borrow_mut() = Some(awna_run::spawn(
                Command::new("/bin/sleep")
                    .arg("60")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null()),
            ));
        }));
    });
    let first = SelfHosted::new(Server::new(&url, "m", false).unwrap())
        .with_timeout(Duration::from_secs(15))
        .check();
    HOOK.with(|cell| *cell.borrow_mut() = None);
    let second = SelfHosted::new(Server::new(&url, "m", false).unwrap())
        .with_timeout(Duration::from_secs(15))
        .check();

    let mut child = child.borrow_mut().take();
    let mut still_running = false;
    if let Some(Ok(child)) = child.as_mut() {
        still_running = matches!(child.try_wait(), Ok(None));
        let _ = child.kill();
        let _ = child.wait();
    }
    assert!(
        matches!(child, Some(Ok(_))),
        "no child was started beside the first question"
    );
    assert!(
        first.is_ok(),
        "the first question must be answered: {first:?}"
    );
    assert!(
        still_running,
        "the child must still run after the second question"
    );
    assert!(
        second.is_ok(),
        "the next question must not wait for a child started beside the first"
    );
}
