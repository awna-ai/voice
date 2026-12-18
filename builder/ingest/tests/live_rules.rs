mod common;
#[path = "common/live.rs"]
mod fixture;
use fixture::{line, setup};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt};
use voice_ingest::{live::*, mine::to_jsonl, private::write_private};

fn run(rows: &[String]) -> LiveMined {
    let (s, m, f) = setup();
    mine_live(
        &m,
        &f,
        &s.0,
        rows.join("\n").as_bytes(),
        &Default::default(),
    )
}

#[test]
fn took_rec() {
    let mined = run(&[line(json!({}))]);
    assert_eq!(
        to_jsonl(&mined.records),
        r#"{"id": "question:164ea7e4535d", "kind": "question", "timestamp": "2026-01-01T00:00:00.000Z", "project": "live", "header": "", "question": "Ship?", "multiSelect": false, "options": [{"label": "Go (Recommended)", "description": ""}], "recommended": "Go (Recommended)", "picks": ["Go (Recommended)"], "own_words": "", "notes": "", "outcome": "took_rec", "split": "train", "ari_pick": "Go (Recommended)"}
"#
    );
}
#[test]
fn own_words() {
    let mined = run(&[line(json!({"robin_answer":" Wait "}))]);
    assert_eq!(mined.records.len(), 1);
    let r = &mined.records[0];
    assert_eq!(r["picks"], json!([]));
    assert_eq!(r["own_words"], "Wait");
    assert_eq!(r["outcome"], "own_words");
}
#[test]
fn no_answer() {
    assert_eq!(
        run(&[
            "{}".into(),
            line(json!({"robin_answer":2})),
            line(json!({"robin_answer":" "}))
        ])
        .no_answer,
        3
    );
}
#[test]
fn unreadable() {
    assert_eq!(
        run(&[
            "bad".into(),
            "[]".into(),
            " \n".into(),
            r#"{"robin_answer":"go"}"#.into(),
            line(json!({"question":" "})),
            line(json!({"question":3})),
            r#"{"question":"Ship?","robin_answer":"Go","timestamp":"2026-01-01"}"#.into(),
            line(json!({"ari_pick":" "})),
            line(json!({"timestamp":2})),
            line(json!({"timestamp":"bad"}))
        ])
        .unreadable,
        9
    );
}
#[test]
fn known() {
    let (s, m, f) = setup();
    let history = br#"{"kind":"question","question":"  GO   now "}"#.to_vec();
    for (source, count) in [("history", 1), ("live", 0)] {
        let known =
            history_questions(&[(format!("decisions-{source}.jsonl"), history.clone())]).unwrap();
        let mined = mine_live(
            &m,
            &f,
            &s.0,
            line(json!({"question":"Go now"})).as_bytes(),
            &known,
        );
        assert_eq!(mined.known, count);
        assert_eq!(mined.records.len(), 1 - count);
    }
    assert_eq!(
        history_questions(&[("decisions-a.jsonl".into(), b"\nbad".to_vec())])
            .unwrap_err()
            .to_string(),
        "decisions-a.jsonl: line 2 is not JSON"
    );
}
#[test]
fn known_before_privacy() {
    let (s, m, f) = setup();
    let history = br#"{"kind":"question","question":"my doctor said"}"#.to_vec();
    let known = history_questions(&[("decisions-history.jsonl".into(), history)]).unwrap();
    let log = line(json!({"question":"my doctor said"}));
    let mined = mine_live(&m, &f, &s.0, log.as_bytes(), &known);
    assert_eq!((mined.known, mined.personal), (1, 0));
}
#[test]
fn history_newlines() {
    for newline in ["\r", "\r\n"] {
        let history = [
            r#"{"kind":"question","question":"A?"}"#,
            r#"{"kind":"question","question":"B?"}"#,
        ]
        .join(newline);
        let known =
            history_questions(&[("decisions-history.jsonl".into(), history.into_bytes())]).ok();
        assert_eq!(known, Some(["a?".into(), "b?".into()].into()));
    }
}
#[test]
fn privacy() {
    let mined = run(&[
        line(json!({"question":"my doctor"})),
        line(json!({"robin_answer":"1234567"})),
    ]);
    assert_eq!(
        (mined.personal, mined.secret, mined.records.len()),
        (1, 1, 0)
    );
}
#[test]
fn folders() {
    let mined = run(&[
        line(
            json!({"work":"/other","fence_folder":"-a","fence_folder_resolved":"-b2","compartment":"Hidden 1234"}),
        ),
        line(
            json!({"work":"/Kit","fence_folder":"BAD","fence_folder_resolved":"bad","compartment":""}),
        ),
        line(json!({"work":"kit","compartment":2})),
        line(json!({"work":"/Kit","fence_folder":"-Demo","fence_folder_resolved":"-x_y"})),
    ]);
    assert_eq!(mined.records.len(), 4);
    let r = &mined.records;
    assert_eq!(r[0]["fence_folder"], "-a");
    assert_eq!(r[0]["fence_folder_resolved"], "-b2");
    assert_eq!(r[1]["fence_folder"], "-kit");
    assert!(!r[1].contains_key("fence_folder_resolved"));
    assert!(!r[2].contains_key("fence_folder"));
    assert_eq!(r[3]["fence_folder"], "-kit");
    assert!(!r[3].contains_key("fence_folder_resolved"));
    assert!(r.iter().all(|row| !row.contains_key("compartment")));
}
#[test]
fn sorted() {
    let mined = run(&[
        line(json!({"timestamp":"2026-02-01","question":"Later?"})),
        line(json!({"question":"Wait?"})),
        line(json!({})),
    ]);
    assert_eq!(
        mined
            .records
            .iter()
            .map(|r| &r["question"])
            .collect::<Vec<&Value>>(),
        ["Ship?", "Wait?", "Later?"]
    );
}
#[test]
fn missing() {
    let (s, m, f) = setup();
    assert_eq!(mine_live_state(&m, &f, &s.0, "live").unwrap(), None);
    assert!(!s.0.join(".claude/state/ari/decisions-live.jsonl").exists());
}
#[test]
fn invalid_history() {
    let (s, m, f) = setup();
    let path = write_private(&s.0, "ari", "live.jsonl", line(json!({})).as_bytes()).unwrap();
    write_private(&s.0, "ari", "decisions-history.jsonl", b"not json\n").unwrap();
    assert_eq!(
        mine_live_state(&m, &f, &s.0, "live")
            .unwrap_err()
            .to_string(),
        "decisions-history.jsonl: line 1 is not JSON"
    );
    assert!(!path.with_file_name("decisions-live.jsonl").exists());
}
#[test]
fn exact_limit() {
    const LIMIT: u64 = 64 * 1024 * 1024;
    assert_eq!(MAX_LIVE_BYTES, LIMIT);
    let (s, m, f) = setup();
    let mut log = line(json!({})).into_bytes();
    log.resize(LIMIT as usize, b' ');
    write_private(&s.0, "ari", "live.jsonl", &log).unwrap();
    let mined = mine_live_state(&m, &f, &s.0, "live").unwrap().unwrap();
    assert_eq!(mined.records.len(), 1);
}
#[test]
fn oversized() {
    const LIMIT: u64 = 64 * 1024 * 1024;
    let (s, m, f) = setup();
    let path = write_private(&s.0, "ari", "live.jsonl", b"").unwrap();
    fs::File::create(&path).unwrap().set_len(LIMIT + 1).unwrap();
    assert_eq!(
        mine_live_state(&m, &f, &s.0, "live")
            .err()
            .map(|e| e.to_string())
            .as_deref(),
        Some("live: the log is over 64 MiB")
    );
    assert!(!path.with_file_name("decisions-live.jsonl").exists());
}
#[test]
fn compartments() {
    let (s, mut m, f) = setup();
    m.extra.insert("compartments".into(), json!({}));
    let path = write_private(&s.0, "ari", "decisions-live.jsonl", b"old").unwrap();
    fs::create_dir(path.with_file_name("live.jsonl")).unwrap();
    assert_eq!(
        mine_live_state(&m, &f, &s.0, "live")
            .err()
            .map(|e| e.to_string())
            .as_deref(),
        Some("Ari keeps history by compartment, and Voice can't read its recorded answers yet.")
    );
    assert_eq!(fs::read(path).unwrap(), b"old");
}
#[test]
fn private_output() {
    let (s, m, f) = setup();
    for log in [line(json!({})), "{}".into()] {
        let path = write_private(&s.0, "ari", "live.jsonl", log.as_bytes())
            .unwrap()
            .with_file_name("decisions-live.jsonl");
        assert!(mine_live_state(&m, &f, &s.0, "live").unwrap().is_some());
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(fs::read(path).unwrap().is_empty(), log == "{}");
    }
}
#[test]
fn summary() {
    assert_eq!(
        live_summary(
            "demo",
            &LiveMined {
                no_answer: 1,
                known: 2,
                unreadable: 3,
                personal: 4,
                secret: 5,
                ..Default::default()
            }
        ),
        "demo: kept 0 answers; skipped 1 with no answer from you, 2 already in the history, 3 unreadable lines\ndemo: dropped 4 personal records, 5 secret records\n"
    );
}
