mod common;
#[path = "common/live.rs"]
mod fixture;
use common::{parity_tools_available, repo};
use fixture::{line, setup};
use serde_json::json;
use std::{fs, process::Command};
use voice_ingest::{
    live::{live_summary, mine_live_state},
    private::write_private,
};

#[test]
fn python_parity() {
    if !parity_tools_available() {
        return;
    }
    let (s, m, f) = setup();
    fs::write(
        s.0.join("private.json"),
        r#"{"sources":[{"name":"live","kind":"live","consent":"2026-01-01"}]}"#,
    )
    .unwrap();
    write_private(
        &s.0,
        "ari",
        "decisions-history.jsonl",
        br#"{"kind":"question","question":"Old?"}"#,
    )
    .unwrap();
    let log = [
        line(json!({"question":"Wait?","robin_answer":" Later ","work":"/Kit"})),
        line(json!({"fence_folder":"-demo"})),
        "{}".into(),
        "bad".into(),
        line(json!({"question":"old?"})),
        line(json!({"question":"my doctor"})),
        line(json!({"question":"1234567"})),
    ]
    .join("\n");
    let path = write_private(&s.0, "ari", "live.jsonl", log.as_bytes())
        .unwrap()
        .with_file_name("decisions-live.jsonl");
    let py = Command::new("python3")
        .env("HOME", &s.0)
        .arg("-I")
        .arg(repo().join("scripts/crew_decisions.py"))
        .arg("--member")
        .arg(s.0.join("member.json"))
        .args(["sources", "mine"])
        .output()
        .unwrap();
    assert!(
        py.status.success(),
        "{}",
        String::from_utf8_lossy(&py.stderr)
    );
    let expected = fs::read(&path).unwrap();
    fs::remove_file(&path).unwrap();
    let result = mine_live_state(&m, &f, &s.0, "live").unwrap();
    assert!(result.is_some());
    assert_eq!(fs::read(path).unwrap(), expected);
    assert_eq!(live_summary("live", &result.unwrap()).as_bytes(), py.stdout);
}
