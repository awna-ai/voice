mod common;

use common::{Scratch, seed_ledger};
use std::time::SystemTime;
use voice_agent::ledger::{Cap, Session, StepUse, local_day, step_use};

#[test]
fn step_use_counts_only_the_requested_step_without_taking_the_session_lock() {
    let home = Scratch::new("step-use");
    let absent = step_use(&home.0, "wren", "guest-panel-turn").unwrap();
    assert_eq!(
        absent,
        StepUse {
            today: 0,
            last_day: None
        }
    );
    assert!(!home.0.join(".claude/state/wren").exists());
    let today = local_day(SystemTime::now());
    seed_ledger(
        &home.0,
        &[
            // Deliberately out of order: the last line is not the newest day.
            format!(
                r#"{{"day":"{today}","step":"guest-panel-turn","outcome":"started","cost_usd":5}}"#
            ),
            format!(r#"{{"day":"{today}","step":"panel-turn","cost_usd":0.01}}"#),
            format!(r#"{{"day":"{today}","step":"ask","cost_usd":0.01}}"#),
            format!(
                r#"{{"day":"{today}","step":"guest-panel-turn","outcome":"failed","cost_usd":0.01}}"#
            ),
            r#"{"day":"2001-01-01","step":"guest-panel-turn","cost_usd":0.01}"#.into(),
        ],
    );
    let _held = Session::open_existing(&home.0, "wren", Cap::default()).unwrap();
    let used = step_use(&home.0, "wren", "guest-panel-turn").unwrap();
    assert_eq!(
        used.today, 2,
        "only today's guest turns, including started and failed calls, count"
    );
    assert_eq!(used.last_day.as_deref(), Some(today.as_str()));
    seed_ledger(
        &home.0,
        &[
            r#"{"day":"2001-01-02","step":"guest-panel-turn","cost_usd":0}"#.into(),
            r#"{"day":"2001-01-01","step":"guest-panel-turn","cost_usd":0}"#.into(),
        ],
    );
    assert_eq!(
        step_use(&home.0, "wren", "guest-panel-turn").unwrap(),
        StepUse {
            today: 0,
            last_day: Some("2001-01-02".into())
        }
    );
}

#[test]
fn step_use_reports_the_same_damaged_ledger_error_as_the_session() {
    let home = Scratch::new("step-use-damaged");
    for damaged in [
        "{",
        r#"{"day":"2001-01-01","step":"guest-panel-turn","cost_usd":-1}"#,
    ] {
        seed_ledger(&home.0, &[damaged.into()]);
        let held = Session::open_existing(&home.0, "wren", Cap::default()).unwrap();
        let used = step_use(&home.0, "wren", "guest-panel-turn");
        assert!(
            used.is_err(),
            "step_use must refuse a damaged ledger: {damaged}"
        );
        let path = home.0.join(".claude/state/wren/runs.jsonl");
        let expected = format!(
            "Voice's record of what it has spent for this assistant can't be read, so it won't spend anything more. The record is {}.",
            path.display()
        );
        assert_eq!(
            used.err().map(|error| error.to_string()),
            Some(expected.clone())
        );
        assert_eq!(
            held.spent_today().err().map(|error| error.to_string()),
            Some(expected)
        );
    }
}
