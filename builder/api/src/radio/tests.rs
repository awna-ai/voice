use super::test_support::{FakeRadio, Scratch, link_hello};
use super::*;
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::Duration,
};

fn one(answer: Value) -> FakeRadio {
    FakeRadio::answering(&[answer])
}

/// Every request line the fake kept, each for an op `hello` asks Radio for.
fn used(fake: FakeRadio) -> Vec<Value> {
    let requests = fake.requests();
    for request in &requests {
        let op = request["op"].as_str().unwrap();
        assert!(USED_OPS.contains(&op), "hello doesn't ask for {op}");
    }
    requests
}

fn message(error: Error) -> String {
    match error {
        Error::Invalid(message) => message,
        other => panic!("expected a sentence, got {other}"),
    }
}

#[test]
fn hello_names_the_version_and_protocol() {
    let fake = one(link_hello());
    let hello = fake.radio().hello().unwrap();
    assert_eq!(hello.radio, "0.4.0");
    assert_eq!((hello.major, hello.minor), (1, 45));
    assert_eq!(fake.requests(), vec![json!({"op": "hello", "v": 1})]);
}

#[test]
fn hello_refuses_a_radio_that_cannot_link() {
    let mut old = link_hello();
    old["protocol"]["minor"] = 44.into();
    let mut missing_op = link_hello();
    missing_op["ops"] = json!(
        radio_client::OPS
            .iter()
            .filter(|have| **have != USED_OPS[0])
            .collect::<Vec<_>>()
    );
    for answer in [old, missing_op] {
        let fake = one(answer);
        assert_eq!(
            message(fake.radio().hello().unwrap_err()),
            text::TOO_OLD,
            "{:?}",
            fake.requests()
        );
    }
}

#[test]
fn hello_refuses_another_major_with_its_own_sentence() {
    let mut other_major = link_hello();
    other_major["protocol"]["major"] = 2.into();
    let fake = one(other_major);
    assert_eq!(
        message(fake.radio().hello().unwrap_err()),
        text::OTHER_MAJOR
    );
    assert_eq!(fake.requests(), vec![json!({"op": "hello", "v": 1})]);
}

#[test]
fn each_link_op_sends_only_its_own_fields() {
    let fake = FakeRadio::answering(&[
        json!({"ok": true}),
        json!({"ok": true, "fleet": {"id": "f1", "name": "moss", "version": 1, "founder": "k1"},
            "recovery_file": "/tmp/recovery"}),
        json!({"ok": true, "code": "rj1.secret", "code_id": "c1", "expires_at": 1800.0}),
        json!({"ok": true, "fleet": {"id": "f1", "name": "moss", "version": 2, "founder": "k1"}}),
        json!({"ok": true, "port": 7341, "addresses": ["10.0.0.2"]}),
        json!({"ok": true, "port": 7341, "addresses": ["10.0.0.2"]}),
        json!({"ok": true, "removed": true, "port": 7341, "addresses": []}),
        json!({"ok": true, "computers": [{"id": "k2", "name": "pebble", "state": "accepted",
            "trusted": false}]}),
        json!({"ok": true, "size": 12}),
        json!({"ok": true}),
        json!({"ok": true, "deliveries": [{"id": 3, "computer": "pebble", "key": "k2",
            "name": "h.jsonl", "size": 12, "at": 5.0}]}),
    ]);
    let radio = fake.radio();
    radio
        .register(vec![Member {
            kind: "assistant".into(),
            name: "quill".into(),
        }])
        .unwrap();
    let (fleet, recovery) = radio.fleet_init("moss").unwrap();
    assert_eq!(
        (fleet.name.as_str(), recovery.as_str()),
        ("moss", "/tmp/recovery")
    );
    let code = radio.code_create(Some("pebble"), Some(600)).unwrap();
    assert_eq!((code.code(), code.id.as_str()), ("rj1.secret", "c1"));
    assert_eq!(radio.join("rj1.secret").unwrap().version, 2);
    let added = radio.link_address_add("10.0.0.2").unwrap();
    assert_eq!(
        (added.port, added.addresses.clone()),
        (7341, vec!["10.0.0.2".to_owned()])
    );
    assert_eq!(radio.link_address_list().unwrap(), added);
    assert!(
        radio
            .link_address_remove("10.0.0.2")
            .unwrap()
            .addresses
            .is_empty()
    );
    assert_eq!(
        radio.computer_list().unwrap()[0].name.as_deref(),
        Some("pebble")
    );
    assert_eq!(
        radio
            .send("pebble", "h.jsonl", Path::new("/tmp/h.jsonl"))
            .unwrap(),
        12
    );
    radio
        .delivery_folder_set(Path::new("/tmp/deliveries"))
        .unwrap();
    assert_eq!(radio.deliveries(Some(2), Some(10)).unwrap()[0].id, 3);
    assert_eq!(
        used(fake),
        vec![
            json!({"op": "register", "app": "voice", "app_version": env!("CARGO_PKG_VERSION"),
                "members": [{"kind": "assistant", "name": "quill"}], "v": 1}),
            json!({"op": "fleet_init", "name": "moss", "v": 1}),
            json!({"op": "code_create", "name": "pebble", "ttl": 600, "v": 1}),
            json!({"op": "join", "code": "rj1.secret", "v": 1}),
            json!({"op": "link_address_add", "address": "10.0.0.2", "v": 1}),
            json!({"op": "link_address_list", "v": 1}),
            json!({"op": "link_address_remove", "address": "10.0.0.2", "v": 1}),
            json!({"op": "computer_list", "v": 1}),
            json!({"op": "send", "app": "voice", "computer": "pebble", "name": "h.jsonl",
                "file": "/tmp/h.jsonl", "v": 1}),
            json!({"op": "delivery_folder_set", "app": "voice", "folder": "/tmp/deliveries",
                "v": 1}),
            json!({"op": "deliveries", "app": "voice", "after": 2, "limit": 10, "v": 1}),
        ]
    );
}

#[test]
fn optional_fields_are_left_out() {
    let fake = FakeRadio::answering(&[
        json!({"ok": true, "code": "rj1.secret", "code_id": "c1", "expires_at": 1800.0}),
        json!({"ok": true, "deliveries": []}),
    ]);
    let radio = fake.radio();
    radio.code_create(None, None).unwrap();
    assert!(radio.deliveries(None, None).unwrap().is_empty());
    assert_eq!(
        fake.requests(),
        vec![
            json!({"op": "code_create", "v": 1}),
            json!({"op": "deliveries", "app": "voice", "v": 1}),
        ]
    );
}

#[test]
fn a_refusal_shows_radios_phrase() {
    let fake = one(json!({"ok": false, "error": "the folder already exists; name a new one"}));
    assert_eq!(
        message(
            fake.radio()
                .delivery_folder_set(Path::new("/tmp/d"))
                .unwrap_err()
        ),
        "Radio said: the folder already exists; name a new one."
    );
}

#[test]
fn an_unsafe_phrase_is_replaced() {
    for phrase in [
        json!("two\nlines"),
        json!("x".repeat(201)),
        json!(""),
        json!("bad\u{202E}gnin"),
        json!("line\u{2028}break"),
        json!("caf\u{e9}"),
        Value::Null,
    ] {
        let fake = one(json!({"ok": false, "error": phrase}));
        assert_eq!(
            message(fake.radio().computer_list().unwrap_err()),
            text::REFUSED
        );
    }
}

#[test]
fn an_error_that_is_not_text_is_no_answer() {
    let fake = one(json!({"ok": false, "error": 7}));
    assert_eq!(
        message(fake.radio().computer_list().unwrap_err()),
        text::NO_ANSWER
    );
}

#[test]
fn a_missing_field_is_no_answer() {
    let fake = FakeRadio::answering(&[
        json!({"ok": true}),
        json!({"ok": true, "code_id": "c1", "expires_at": 1.0}),
        json!({"ok": true, "port": 7341}),
        json!({"ok": true}),
    ]);
    let radio = fake.radio();
    assert_eq!(
        message(radio.send("p", "h", Path::new("/tmp/h")).unwrap_err()),
        text::NO_ANSWER
    );
    assert_eq!(
        message(radio.code_create(None, None).unwrap_err()),
        text::NO_ANSWER
    );
    assert_eq!(
        message(radio.link_address_list().unwrap_err()),
        text::NO_ANSWER
    );
    assert_eq!(message(radio.join("rj1.x").unwrap_err()), text::NO_ANSWER);
}

#[test]
fn no_radio_is_not_running() {
    let scratch = Scratch::new();
    let radio = Radio::at(scratch.0.join("none.sock"));
    assert_eq!(message(radio.hello().unwrap_err()), text::NOT_RUNNING);
}

#[test]
fn a_join_code_never_shows_in_debug() {
    let fake = one(json!({"ok": true, "code": "rj1.secret", "code_id": "c1", "expires_at": 1.0}));
    let code = fake.radio().code_create(None, None).unwrap();
    let shown = format!("{code:?}");
    assert!(!shown.contains("secret"), "{shown}");
    assert!(shown.contains("c1"), "{shown}");
}

#[test]
fn for_home_uses_radios_own_socket() {
    assert_eq!(
        Radio::for_home(Path::new("/h")).socket,
        PathBuf::from("/h/.local/state/radio/radio.sock")
    );
}

fn fake_copy(scratch: &Scratch, exit: &str) -> (PathBuf, PathBuf) {
    let radio = scratch.0.join("radio");
    let args = scratch.0.join("args");
    fs::write(
        &radio,
        format!(
            "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{}'\n{exit}\n",
            args.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&radio, fs::Permissions::from_mode(0o755)).unwrap();
    (radio, args)
}

#[test]
fn install_says_each_exit_code_plainly() {
    for (exit, expected) in [
        ("exit 0", Ok(text::INSTALLED)),
        ("exit 4", Ok(text::INSTALLED)),
        ("exit 1", Err(text::INSTALL_FAILED)),
        ("exit 2", Err(text::INSTALL_REFUSED)),
        ("exit 3", Err(text::NO_SCREEN)),
        ("exit 9", Err(text::INSTALL_STOPPED)),
        ("kill -9 $$", Err(text::INSTALL_STOPPED)),
    ] {
        let scratch = Scratch::new();
        let (radio, args) = fake_copy(&scratch, exit);
        let handler = scratch.0.join("voice");
        let got = install_within(&radio, &handler, Duration::from_secs(60)).map_err(message);
        assert_eq!(got, expected.map_err(str::to_owned), "{exit}");
        assert_eq!(
            fs::read_to_string(args).unwrap(),
            format!(
                "install\n--app\nvoice\n--app-version\n{}\n--handler\n{}\n",
                env!("CARGO_PKG_VERSION"),
                handler.display()
            )
        );
    }
}

#[test]
fn restart_runs_the_checked_copy_and_says_how_it_went() {
    for (exit, expected) in [
        ("exit 0", Ok(text::RESTARTED)),
        ("exit 1", Err(text::RESTART_FAILED)),
        ("exit 3", Err(text::RESTART_FAILED)),
        ("exit 4", Err(text::RESTART_FAILED)),
        ("kill -9 $$", Err(text::RESTART_FAILED)),
    ] {
        let scratch = Scratch::new();
        let (radio, args) = fake_copy(&scratch, exit);
        let got = restart_within(&radio, Duration::from_secs(60)).map_err(message);
        assert_eq!(got, expected.map_err(str::to_owned), "{exit}");
        assert_eq!(fs::read_to_string(args).unwrap(), "restart\n");
    }
    let scratch = Scratch::new();
    let (radio, args) = fake_copy(&scratch, "exit 0");
    fs::set_permissions(&radio, fs::Permissions::from_mode(0o775)).unwrap();
    let got = restart_within(&radio, Duration::from_secs(60));
    assert_eq!(message(got.unwrap_err()), text::COPY_UNSAFE);
    assert!(!args.exists());
    let (slow, _) = fake_copy(&scratch, "sleep 30");
    let got = restart_within(&slow, Duration::from_millis(500));
    assert_eq!(message(got.unwrap_err()), text::RESTART_FAILED);
}

#[test]
fn install_refuses_a_missing_linked_or_odd_copy_before_running() {
    let scratch = Scratch::new();
    let (real, args) = fake_copy(&scratch, "exit 0");
    let link = scratch.0.join("linked");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let folder = scratch.0.join("folder");
    fs::create_dir(&folder).unwrap();
    for copy in [scratch.0.join("missing"), link, folder] {
        assert_eq!(
            message(
                install_within(&copy, Path::new("/tmp/voice"), Duration::from_secs(60))
                    .unwrap_err()
            ),
            text::NO_COPY
        );
    }
    assert!(!args.exists());
}

#[test]
fn install_gives_up_after_its_deadline() {
    let scratch = Scratch::new();
    // The fake starts a child of its own and waits on it: once Voice gives up, both must be gone.
    let pids = scratch.0.join("pids");
    let (radio, _) = fake_copy(
        &scratch,
        &format!("sleep 30 & echo \"$$ $!\" > '{}'; wait", pids.display()),
    );
    let started = std::time::Instant::now();
    // Long enough for a loaded machine's shell to write its pids before Voice gives up.
    let got = install_within(&radio, Path::new("/tmp/voice"), Duration::from_secs(2));
    assert_eq!(message(got.unwrap_err()), text::INSTALL_TOO_LONG);
    let pids = fs::read_to_string(&pids).expect("the fake wrote its pids before the deadline");
    for pid in pids.split_whitespace() {
        let pid: i32 = pid.parse().unwrap();
        // An orphan killed with its group is reaped by launchd a moment later, and until then
        // kill(pid, 0) still finds it: give that a second, far short of the fake's 30 s sleep.
        let gone = Instant::now() + Duration::from_secs(1);
        // SAFETY: kill with signal 0 only checks whether the process exists.
        while unsafe { libc::kill(pid, 0) } == 0 && Instant::now() < gone {
            std::thread::sleep(Duration::from_millis(20));
        }
        // SAFETY: as above.
        assert_ne!(unsafe { libc::kill(pid, 0) }, 0, "{pid} is still running");
    }
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn install_refuses_a_copy_others_can_change_before_running() {
    for mode in [0o775, 0o757] {
        let scratch = Scratch::new();
        let (radio, args) = fake_copy(&scratch, "exit 0");
        fs::set_permissions(&radio, fs::Permissions::from_mode(mode)).unwrap();
        let got = install_within(&radio, Path::new("/tmp/voice"), Duration::from_secs(60));
        assert_eq!(message(got.unwrap_err()), text::COPY_UNSAFE, "{mode:o}");
        assert_eq!(
            message(radio_beside(&scratch.0.join("voice")).unwrap_err()),
            text::COPY_UNSAFE,
            "{mode:o}"
        );
        assert!(!args.exists(), "{mode:o}");
    }
}

#[test]
fn status_with_radio_names_its_version_and_computers() {
    let fake = FakeRadio::answering(&[
        link_hello(),
        json!({"ok": true, "computers": [
            {"id": "k2", "name": "pebble", "state": "accepted", "trusted": false},
            {"id": "k3", "state": "pending", "trusted": false}]}),
    ]);
    let (lines, answers) = status_lines(Ok(PathBuf::from("/A/Voice.app/radio")), &fake.radio());
    assert!(answers);
    assert_eq!(
        lines,
        vec![
            "Voice's copy of Radio: /A/Voice.app/radio".to_owned(),
            "Radio is running: version 0.4.0, protocol 1.45.".to_owned(),
            "Linked computers: pebble (accepted), k3 (pending).".to_owned(),
        ]
    );
    fake.requests();
}

#[test]
fn status_without_radio_says_so() {
    let scratch = Scratch::new();
    let radio = Radio::at(scratch.0.join("none.sock"));
    let (lines, answers) = status_lines(Err(Error::Invalid(text::NO_COPY.into())), &radio);
    assert!(!answers);
    assert_eq!(
        lines,
        vec![
            format!("Voice's copy of Radio: {}", text::NO_COPY),
            text::NOT_RUNNING.to_owned(),
        ]
    );
}

#[test]
fn status_without_radio_still_shows_no_hidden_character() {
    let scratch = Scratch::new();
    let radio = Radio::at(scratch.0.join("none.sock"));
    let (lines, answers) = status_lines(Ok(PathBuf::from("/A/Vo\u{1b}ice.app/radio")), &radio);
    assert!(!answers);
    assert_eq!(
        lines,
        vec![
            "Voice's copy of Radio: /A/Vo?ice.app/radio".to_owned(),
            text::NOT_RUNNING.to_owned(),
        ]
    );
}

#[test]
fn status_never_prints_a_hidden_character() {
    let mut hello = link_hello();
    hello["radio"] = json!("0.4.0\u{1b}[2J");
    let fake = FakeRadio::answering(&[
        hello,
        json!({"ok": true, "computers": [
            {"id": "k\u{1b}2", "state": "accepted\u{7}", "trusted": false},
            {"id": "k3", "name": "peb\u{202E}ble", "state": "pending", "trusted": false}]}),
    ]);
    let (lines, _) = status_lines(Ok(PathBuf::from("/r")), &fake.radio());
    assert_eq!(
        lines[1],
        "Radio is running: version 0.4.0?[2J, protocol 1.45."
    );
    assert_eq!(
        lines[2],
        "Linked computers: k?2 (accepted?), peb?ble (pending)."
    );
    fake.requests();
}

#[test]
fn hello_refuses_a_radio_missing_any_op_voice_uses() {
    for op in USED_OPS {
        let mut answer = link_hello();
        answer["ops"] = json!(
            radio_client::OPS
                .iter()
                .filter(|have| *have != op)
                .collect::<Vec<_>>()
        );
        let fake = one(answer);
        assert_eq!(
            message(fake.radio().hello().unwrap_err()),
            text::TOO_OLD,
            "{op}"
        );
        fake.requests();
    }
}

#[test]
fn another_major_is_named_as_such() {
    let fake = one(json!({"ok": false, "error": "unsupported_version", "supported": [2]}));
    assert_eq!(
        message(fake.radio().hello().unwrap_err()),
        text::OTHER_MAJOR
    );
}

#[test]
fn install_runs_only_an_absolute_copy() {
    let scratch = Scratch::new();
    let (radio, args) = fake_copy(&scratch, "exit 0");
    // A relative path to a real copy: enough `..` to reach `/` from any working folder.
    let relative = PathBuf::from("../".repeat(64)).join(radio.strip_prefix("/").unwrap());
    assert!(relative.is_file());
    let got = install_within(&relative, Path::new("/tmp/voice"), Duration::from_secs(5));
    assert_eq!(message(got.unwrap_err()), text::NO_COPY);
    assert!(!args.exists());
}

#[test]
fn a_path_that_is_not_text_is_refused_before_sending() {
    use std::os::unix::ffi::OsStrExt;
    let scratch = Scratch::new();
    let radio = Radio::at(scratch.0.join("none.sock"));
    let odd = Path::new(std::ffi::OsStr::from_bytes(b"/tmp/\xff"));
    assert_eq!(
        message(radio.send("p", "h", odd).unwrap_err()),
        text::NOT_TEXT
    );
    assert_eq!(
        message(radio.delivery_folder_set(odd).unwrap_err()),
        text::NOT_TEXT
    );
}

#[test]
fn status_with_no_computers_says_none_yet() {
    let fake = FakeRadio::answering(&[link_hello(), json!({"ok": true, "computers": []})]);
    let (lines, _) = status_lines(Ok(PathBuf::from("/r")), &fake.radio());
    assert_eq!(lines[2], text::NO_COMPUTERS);
    fake.requests();
}

#[test]
fn install_on_start_never_waits_and_runs_once() {
    let scratch = Scratch::new();
    let (radio, args) = fake_copy(&scratch, "sleep 2; exit 0");
    // Appending, so a second run would show.
    fs::write(
        &radio,
        fs::read_to_string(&radio)
            .unwrap()
            .replace("done > '", "done >> '"),
    )
    .unwrap();
    let handler = scratch.0.join("voice");
    let started = Instant::now();
    let kept = handler.clone();
    let install = in_background(move || install_within(&radio, &kept, Duration::from_secs(60)));
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "the start waited on Radio"
    );
    assert_eq!(
        install.join().unwrap().map_err(message),
        Ok(text::INSTALLED)
    );
    assert_eq!(
        fs::read_to_string(args).unwrap(),
        format!(
            "install\n--app\nvoice\n--app-version\n{}\n--handler\n{}\n",
            env!("CARGO_PKG_VERSION"),
            handler.display()
        )
    );
}

#[test]
fn install_hands_radio_only_home_and_a_fixed_path() {
    let scratch = Scratch::new();
    let seen = scratch.0.join("env");
    let (radio, _) = fake_copy(&scratch, &format!("/usr/bin/env > '{}'", seen.display()));
    install_within(&radio, Path::new("/tmp/voice"), Duration::from_secs(60)).unwrap();
    let seen = fs::read_to_string(seen).unwrap();
    let names: Vec<&str> = seen
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, _)| name)
        .collect();
    assert!(
        seen.lines()
            .any(|line| line == "PATH=/usr/bin:/bin:/usr/sbin:/sbin"),
        "{seen}"
    );
    // The shell adds its own few; nothing else of Voice's environment, a RADIO_ setting least of all.
    for name in names {
        assert!(
            ["HOME", "PATH", "PWD", "OLDPWD", "SHLVL", "_"].contains(&name),
            "{name} reached Radio"
        );
    }
    assert!(
        std::env::var_os("CARGO_MANIFEST_DIR").is_some(),
        "the test runs with Cargo's environment"
    );
}

fn deliberation() -> Value {
    json!({"kind": "text", "seats": [{"kind": "assistant", "name": "quill"},
        {"kind": "assistant", "name": "moss"}], "round": 1,
        "posted": [{"kind": "assistant", "name": "quill"}], "outcome": "open",
        "turns": [{"round": 1, "seqs": [1, 2]}, {"round": 2, "seqs": [3]}]})
}

fn person() -> Member {
    Member {
        kind: "human".into(),
        name: "Robin".into(),
    }
}

#[test]
fn each_deliberation_op_sends_only_its_own_fields() {
    let view = json!({"ok": true, "deliberation": deliberation()});
    let fake = FakeRadio::answering(&[
        json!({"ok": true}),
        json!({"ok": true}),
        json!({"ok": true, "seq": 3, "deliberation": deliberation()}),
        view.clone(),
        view.clone(),
        view,
        json!({"ok": true, "markdown": "# Result", "result": {"label": "Proposal", "outcome": "agreed",
            "kind": "text", "answer": "Ship it.",
            "groups": [{"members": ["quill", "moss"], "weight": 1.0, "answer": "Ship it."}],
            "dissent": [], "trajectory": {"D": [0.5, 0.0], "rounds": 2}}}),
    ]);
    let radio = fake.radio();
    let seats = vec![seat("quill"), seat("moss")];
    radio
        .deliberation_convene(Convening {
            room: "panel-1",
            title: "Which?",
            author: person(),
            kind: "list",
            n: Some(3),
            seats: seats.clone(),
            time_box: Some("15m"),
        })
        .unwrap();
    radio
        .deliberation_convene(Convening {
            room: "panel-2",
            title: "Which?",
            author: person(),
            kind: "text",
            n: None,
            seats,
            time_box: None,
        })
        .unwrap();
    let turned = radio
        .deliberation_turn("panel-2", &seat("quill"), "a post")
        .unwrap();
    assert_eq!((turned.round, turned.outcome.as_str()), (1, "open"));
    assert_eq!(turned.posted, vec![seat("quill")]);
    assert_eq!(turned.turns[1].seqs, vec![3]);
    assert_eq!(
        radio.deliberation_step("panel-2", &seat("quill")).unwrap(),
        turned
    );
    assert_eq!(
        radio
            .deliberation_time_box("panel-2", &person(), "1h")
            .unwrap(),
        turned
    );
    assert_eq!(radio.deliberation_state("panel-2").unwrap(), turned);
    let (result, markdown) = radio.deliberation_result("panel-2").unwrap();
    assert_eq!(
        (result.outcome.as_str(), markdown.as_str()),
        ("agreed", "# Result")
    );
    assert_eq!(result.trajectory.d, vec![0.5, 0.0]);
    let robin = json!({"kind": "human", "name": "Robin"});
    let quill = json!({"kind": "assistant", "name": "quill"});
    let moss = json!({"kind": "assistant", "name": "moss"});
    assert_eq!(
        used(fake),
        vec![
            json!({"op": "deliberation_convene", "room": "panel-1", "title": "Which?", "author": robin,
                "kind": "list", "n": 3, "seats": [quill, moss], "time_box": "15m", "v": 1}),
            json!({"op": "deliberation_convene", "room": "panel-2", "title": "Which?", "author": robin,
                "kind": "text", "seats": [quill, moss], "v": 1}),
            json!({"op": "deliberation_turn", "room": "panel-2", "author": quill, "body": "a post",
                "v": 1}),
            json!({"op": "deliberation_step", "room": "panel-2", "author": quill, "v": 1}),
            json!({"op": "deliberation_time_box", "room": "panel-2", "author": robin,
                "time_box": "1h", "v": 1}),
            json!({"op": "deliberation_state", "room": "panel-2", "v": 1}),
            json!({"op": "deliberation_result", "room": "panel-2", "v": 1}),
        ]
    );
}

#[test]
fn a_deliberation_refusal_keeps_radios_phrase_apart_from_a_failure() {
    let fake = one(json!({"ok": false, "error": "the deliberation is closed", "refused": true}));
    match fake
        .radio()
        .deliberation_turn("panel-1", &seat("quill"), "a post")
    {
        Err(AskError::Refused(phrase)) => assert_eq!(phrase, "the deliberation is closed"),
        other => panic!("expected Radio's phrase, got {other:?}"),
    }
    fake.requests();
    let scratch = Scratch::new();
    match Radio::at(scratch.0.join("nobody.sock")).deliberation_state("panel-1") {
        Err(AskError::Other(error)) => assert_eq!(message(error), text::NOT_RUNNING),
        other => panic!("expected a sentence, got {other:?}"),
    }
    let bare = FakeRadio::answering(&vec![json!({"ok": true}); 2]);
    for error in [
        bare.radio().deliberation_state("panel-1").unwrap_err(),
        bare.radio().deliberation_result("panel-1").unwrap_err(),
    ] {
        assert_eq!(message(error.sentence()), text::NO_ANSWER);
    }
    bare.requests();
}

fn room_message(seq: u64) -> Value {
    json!({"seq": seq, "kind": "post", "author_host": "studio",
        "author": {"kind": "assistant", "name": "quill"}, "body": format!("post {seq}"), "sent_at": 5.0})
}

#[test]
fn a_rooms_messages_are_read_page_by_page_to_the_end() {
    let fake = FakeRadio::answering(&[
        json!({"ok": true, "messages": [room_message(1), room_message(2)]}),
        json!({"ok": true, "messages": [room_message(5)]}),
        json!({"ok": true, "messages": []}),
    ]);
    let read = fake.radio().room_messages("panel-1").unwrap();
    assert_eq!(
        read.iter().map(|m| m.seq).collect::<Vec<_>>(),
        vec![1, 2, 5]
    );
    assert_eq!(read[2].body, "post 5");
    assert_eq!(
        used(fake),
        vec![
            json!({"op": "read", "room": "panel-1", "since": 0, "v": 1}),
            json!({"op": "read", "room": "panel-1", "since": 2, "v": 1}),
            json!({"op": "read", "room": "panel-1", "since": 5, "v": 1}),
        ]
    );
}

#[test]
fn a_room_past_the_limit_is_not_read_to_the_end() {
    let page = |from: u64, count: u64| {
        json!({"ok": true,
        "messages": (from..from + count).map(room_message).collect::<Vec<_>>()})
    };
    let limit = ROOM_MESSAGES_MAX as u64;
    let full = FakeRadio::answering(&[page(1, limit), json!({"ok": true, "messages": []})]);
    let read = full.radio().room_messages("panel-1").unwrap();
    assert_eq!(read.len(), ROOM_MESSAGES_MAX);
    full.requests();
    let over = FakeRadio::answering(&[page(1, limit), page(limit + 1, 1)]);
    let error = over.radio().room_messages("panel-1").unwrap_err();
    assert_eq!(message(error.sentence()), text::ROOM_TOO_LONG);
    assert_eq!(over.requests().len(), 2);
}

#[test]
fn a_page_that_does_not_move_on_ends_the_read() {
    // Two answers only: a third read would find nobody listening and say so instead.
    for second in [
        json!([room_message(2)]),
        json!([room_message(1), room_message(3)]),
        json!([room_message(4), room_message(3)]),
    ] {
        let fake = FakeRadio::answering(&[
            json!({"ok": true, "messages": [room_message(1), room_message(2)]}),
            json!({"ok": true, "messages": second}),
        ]);
        let error = fake.radio().room_messages("panel-1").unwrap_err();
        assert_eq!(message(error.sentence()), text::NO_ANSWER);
        assert_eq!(fake.requests().len(), 2);
    }
}

fn room(id: &str) -> Value {
    json!({"id": id, "home": "mill", "title": "A room", "created": 1.0, "last_seq": 0})
}

#[test]
fn rooms_reads_every_page_and_asks_for_no_networks_rooms() {
    let fake = FakeRadio::answering(&[
        json!({"ok": true, "rooms": [room("a"), room("b")]}),
        json!({"ok": true, "rooms": [room("d")]}),
        json!({"ok": true, "rooms": []}),
    ]);
    let rooms = fake.radio().rooms().unwrap();
    let ids: Vec<_> = rooms.iter().map(|room| room.id.as_str()).collect();
    assert_eq!(ids, ["a", "b", "d"]);
    assert_eq!(
        used(fake),
        vec![
            json!({"op": "list_rooms", "v": 1}),
            json!({"op": "list_rooms", "after": "b", "v": 1}),
            json!({"op": "list_rooms", "after": "d", "v": 1}),
        ]
    );
}

#[test]
fn a_page_of_rooms_that_does_not_move_on_ends_the_read() {
    for second in [
        json!([room("b")]),
        json!([room("a"), room("c")]),
        json!([room("d"), room("c")]),
    ] {
        let fake = FakeRadio::answering(&[
            json!({"ok": true, "rooms": [room("a"), room("b")]}),
            json!({"ok": true, "rooms": second}),
        ]);
        let error = fake.radio().rooms().unwrap_err();
        assert_eq!(message(error.sentence()), text::NO_ANSWER);
        assert_eq!(fake.requests().len(), 2);
    }
}
