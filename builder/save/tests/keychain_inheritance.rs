#![cfg(target_os = "macos")]

#[allow(dead_code)] // This test uses only the shared scratch folder.
mod common;
#[path = "../../test-support/pipe_window.rs"]
mod pipe_window;
#[path = "../../test-support/socket_window.rs"]
mod socket_window;

use common::Scratch;
use std::{
    cell::RefCell,
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    os::unix::fs::PermissionsExt,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    path::Path,
    rc::Rc,
    sync::{Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};
use voice_core::error::Result;
use voice_save::{
    git::Git,
    github::{Http, HttpRequest, Method, UreqHttp},
    keychain::{Keychain, TokenStore},
    secret::Secret,
};

// The neighbour passes on whatever it inherited, so it could take another test's open connection.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn keychain(scratch: &Scratch) -> Keychain {
    let program = scratch.0.join("security");
    fs::write(
        &program,
        r##"#!/bin/sh
: > "$HOME/started"
remaining=200
while [ -f "$HOME/hold" ] && [ "$remaining" -gt 0 ]; do
    /bin/sleep 0.1
    remaining=$((remaining - 1))
done
case "$1" in
    -i) /bin/cat > /dev/null ;;
    find-generic-password) printf 'invented-token\n' ;;
esac
"##,
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    Keychain::over(
        "voice.test",
        Box::new(awna_keystore::SecurityCli::with_program(
            program,
            Some(scratch.0.clone().into_os_string()),
        )),
    )
    .unwrap()
}

fn wait_for_started(folder: &Path, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while !folder.join("started").exists() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    folder.join("started").exists()
}

fn beside_forget<T>(
    scratch: &Scratch,
    store: Keychain,
    timeout: Duration,
    call: impl FnOnce(Box<dyn FnOnce()>) -> T,
) -> (T, Result<()>) {
    let neighbour = Rc::new(RefCell::new(None));
    let handle = neighbour.clone();
    let folder = scratch.0.clone();
    let answer = catch_unwind(AssertUnwindSafe(|| {
        call(Box::new(move || {
            *handle.borrow_mut() = Some(thread::spawn(move || store.forget()));
            wait_for_started(&folder, timeout);
        }))
    }));
    let started = wait_for_started(&scratch.0, Duration::from_secs(5));
    let handle = neighbour.borrow_mut().take();
    let still_running = handle.as_ref().is_some_and(|handle| !handle.is_finished());
    let removed = fs::remove_file(scratch.0.join("hold"));
    let forgotten = handle.map(|handle| handle.join());
    let answer = match answer {
        Ok(answer) => answer,
        Err(panic) => resume_unwind(panic),
    };
    removed.unwrap();
    assert!(started, "the keychain stand-in must have started");
    assert!(
        still_running,
        "the keychain stand-in must still run when the call has answered"
    );
    (answer, forgotten.unwrap().unwrap())
}

#[test]
fn a_saved_token_loads_while_a_child_started_beside_it_still_runs() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let scratch = Scratch::new("keychain-load-inheritance");
    let store = keychain(&scratch);
    let token = pipe_window::beside_a_long_child(|| store.load());
    assert_eq!(
        token.unwrap().unwrap().expose(),
        "invented-token",
        "the saved token must load"
    );
}

#[test]
fn a_token_saves_while_a_child_started_beside_it_still_runs() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let scratch = Scratch::new("keychain-save-inheritance");
    let store = keychain(&scratch);
    let saved =
        pipe_window::beside_a_long_child(|| store.save(&Secret::new("invented-token".into())));
    assert!(saved.is_ok(), "the token must save: {saved:?}");
}

#[test]
fn git_answers_while_the_keychain_program_started_beside_it_still_runs() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let scratch = Scratch::new("keychain-git-inheritance");
    let store = keychain(&scratch);
    let stub = scratch.0.join("git");
    fs::write(&stub, "#!/bin/sh\nprintf 'git version 2.50.0\\n'\n").unwrap();
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(scratch.0.join("hold"), "").unwrap();
    let (answer, forgotten) = beside_forget(&scratch, store, Duration::from_millis(500), |hook| {
        let mut hook = Some(hook);
        pipe_window::on_each_pipe(
            move || {
                if let Some(hook) = hook.take() {
                    hook();
                }
            },
            || Git::at(stub).check_version(),
        )
    });
    assert!(answer.is_ok(), "git must answer: {answer:?}");
    assert!(forgotten.is_ok(), "forget must succeed: {forgotten:?}");
}

#[test]
fn a_server_sees_voice_hang_up_while_the_keychain_program_started_beside_it_still_runs() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let scratch = Scratch::new("keychain-socket-inheritance");
    let store = keychain(&scratch);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    fs::write(scratch.0.join("hold"), "").unwrap();
    let server = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream);
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                break;
            }
        }
        reader
            .get_mut()
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
            .unwrap();
        reader
            .get_mut()
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        reader.read(&mut [0])
    });
    let ((response, hung_up), forgotten) =
        beside_forget(&scratch, store, Duration::from_secs(5), |hook| {
            let response = socket_window::on_first_socket(hook, || {
                let client = UreqHttp::default();
                let response = client.send(&HttpRequest {
                    method: Method::Get,
                    url,
                    headers: vec![],
                    form: vec![],
                    json: None,
                    bearer: None,
                });
                drop(client);
                response
            });
            (response, server.join())
        });
    let response = response.expect("Voice must receive the server's answer");
    assert_eq!(response.status, 200, "the server must answer OK");
    assert_eq!(response.body, b"ok", "the server must send its answer");
    let hung_up = hung_up.expect("the server thread must finish");
    assert!(
        matches!(hung_up, Ok(0)),
        "the server must see Voice hang up: {hung_up:?}"
    );
    assert!(forgotten.is_ok(), "forget must succeed: {forgotten:?}");
}
