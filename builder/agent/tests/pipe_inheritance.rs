#![cfg(target_os = "macos")]

mod common;
#[path = "../../test-support/pipe_window.rs"]
mod pipe_window;

use awna_run::{Kill, Launch, Ran, Stderr, Stdin, Stdout};
use common::{Scratch, Stub};
use std::{
    cell::RefCell,
    fs,
    io::{Read, Write},
    os::unix::fs::PermissionsExt,
    path::Path,
    rc::Rc,
    thread,
    time::{Duration, Instant},
};

#[test]
fn a_run_keeps_its_answer_when_a_new_profile_is_left_out_of_backups_beside_it() {
    let home = Scratch::new("pipe-backup");
    let stub = Stub::new("exit 0");
    let tmutil = home.0.join("tmutil");
    let started = home.0.join("started");
    fs::write(
        &tmutil,
        "#!/bin/sh\n: > \"${0%/*}/started\"\nexec /bin/sleep 20\n",
    )
    .unwrap();
    fs::set_permissions(&tmutil, fs::Permissions::from_mode(0o755)).unwrap();
    let finder = Rc::new(RefCell::new(None));
    let finding = finder.clone();
    let home_path = home.0.clone();
    let program = stub.program();
    let witness = started.clone();
    let tmutil_for_hook = tmutil.clone();
    let mut once = false;
    let ran = pipe_window::on_each_pipe(
        move || {
            if once {
                return;
            }
            once = true;
            let home = home_path.clone();
            let program = program.clone();
            let tmutil = tmutil_for_hook.clone();
            *finding.borrow_mut() = Some(thread::spawn(move || {
                voice_agent::claude::find_in_with_tmutil(&home, None, &[program], &tmutil)
            }));
            let waiting = Instant::now();
            while !witness.exists() && waiting.elapsed() < Duration::from_secs(2) {
                thread::sleep(Duration::from_millis(10));
            }
        },
        || {
            awna_run::run(
                &Launch::new("/bin/echo").arg("hi"),
                Stdin::Null,
                Stdout::Capture { cap: 1024 },
                Stderr::Null,
                Kill::after(Duration::from_secs(30)),
                None,
                None,
            )
        },
    );
    finder
        .borrow_mut()
        .take()
        .expect("the pipe hook must start the find thread")
        .join()
        .unwrap()
        .unwrap();
    // A busy Mac can reach the stub's first line after tmutil's two-second deadline.
    // This only proves the stub is what Voice starts; the run's answer is never tried twice.
    for _ in 0..5 {
        if started.exists() {
            break;
        }
        voice_agent::claude::find_in_with_tmutil(&home.0, None, &[stub.program()], &tmutil)
            .unwrap();
    }
    assert!(
        started.exists(),
        "tmutil never started; the test proved nothing"
    );
    match ran {
        Ran::Finished { status, stdout, .. } => {
            assert!(status.success());
            assert_eq!(stdout, b"hi\n");
        }
        other => panic!("expected Ran::Finished with hi\\n, got {other:?}"),
    }
}

#[test]
fn the_history_reader_answers_while_a_child_started_beside_it_still_runs() {
    let dir = Scratch::new("reader-pipe");
    let (output, code) = pipe_window::beside_a_long_child(|| {
        let mut child = voice_agent::spawn::spawn(Path::new("/bin/cat"), &[], &[], &dir.0).unwrap();
        child.stdin.take().unwrap().write_all(b"a line\n").unwrap();
        let mut output = String::new();
        child
            .stdout
            .take()
            .unwrap()
            .read_to_string(&mut output)
            .unwrap();
        let code = child.wait().unwrap().code();
        (output, code)
    });
    assert_eq!(output, "a line\n");
    assert_eq!(code, Some(0));
}
