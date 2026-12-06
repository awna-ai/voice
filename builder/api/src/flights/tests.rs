use super::*;
use serde_json::json;
use std::{
    fs,
    io::{BufRead, BufReader},
    os::unix::net::UnixListener,
    sync::atomic::{AtomicU64, Ordering},
    thread,
};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Server {
    dir: PathBuf,
    path: PathBuf,
    thread: Option<thread::JoinHandle<Vec<u8>>>,
}
impl Server {
    fn new(answer: Vec<u8>) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "voice-flight-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("f.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let thread = thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_millis(300)))
                .unwrap();
            let mut request = Vec::new();
            BufReader::new(&s).read_until(b'\n', &mut request).unwrap();
            let _ = s.write_all(&answer);
            request
        });
        Self {
            dir,
            path,
            thread: Some(thread),
        }
    }
    fn request(mut self) -> Vec<u8> {
        self.thread.take().unwrap().join().unwrap()
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}
fn server(value: Value) -> Server {
    let mut b = serde_json::to_vec(&value).unwrap();
    b.push(b'\n');
    Server::new(b)
}
fn key() -> HeldRequest {
    HeldRequest {
        room: "desk".into(),
        seq: 12,
    }
}
fn summary() -> Value {
    json!({"room":"desk","seq":12,"flight":"review","action":"pr.review","repo":"example/widgets","pr":42,"held_at":100,"expires_at":200,"head_moved":true,"summary":"Reviewed.","comments":1})
}
#[test]
fn home_is_required_and_absolute() {
    for home in [None, Some("".into()), Some("relative".into())] {
        assert_eq!(
            socket_for_home(home).unwrap_err().to_string(),
            text::NO_HOME
        );
    }
    assert_eq!(
        socket_for_home(Some("/tmp/example".into())).unwrap(),
        PathBuf::from("/tmp/example/.local/state/flight/flight.sock")
    );
}
#[test]
fn exact_requests_and_success_mapping() {
    let s = server(
        json!({"ok":true,"running":{"room":"desk","seq":12,"flight":"review"},"waiting":2,"held":1,"version":"1","future":true}),
    );
    let status = flights_status_in(&s.path).unwrap();
    assert_eq!(status.waiting, 2);
    assert_eq!(status.running.unwrap().flight, "review");
    assert_eq!(s.request(), b"{\"v\":1,\"op\":\"status\"}\n");
    let s = server(
        json!({"ok":true,"runs":[{"room":"desk","seq":12,"flight":"review","started":1,"ended":2,"status":"done","reason":"example"}]}),
    );
    let runs = flights_runs_in(&s.path).unwrap();
    assert_eq!(runs[0].ended, Some(2));
    assert_eq!(runs[0].status, "done");
    assert_eq!(runs[0].reason.as_deref(), Some("example"));
    assert_eq!(s.request(), b"{\"v\":1,\"op\":\"runs\",\"limit\":50}\n");
    let s = server(json!({"ok":true,"held":[summary()]}));
    let held = flights_held_in(&s.path).unwrap();
    assert_eq!(held[0].held_at, 100);
    assert_eq!(held[0].room, "desk");
    assert_eq!(held[0].seq, 12);
    assert_eq!(held[0].flight, "review");
    assert_eq!(held[0].action, "pr.review");
    assert_eq!(held[0].repo, "example/widgets");
    assert_eq!(held[0].pr, 42);
    assert_eq!(held[0].summary, "Reviewed.");
    assert_eq!(held[0].expires_at, 200);
    assert_eq!(held[0].comments, 1);
    assert!(held[0].head_moved);
    assert_eq!(s.request(), b"{\"v\":1,\"op\":\"held\"}\n");
    let mut item = summary();
    item.as_object_mut().unwrap().remove("expires_at");
    item.as_object_mut().unwrap().remove("comments");
    item["review"] = json!({"body":"Review body","comments":[{"path":"src/a.rs","line":7,"side":"RIGHT","body":"Comment"}]});
    let s = server(json!({"ok":true,"item":item,"expires_at":200}));
    let detail = flights_held_item_in(&s.path, key()).unwrap();
    assert_eq!(detail.body.as_deref(), Some("Review body"));
    assert_eq!(detail.line_comments[0].line, 7);
    assert_eq!(detail.line_comments[0].path, "src/a.rs");
    assert_eq!(detail.line_comments[0].side, "RIGHT");
    assert_eq!(detail.line_comments[0].body, "Comment");
    assert_eq!(detail.summary.expires_at, 200);
    assert_eq!(detail.summary.comments, 1);
    assert_eq!(
        s.request(),
        b"{\"v\":1,\"op\":\"held\",\"room\":\"desk\",\"seq\":12}\n"
    );
    for (outcome, expected) in [
        ("posted", ApprovalOutcome::Posted),
        ("expired", ApprovalOutcome::Expired),
        ("closed", ApprovalOutcome::Closed),
        ("head_moved", ApprovalOutcome::HeadMoved),
    ] {
        let s = server(json!({"ok":true,"outcome":outcome,"link":"https://example.test/review"}));
        let approved = flights_approve_in(&s.path, key()).unwrap();
        assert_eq!(approved.outcome, expected);
        assert_eq!(
            approved.link.as_deref(),
            Some("https://example.test/review")
        );
        assert_eq!(
            s.request(),
            b"{\"v\":1,\"op\":\"approve\",\"room\":\"desk\",\"seq\":12}\n"
        );
    }
    let s = server(json!({"ok":true,"outcome":"declined"}));
    flights_decline_in(&s.path, key()).unwrap();
    assert_eq!(
        s.request(),
        b"{\"v\":1,\"op\":\"decline\",\"room\":\"desk\",\"seq\":12}\n"
    );
}
#[test]
fn missing_and_dropped_socket_are_not_running() {
    let dir = std::env::temp_dir().join(format!("voice-flight-missing-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("f.sock");
    assert_eq!(
        flights_status_in(&path).unwrap_err().to_string(),
        text::NOT_RUNNING
    );
    let l = UnixListener::bind(&path).unwrap();
    drop(l);
    assert_eq!(
        flights_status_in(&path).unwrap_err().to_string(),
        text::NOT_RUNNING
    );
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn malformed_closed_and_oversize_answers_are_not_answers() {
    for answer in [
        vec![],
        b"garbage\n".to_vec(),
        b"{\"ok\":true}\n".to_vec(),
        b"{\"ok\":3}\n".to_vec(),
        b"{\"ok\":false}\n".to_vec(),
        {
            let mut b = br#"{"ok":false,"error":""#.to_vec();
            b.extend(vec![b'x'; 4 * 1024 * 1024]);
            b.extend(b"\"}\n");
            b
        },
    ] {
        let s = Server::new(answer);
        assert_eq!(
            flights_status_in(&s.path).unwrap_err().to_string(),
            text::NO_ANSWER
        );
        s.request();
    }
}
#[test]
fn fixed_failures_never_echo_untrusted_text() {
    for (phrase, sentence) in [
        ("the companion is not running", text::NOT_RUNNING),
        ("the companion did not answer", text::NO_ANSWER),
        ("busy", text::BUSY),
        ("the companion is stopping", text::STOPPING),
        ("refused: another user", text::OTHER_USER),
        ("no such held result", text::NO_HELD),
        ("not a request", text::VERSION),
        ("unsupported version", text::VERSION),
        ("request too long", text::VERSION),
        ("/private/untrusted room", text::FAILED),
    ] {
        let s = server(json!({"ok":false,"error":phrase}));
        assert_eq!(
            flights_status_in(&s.path).unwrap_err().to_string(),
            sentence
        );
        s.request();
    }
}
#[test]
fn invalid_keys_send_nothing() {
    let dir = std::env::temp_dir().join(format!("voice-flight-key-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("f.sock");
    let l = UnixListener::bind(&path).unwrap();
    l.set_nonblocking(true).unwrap();
    for room in [
        "".to_string(),
        "x".repeat(257),
        "bad\nroom".into(),
        "é".repeat(129),
    ] {
        assert!(flights_approve_in(&path, HeldRequest { room, seq: 1 }).is_err());
    }
    for seq in [0, 1 << 53, u64::MAX] {
        assert!(
            flights_decline_in(
                &path,
                HeldRequest {
                    room: "desk".into(),
                    seq
                }
            )
            .is_err()
        );
    }
    assert_eq!(
        l.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    drop(l);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn read_deadline_is_total() {
    let (mut reader, mut writer) = UnixStream::pair().unwrap();
    let worker = thread::spawn(move || {
        for _ in 0..100 {
            if writer.write_all(b" ").is_err() {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
    });
    let start = Instant::now();
    assert!(read_line(&mut reader, Duration::from_millis(25)).is_err());
    assert!(start.elapsed() < Duration::from_millis(100));
    drop(reader);
    worker.join().unwrap();
}
#[test]
fn malformed_payloads_are_refused_for_each_operation() {
    for value in [
        json!({"ok":true,"waiting":0,"held":0,"version":"1"}),
        json!({"ok":true,"running":null,"waiting":0,"held":0}),
        json!({"ok":true,"running":null,"waiting":-1,"held":0,"version":"1"}),
        json!({"ok":true,"running":{"room":"desk","flight":"review"},"waiting":0,"held":0,"version":"1"}),
    ] {
        let s = server(value);
        assert_eq!(
            flights_status_in(&s.path).unwrap_err().to_string(),
            text::NO_ANSWER
        );
        s.request();
    }
    let s = server(
        json!({"ok":true,"runs":[{"room":"desk","seq":1,"flight":"review","started":1,"status":"unknown"}]}),
    );
    assert_eq!(
        flights_runs_in(&s.path).unwrap_err().to_string(),
        text::NO_ANSWER
    );
    s.request();
    let mut item = summary();
    item["action"] = json!("unknown");
    let s = server(json!({"ok":true,"held":[item]}));
    assert_eq!(
        flights_held_in(&s.path).unwrap_err().to_string(),
        text::NO_ANSWER
    );
    s.request();
    let s = server(json!({"ok":true,"outcome":"unknown"}));
    assert_eq!(
        flights_approve_in(&s.path, key()).unwrap_err().to_string(),
        text::NO_ANSWER
    );
    s.request();
    let s = server(json!({"ok":true,"outcome":"posted"}));
    assert_eq!(
        flights_decline_in(&s.path, key()).unwrap_err().to_string(),
        text::NO_ANSWER
    );
    s.request();
}
#[test]
fn idle_empty_and_optional_fields() {
    let s = server(json!({"ok":true,"running":null,"waiting":0,"held":0,"version":"1"}));
    assert!(flights_status_in(&s.path).unwrap().running.is_none());
    s.request();
    let s = server(json!({"ok":true,"runs":[]}));
    assert!(flights_runs_in(&s.path).unwrap().is_empty());
    s.request();
    let s = server(json!({"ok":true,"held":[]}));
    assert!(flights_held_in(&s.path).unwrap().is_empty());
    s.request();
    let s = server(json!({"ok":true,"outcome":"posted","future":true}));
    let a = flights_approve_in(&s.path, key()).unwrap();
    assert_eq!(a.outcome, ApprovalOutcome::Posted);
    assert!(a.link.is_none());
    s.request();
    let mut i = summary();
    i["review"] = Value::Null;
    let s = server(json!({"ok":true,"item":i,"expires_at":200}));
    let d = flights_held_item_in(&s.path, key()).unwrap();
    assert!(d.body.is_none());
    assert!(d.line_comments.is_empty());
    s.request();
}
#[test]
fn request_cap_refuses_before_connecting() {
    assert_eq!(
        call(
            Path::new("/no-socket"),
            json!({"v":1,"op":"status","extra":"x".repeat(4096)}),
            Duration::from_millis(50)
        )
        .unwrap_err()
        .to_string(),
        text::VERSION
    );
}
#[test]
fn boundary_keys_are_sent() {
    let room = "é".repeat(128);
    let seq = (1u64 << 53) - 1;
    let s = server(json!({"ok":true,"outcome":"declined"}));
    flights_decline_in(
        &s.path,
        HeldRequest {
            room: room.clone(),
            seq,
        },
    )
    .unwrap();
    let bytes = s.request();
    assert!(bytes.len() <= 4096);
    let r: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(r["room"], room);
    assert_eq!(r["seq"], seq);
}
#[test]
fn error_sentences_are_exact() {
    for (phrase, sentence) in [
        (
            "the companion is not running",
            "Flight isn't running on this computer.",
        ),
        (
            "the companion did not answer",
            "Flight didn't answer. Try again in a moment.",
        ),
        ("busy", "Flight is busy. Try again in a moment."),
        (
            "the companion is stopping",
            "Flight is stopping. Try again once it has started again.",
        ),
        (
            "refused: another user",
            "Flight belongs to another user on this computer.",
        ),
        (
            "no such held result",
            "That result isn't held any more. Refresh to see what is.",
        ),
        (
            "not a request",
            "This Voice and the Flight on this computer don't speak the same version. Update both.",
        ),
        (
            "unknown",
            "Flight couldn't do that. Try again; if it fails again, please report it.",
        ),
    ] {
        let s = server(json!({"ok":false,"error":phrase}));
        assert_eq!(
            flights_status_in(&s.path).unwrap_err().to_string(),
            sentence
        );
        s.request();
    }
}
#[test]
fn answer_at_bound_is_accepted() {
    let mut value =
        json!({"ok":true,"running":null,"waiting":0,"held":0,"version":"1","future":""});
    let base = serde_json::to_vec(&value).unwrap().len() + 1;
    value["future"] = json!("x".repeat(4 * 1024 * 1024 - base));
    let s = server(value);
    assert!(flights_status_in(&s.path).unwrap().running.is_none());
    s.request();
}
#[test]
fn refusal_is_read_even_when_write_fails() {
    let (mut client, mut companion) = UnixStream::pair().unwrap();
    client.shutdown(std::net::Shutdown::Write).unwrap();
    assert!(client.write_all(b"probe").is_err());
    companion
        .write_all(b"{\"ok\":false,\"error\":\"busy\"}\n")
        .unwrap();
    assert_eq!(
        exchange(client, b"request\n", Duration::from_millis(100))
            .unwrap_err()
            .to_string(),
        text::BUSY
    );
}
#[test]
fn malformed_review_comments_are_not_answers() {
    for comment in [
        json!({"path":"src/a.rs","line":1,"side":"MIDDLE","body":"Text"}),
        json!({"path":"src/a.rs","line":1,"side":"LEFT"}),
        json!({"path":"src/a.rs","line":-1,"side":"RIGHT","body":"Text"}),
    ] {
        let mut i = summary();
        i["review"] = json!({"body":"Review","comments":[comment]});
        let s = server(json!({"ok":true,"item":i,"expires_at":200}));
        assert_eq!(
            flights_held_item_in(&s.path, key())
                .unwrap_err()
                .to_string(),
            text::NO_ANSWER
        );
        s.request();
    }
}
#[test]
fn key_validation_boundaries_without_a_listener() {
    for room in ["".to_string(), "x".repeat(257), "bad\nroom".into()] {
        assert_eq!(
            validate(&HeldRequest { room, seq: 1 })
                .unwrap_err()
                .to_string(),
            text::VERSION
        );
    }
    for seq in [0, 1 << 53, u64::MAX] {
        assert_eq!(
            validate(&HeldRequest {
                room: "desk".into(),
                seq
            })
            .unwrap_err()
            .to_string(),
            text::VERSION
        );
    }
    validate(&HeldRequest {
        room: "é".repeat(128),
        seq: (1 << 53) - 1,
    })
    .unwrap();
}
#[test]
fn required_status_shape_without_a_listener() {
    assert!(decode::<StatusAnswer>(json!({"waiting":0,"held":0,"version":"1"})).is_err());
    assert!(
        decode::<StatusAnswer>(json!({"running":null,"waiting":-1,"held":0,"version":"1"}))
            .is_err()
    );
    let status: StatusAnswer =
        decode(json!({"running":null,"waiting":0,"held":0,"version":"1","future":true})).unwrap();
    assert!(status.running.is_none());
}
#[test]
fn exact_request_objects_without_a_listener() {
    for (op, expected) in [
        ("status", r#"{"v":1,"op":"status"}"#),
        ("runs", r#"{"v":1,"op":"runs","limit":50}"#),
        ("held", r#"{"v":1,"op":"held"}"#),
    ] {
        assert_eq!(
            serde_json::to_string(&request(op, None).unwrap()).unwrap(),
            expected
        );
    }
    for op in ["held", "approve", "decline"] {
        let value = request(op, Some(&key())).unwrap();
        assert_eq!(value, json!({"v":1,"op":op,"room":"desk","seq":12}));
    }
}
fn paired_answer(answer: Vec<u8>) -> Result<Value> {
    let (client, mut companion) = UnixStream::pair().unwrap();
    let (consumed, wait) = std::sync::mpsc::channel();
    let writer = thread::spawn(move || {
        let mut request = Vec::new();
        BufReader::new(&companion)
            .read_until(b'\n', &mut request)
            .unwrap();
        let closes_without_answer = answer.is_empty();
        let _ = companion.write_all(&answer);
        if !closes_without_answer {
            let _ = wait.recv();
        }
    });
    let answer = exchange(client, b"request\n", Duration::from_millis(500));
    let _ = consumed.send(());
    writer.join().unwrap();
    answer
}
#[test]
fn malformed_and_bounded_answers_without_a_listener() {
    for answer in [
        vec![],
        b"not JSON\n".to_vec(),
        b"{\"ok\":3}\n".to_vec(),
        b"{\"ok\":false}\n".to_vec(),
        {
            let mut b = br#"{"ok":true,"future":""#.to_vec();
            b.extend(vec![b'x'; 4 * 1024 * 1024]);
            b.extend(b"\"}\n");
            b
        },
    ] {
        assert_eq!(
            paired_answer(answer).unwrap_err().to_string(),
            text::NO_ANSWER
        );
    }
    let value = json!({"ok":true,"future":true});
    let mut bytes = serde_json::to_vec(&value).unwrap();
    bytes.push(b'\n');
    assert_eq!(paired_answer(bytes).unwrap(), value);
}
#[test]
fn fixed_error_answers_without_a_listener() {
    for (phrase, expected) in [
        ("busy", "Flight is busy. Try again in a moment."),
        (
            "the companion is stopping",
            "Flight is stopping. Try again once it has started again.",
        ),
        (
            "refused: another user",
            "Flight belongs to another user on this computer.",
        ),
        (
            "no such held result",
            "That result isn't held any more. Refresh to see what is.",
        ),
        (
            "not a request",
            "This Voice and the Flight on this computer don't speak the same version. Update both.",
        ),
        (
            "unsupported version",
            "This Voice and the Flight on this computer don't speak the same version. Update both.",
        ),
        (
            "request too long",
            "This Voice and the Flight on this computer don't speak the same version. Update both.",
        ),
        (
            "the companion is not running",
            "Flight isn't running on this computer.",
        ),
        (
            "the companion did not answer",
            "Flight didn't answer. Try again in a moment.",
        ),
        (
            "untrusted path room",
            "Flight couldn't do that. Try again; if it fails again, please report it.",
        ),
    ] {
        let mut bytes = serde_json::to_vec(&json!({"ok":false,"error":phrase})).unwrap();
        bytes.push(b'\n');
        assert_eq!(paired_answer(bytes).unwrap_err().to_string(), expected);
    }
}

#[test]
fn approval_mapping_without_a_listener() {
    for (wire, expected) in [
        ("posted", ApprovalOutcome::Posted),
        ("expired", ApprovalOutcome::Expired),
        ("closed", ApprovalOutcome::Closed),
        ("head_moved", ApprovalOutcome::HeadMoved),
    ] {
        let answer: Approval = decode(json!({"outcome":wire,"future":true})).unwrap();
        assert_eq!(ApprovalOutcome::from(answer.outcome), expected);
        assert!(answer.link.is_none());
    }
    assert!(decode::<Approval>(json!({"outcome":"unknown"})).is_err());
    assert!(decode::<Decline>(json!({"outcome":"posted"})).is_err());
}
#[test]
fn missing_socket_without_a_listener() {
    let path =
        std::env::temp_dir().join(format!("voice-no-such-flight-{}.sock", std::process::id()));
    assert_eq!(
        flights_status_in(&path).unwrap_err().to_string(),
        text::NOT_RUNNING
    );
}
#[test]
fn enum_fields_are_strings_without_a_listener() {
    let mut held = summary();
    held["action"] = json!({"pr.review":null});
    let mut item = held.clone();
    item["review"] = Value::Null;
    let checks = [
        decode::<Approval>(json!({"outcome":{"posted":null}})).is_err(),
        decode::<Decline>(json!({"outcome":{"declined":null}})).is_err(),
        decode::<Held>(held).is_err(),
        decode::<Item>(item).is_err(),
        decode::<Run>(
            json!({"room":"desk","seq":12,"flight":"review","started":1,"status":{"done":null}}),
        )
        .is_err(),
        decode::<Comment>(
            json!({"path":"src/a.rs","line":1,"side":{"RIGHT":null},"body":"Comment"}),
        )
        .is_err(),
    ];
    assert_eq!(checks, [true; 6]);
    decode::<Approval>(json!({"outcome":"posted","future":true})).unwrap();
    decode::<Decline>(json!({"outcome":"declined","future":true})).unwrap();
    decode::<Held>(summary()).unwrap();
    let mut item = summary();
    item["review"] = Value::Null;
    decode::<Item>(item).unwrap();
    decode::<Run>(json!({"room":"desk","seq":12,"flight":"review","started":1,"status":"done"}))
        .unwrap();
    decode::<Comment>(json!({"path":"src/a.rs","line":1,"side":"RIGHT","body":"Comment"})).unwrap();
}

#[test]
fn peer_user_must_match_before_sending() {
    assert!(require_same_user(501, 501).is_ok());
    assert_eq!(
        require_same_user(502, 501).unwrap_err().to_string(),
        text::OTHER_USER
    );
}

#[test]
fn same_user_socket_can_exchange() {
    let (client, mut companion) = UnixStream::pair().unwrap();
    let worker = thread::spawn(move || {
        let mut bytes = Vec::new();
        BufReader::new(&companion)
            .read_until(b'\n', &mut bytes)
            .unwrap();
        assert_eq!(bytes, b"{\"op\":\"status\",\"v\":1}\n");
        companion.write_all(b"{\"ok\":true}\n").unwrap();
    });
    assert_eq!(
        exchange(
            client,
            b"{\"op\":\"status\",\"v\":1}\n",
            Duration::from_millis(300)
        )
        .unwrap(),
        json!({"ok":true})
    );
    worker.join().unwrap();
}

#[test]
fn buffered_status_is_read_after_peer_closes() {
    let (client, mut companion) = UnixStream::pair().unwrap();
    let status = json!({"ok":true,"running":null,"waiting":0,"held":0,"version":"1"});
    let mut bytes = serde_json::to_vec(&status).unwrap();
    bytes.push(b'\n');
    companion.write_all(&bytes).unwrap();
    drop(companion);
    assert_eq!(
        exchange(client, b"request\n", Duration::from_millis(100)).unwrap(),
        status
    );
}

#[test]
fn exchange_refuses_other_user_without_writing() {
    let (client, mut companion) = UnixStream::pair().unwrap();
    companion.write_all(b"{\"ok\":true}\n").unwrap();
    companion
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    // SAFETY: geteuid has no preconditions.
    let current = unsafe { libc::geteuid() } + 1;
    let result = exchange_as(client, b"request\n", Duration::from_millis(100), current);
    let mut bytes = [0; 64];
    assert_eq!(
        companion.read(&mut bytes).unwrap(),
        0,
        "no request may be sent"
    );
    assert_eq!(result.unwrap_err().to_string(), text::OTHER_USER);
}
