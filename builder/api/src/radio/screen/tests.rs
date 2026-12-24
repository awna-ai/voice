use super::super::test_support::{FakeRadio, Scratch};
use super::*;
use std::{cell::Cell, fs};

const PERSON: &str = "Robin Vale";

fn request(op: &str, fields: Value) -> dto::RadioCallRequest {
    let Value::Object(request) = fields else {
        panic!("a request's fields are an object")
    };
    dto::RadioCallRequest {
        op: op.into(),
        request,
    }
}

fn call(radio: &Radio, request: dto::RadioCallRequest) -> Result<Value> {
    call_on(radio, || Ok(PERSON.into()), request)
}

/// Each op with every field the screen may send, as the screen fills them.
fn full_requests() -> Vec<(&'static str, Value)> {
    vec![
        ("about", json!({})),
        ("list_rooms", json!({"limit": 500, "after": "desk"})),
        ("read", json!({"room": "desk", "since": 3, "limit": 500})),
        ("status", json!({"room": "desk"})),
        ("create_room", json!({"room": "desk", "title": "Desk"})),
        (
            "post",
            json!({"room": "desk", "author": {"kind": "human", "name": PERSON}, "body": "Hello"}),
        ),
        ("deliberation_state", json!({"room": "desk"})),
        ("deliberation_result", json!({"room": "desk"})),
        ("computer_list", json!({})),
        ("computer_accept", json!({"computer": "k2"})),
        ("computer_block", json!({"computer": "k2"})),
        ("computer_trust", json!({"computer": "k2"})),
        ("computer_remove", json!({"computer": "k2"})),
        ("code_create", json!({"ttl": 900})),
        ("code_revoke", json!({"id": "c1"})),
        (
            "deliveries",
            json!({"app": "voice", "after": 0, "limit": 500}),
        ),
        ("log_read", json!({"after": 9, "limit": 200})),
    ]
}

/// A Radio that was never reached: a connection would fail the test as "not running".
fn unreached() -> (Scratch, Radio) {
    let scratch = Scratch::new();
    let radio = Radio::at(scratch.0.join("none.sock"));
    (scratch, radio)
}

fn not_allowed() -> Value {
    json!({"ok": false, "error": "not allowed"})
}

#[test]
fn each_op_of_the_screen_reaches_radio_as_sent() {
    let requests = full_requests();
    let ops: Vec<_> = requests.iter().map(|(op, _)| *op).collect();
    assert_eq!(
        ops,
        SCREEN_OPS.iter().map(|(op, _)| *op).collect::<Vec<_>>()
    );
    for (op, fields) in requests {
        let mut names: Vec<_> = fields.as_object().unwrap().keys().cloned().collect();
        names.sort();
        let mut listed: Vec<_> = SCREEN_OPS
            .iter()
            .find(|(have, _)| *have == op)
            .unwrap()
            .1
            .to_vec();
        listed.sort_unstable();
        assert_eq!(
            names, listed,
            "{op} is tested with every field it may carry"
        );
        let fake = FakeRadio::answering(&[json!({"ok": true})]);
        let answer = call(&fake.radio(), request(op, fields.clone())).unwrap();
        assert_eq!(answer, json!({"ok": true}), "{op}");
        let mut sent = fields;
        sent["op"] = op.into();
        sent["v"] = 1.into();
        assert_eq!(fake.requests(), vec![sent], "{op}");
    }
}

#[test]
fn every_other_op_radio_serves_is_refused_and_never_sent() {
    let (_scratch, radio) = unreached();
    let others: Vec<_> = radio_client::OPS
        .iter()
        .filter(|op| !SCREEN_OPS.iter().any(|(have, _)| have == *op))
        .collect();
    assert!(others.len() > 40, "{others:?}");
    for op in others
        .into_iter()
        .chain([&"", &"POST", &"post ", &"nonsense"])
    {
        let answer = call(&radio, request(op, json!({}))).unwrap();
        assert_eq!(answer, not_allowed(), "{op}");
    }
}

#[test]
fn a_field_outside_the_table_is_refused_and_never_sent() {
    let (_scratch, radio) = unreached();
    for (op, fields) in full_requests() {
        for (extra, value) in [
            ("networks", json!(true)),
            ("network", json!("n1")),
            ("op", json!(op)),
            ("v", json!(1)),
            ("drafted_from", json!([])),
        ] {
            let mut fields = fields.clone();
            fields[extra] = value;
            let answer = call(&radio, request(op, fields)).unwrap();
            assert_eq!(answer, not_allowed(), "{op} with {extra}");
        }
    }
}

#[test]
fn only_the_person_may_post() {
    let (_scratch, radio) = unreached();
    for author in [
        json!({"kind": "assistant", "name": PERSON}),
        json!({"kind": "human", "name": "Someone Else"}),
        json!({"kind": "human"}),
        json!({"kind": "human", "name": PERSON, "network": "n1"}),
        json!(PERSON),
        json!(null),
    ] {
        let post = json!({"room": "desk", "author": author, "body": "Hello"});
        let answer = call(&radio, request("post", post)).unwrap();
        assert_eq!(answer, not_allowed(), "{author}");
    }
    let nobody = json!({"room": "desk", "body": "Hello"});
    let answer = call(&radio, request("post", nobody)).unwrap();
    assert_eq!(answer, not_allowed());
}

#[test]
fn a_request_radio_could_not_read_is_refused_here() {
    let (_scratch, radio) = unreached();
    let answer = call(&radio, request("read", json!({"room": 3}))).unwrap();
    assert_eq!(
        answer,
        json!({"ok": false, "error": "not a request for read"})
    );
}

#[test]
fn radios_answer_reaches_the_screen() {
    let rooms = json!({"ok": true, "rooms": [{"id": "desk", "home": "k1", "title": "Desk",
        "created": 5.0, "last_seq": 2}]});
    let refused = json!({"ok": false, "error": "not in a fleet"});
    for answer in [rooms, refused] {
        let fake = FakeRadio::answering(std::slice::from_ref(&answer));
        let got = call(&fake.radio(), request("list_rooms", json!({}))).unwrap();
        assert_eq!(got, answer);
        fake.requests();
    }
}

#[test]
fn an_unsafe_refusal_phrase_is_replaced() {
    for phrase in ["", "bad\u{1b}[2J", "caf\u{e9}", &"x".repeat(201)] {
        let fake = FakeRadio::answering(&[json!({"ok": false, "error": phrase})]);
        let got = call(&fake.radio(), request("about", json!({}))).unwrap();
        assert_eq!(
            got,
            json!({"ok": false, "error": "no reason given"}),
            "{phrase:?}"
        );
        fake.requests();
    }
}

#[test]
fn a_stopped_radio_fails_the_call() {
    let (_scratch, radio) = unreached();
    let failed = call(&radio, request("about", json!({}))).unwrap_err();
    assert_eq!(failed.message, text::NOT_RUNNING);
}

// The screen reads `null` as an answer it can't read, and says to look before sending again. A
// refusal would say that nothing was sent.
#[test]
fn no_readable_answer_is_never_a_refusal() {
    let fake = FakeRadio::answering(&[json!("not an answer")]);
    let post =
        json!({"room": "desk", "author": {"kind": "human", "name": PERSON}, "body": "Hello"});
    let got = call(&fake.radio(), request("post", post)).unwrap();
    assert_eq!(got, Value::Null);
    assert_eq!(fake.requests().len(), 1);
}

fn assistant(home: &Path, name: &str, principal: &str) {
    use voice_core::crew::{Decisions, NewMember, new_member, slugify};
    new_member(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crew/_template"),
        &home.join(".claude/crew").join(slugify(name).unwrap()),
        &NewMember {
            decisions: Decisions::Python,
            name,
            pronouns: "they/them",
            principal,
            principal_pronouns: "they/them",
            repo_shown: "~/ai",
            date: "2026-12-24",
        },
    )
    .unwrap();
}

#[test]
fn the_person_is_the_one_every_assistant_learns_from() {
    let scratch = Scratch::new();
    assert_eq!(person_in(&scratch.0).unwrap(), "You");
    assistant(&scratch.0, "Wren", PERSON);
    assert_eq!(person_in(&scratch.0).unwrap(), PERSON);
    assistant(&scratch.0, "Quill", PERSON);
    assert_eq!(person_in(&scratch.0).unwrap(), PERSON);
    assistant(&scratch.0, "Pebble", "Rowan");
    assert_eq!(person_in(&scratch.0).unwrap(), "You");
}

/// A `member.json` edited by hand can hold a name Voice would not give it.
fn rename_principal(home: &Path, name: &str) {
    let file = home.join(".claude/crew/wren/member.json");
    let mut member: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    member["principal"] = name.into();
    fs::write(file, member.to_string()).unwrap();
}

// Radio would refuse the name or store it changed, and the person's own posts would then show as
// someone else's. 64 bytes is its limit; Voice counts characters.
#[test]
fn a_name_radio_would_not_keep_is_not_used() {
    let scratch = Scratch::new();
    assistant(&scratch.0, "Wren", PERSON);
    for (principal, expected) in [
        ("n".repeat(64), "n".repeat(64)),
        (
            "Zo\u{eb} O\u{2019}Neill".into(),
            "Zo\u{eb} O\u{2019}Neill".into(),
        ),
        (format!("a{}", "\u{e9}".repeat(32)), "You".into()),
        ("Ro\u{200B}bin".into(), "You".into()),
        ("Robin \u{2764}\u{FE0F}".into(), "You".into()),
        ("Robin\u{3164}".into(), "You".into()),
        ("Robin\u{E0100}".into(), "You".into()),
        (" Robin".into(), "You".into()),
        ("Robin\u{1b}".into(), "You".into()),
        ("  ".into(), "You".into()),
        (String::new(), "You".into()),
    ] {
        rename_principal(&scratch.0, &principal);
        assert_eq!(person_in(&scratch.0).unwrap(), expected, "{principal:?}");
    }
}

#[test]
fn only_a_post_needs_the_persons_name() {
    let scratch = Scratch::new();
    fs::create_dir_all(scratch.0.join(".claude")).unwrap();
    fs::write(scratch.0.join(".claude/crew"), "not a folder").unwrap();
    let unread = person_in(&scratch.0).unwrap_err().message;
    let about = call_in(&scratch.0, request("about", json!({}))).unwrap_err();
    assert_eq!(about.message, text::NOT_RUNNING);
    let author = json!({"kind": "human", "name": PERSON});
    let post = request(
        "post",
        json!({"room": "desk", "author": author, "body": "Hello"}),
    );
    // Said as a refusal: a failed call would say that Radio isn't running.
    assert_eq!(
        call_in(&scratch.0, post).unwrap(),
        json!({"ok": false, "error": unread})
    );
}

#[test]
fn a_call_posts_as_the_person_on_this_computer() {
    let scratch = Scratch::new();
    assistant(&scratch.0, "Wren", "Rowan");
    let post = |name: &str| {
        let author = json!({"kind": "human", "name": name});
        call_in(
            &scratch.0,
            request(
                "post",
                json!({"room": "desk", "author": author, "body": "Hello"}),
            ),
        )
    };
    for other in ["You", PERSON] {
        assert_eq!(post(other).unwrap(), not_allowed());
    }
    // Allowed, so it looks for Radio, which this home folder hasn't got.
    assert_eq!(post("Rowan").unwrap_err().message, text::NOT_RUNNING);
}

#[test]
fn the_log_shown_is_radios_own_file() {
    let scratch = Scratch::new();
    let opened = Cell::new(false);
    let show = || {
        show_log_in(&scratch.0, |path| {
            assert_eq!(path, scratch.0.join(".local/state/radio/radio.log"));
            opened.set(true);
            Ok(())
        })
    };
    assert_eq!(show().unwrap_err().message, text::NO_LOG);
    let folder = scratch.0.join(".local/state/radio");
    fs::create_dir_all(&folder).unwrap();
    std::os::unix::fs::symlink("/etc/hosts", folder.join("radio.log")).unwrap();
    assert_eq!(show().unwrap_err().message, text::NO_LOG);
    assert!(!opened.get());
    fs::remove_file(folder.join("radio.log")).unwrap();
    fs::write(folder.join("radio.log"), "").unwrap();
    show().unwrap();
    assert!(opened.get());
    let failed = show_log_in(&scratch.0, |_| Err(std::io::ErrorKind::NotFound.into()));
    assert_eq!(failed.unwrap_err().message, text::LOG_NOT_SHOWN);
}
