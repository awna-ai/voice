#[path = "common/waiting_fixture.rs"]
mod fixture;
use fixture::*;
use serde_json::json;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
};
use voice_grow::{
    record::{Decision, GivenBy, Status},
    refresh,
    waiting::{self, Choice, Outcome, Via},
};
use voice_ingest::private::lock_state;

#[test]
fn drafting_writes_the_private_question() {
    let f = Fixture::new();
    let _lock = lock_state(&f.home, &f.member.slug).unwrap();
    waiting::draft_locked(&f.store(), &f.proposal).unwrap();
    assert!(f.path().exists(), "draft must write a waiting change");
    assert_eq!(
        fs::metadata(f.path()).unwrap().permissions().mode() & 0o7777,
        0o600
    );
    assert_eq!(f.read(), f.value());
}

#[test]
fn clean_answers_settle_as_the_subject_and_close() {
    for (choice, via, decision, closed) in [
        (
            Choice::Approve,
            Via::Command,
            Decision::Approved,
            "approved",
        ),
        (Choice::Decline, Via::Voice, Decision::Rejected, "declined"),
    ] {
        let f = Fixture::new();
        f.write(&f.value());
        let out = waiting::answer(
            &f.store(),
            &f.dir,
            &f.proposal.id,
            choice,
            via,
            Some("A useful first step."),
            NOW,
        )
        .unwrap();
        assert!(
            matches!(out, Outcome::Settled { decision: d, .. } if d == decision),
            "{out:?}"
        );
        let approvals = f.store().approvals().unwrap();
        assert_eq!(approvals.len(), 1);
        assert_eq!(approvals[0].decision, decision);
        assert_eq!(approvals[0].role, GivenBy::Subject);
        assert_eq!(approvals[0].note.as_deref(), Some("A useful first step."));
        assert_eq!(f.read()["closed"], json!({"as":closed, "at":NOW}));
        if decision == Decision::Approved {
            assert!(refresh::waiting(&f.store(), &f.dir).unwrap().unwrap().1);
        }
        assert!(matches!(
            waiting::settle(&f.store(), &f.dir, NOW).unwrap(),
            Outcome::AlreadyClosed { .. }
        ));
        assert_eq!(f.store().approvals().unwrap(), approvals);
    }
}

fn refused_file(problem: &str) {
    let f = Fixture::new();
    let mut value = f.answered();
    match problem {
        "two" => value["answers"] = json!([value["answers"][0], value["answers"][0]]),
        "mismatch" => value["change"] = "prop-2026-03-04-002".into(),
        "unknown" => value["change"] = "not-a-change".into(),
        "member" => value["member"] = "lark".into(),
        "control" => value["answers"][0]["note"] = "a\u{0007}".into(),
        "empty" => value["answers"][0]["note"] = "  ".into(),
        "long" => value["answers"][0]["note"] = "x".repeat(2001).into(),
        "schema" => value["schema"] = "future".into(),
        "array" => value = json!([]),
        "via" => value["answers"][0]["via"] = "assistant".into(),
        "extra" => value["answers"][0]["extra"] = true.into(),
        "path" => value["proposal"] = f.home.join("elsewhere.json").to_str().unwrap().into(),
        "base" => value["base"] = "another-base".into(),
        "summary" => value["summary"] = "A different summary.".into(),
        "drafted" => value["drafted"] = "2026-03-05T09:00:00Z".into(),
        _ => {}
    }
    f.write(&value);
    if problem == "mismatch" {
        let mut other = f.proposal.clone();
        other.id = "prop-2026-03-04-002".into();
        f.store().save_proposal(&other).unwrap();
    }
    if problem == "link" {
        let target = f.path().with_file_name("answered.json");
        fs::rename(f.path(), &target).unwrap();
        symlink(target, f.path()).unwrap();
    }
    if problem == "mode" {
        fs::set_permissions(f.path(), fs::Permissions::from_mode(0o644)).unwrap();
    }
    if problem == "directory" {
        fs::remove_file(f.path()).unwrap();
        fs::create_dir(f.path()).unwrap();
    }
    if problem == "big" {
        fs::write(f.path(), vec![b' '; 65537]).unwrap();
    }
    let before = if problem == "directory" {
        vec![]
    } else {
        fs::read(f.path()).unwrap()
    };
    let approvals = f.store().approvals().unwrap();
    let out = waiting::settle(&f.store(), &f.dir, NOW).unwrap();
    assert!(matches!(out, Outcome::Waits { .. }), "{problem}: {out:?}");
    if problem != "directory" {
        assert_eq!(fs::read(f.path()).unwrap(), before, "{problem}");
    }
    assert_eq!(f.store().approvals().unwrap(), approvals, "{problem}");
}
macro_rules! refusal_tests {
    ($($name:ident => $problem:literal),* $(,)?) => { $(#[test] fn $name() { refused_file($problem); })* };
}
refusal_tests! {
    refuses_link => "link", refuses_mode => "mode", refuses_two_answers => "two",
    refuses_mismatched_id => "mismatch", refuses_unknown_id => "unknown", refuses_other_member => "member",
    refuses_control_note => "control", refuses_empty_note => "empty", refuses_long_note => "long",
    refuses_schema => "schema", refuses_array => "array", refuses_assistant_via => "via",
    refuses_unknown_field => "extra", refuses_directory => "directory", refuses_oversize => "big",
    refuses_proposal_path => "path", refuses_base => "base", refuses_summary => "summary",
    refuses_drafted => "drafted",
}

#[test]
fn stale_base_closes_without_using_kept_answers() {
    let f = Fixture::new();
    f.write(&f.answered());
    f.move_base();
    let out = waiting::settle(&f.store(), &f.dir, NOW).unwrap();
    assert!(matches!(out, Outcome::Superseded { .. }), "{out:?}");
    assert_eq!(f.read()["closed"]["as"], "superseded");
    assert!(f.store().approvals().unwrap().is_empty());
    let cases = f.store().cases().unwrap();
    for id in &f.proposal.cases {
        assert_eq!(cases.get(id).unwrap().status, Status::New);
    }
}

#[test]
fn answered_elsewhere_closes_without_a_second_approval() {
    let f = Fixture::new();
    f.write(&f.answered());
    refresh::answer(
        &f.store(),
        &f.dir,
        &f.proposal.id,
        Decision::Approved,
        None,
        NOW,
    )
    .unwrap();
    let approvals = f.store().approvals().unwrap();
    let out = waiting::settle(&f.store(), &f.dir, NOW).unwrap();
    assert!(
        matches!(
            out,
            Outcome::Settled {
                decision: Decision::Approved,
                ..
            }
        ),
        "{out:?}"
    );
    assert_eq!(f.read()["closed"]["as"], "approved");
    assert_eq!(f.store().approvals().unwrap(), approvals);
}

#[test]
fn answer_refuses_second_closed_and_wrong_id_without_writing() {
    for problem in ["second", "closed", "id", "note"] {
        let f = Fixture::new();
        let mut value = f.value();
        if problem == "second" {
            value = f.answered();
        }
        if problem == "closed" {
            value["closed"] = json!({"as":"declined", "at":NOW});
        }
        f.write(&value);
        let before = fs::read(f.path()).unwrap();
        let id = if problem == "id" {
            "prop-2026-03-04-002"
        } else {
            &f.proposal.id
        };
        let note = if problem == "note" { Some("  ") } else { None };
        assert!(
            waiting::answer(
                &f.store(),
                &f.dir,
                id,
                Choice::Approve,
                Via::Command,
                note,
                NOW
            )
            .is_err(),
            "{problem}"
        );
        assert_eq!(fs::read(f.path()).unwrap(), before);
        assert!(f.store().approvals().unwrap().is_empty());
    }
}

#[test]
fn show_recreates_missing_and_preserves_refused_files() {
    let f = Fixture::new();
    let (out, file) = waiting::show(&f.store(), &f.dir, NOW).unwrap();
    assert!(
        file.is_some(),
        "show must recreate a missing question: {out:?}"
    );
    assert_eq!(f.read(), f.value());
    fs::set_permissions(f.path(), fs::Permissions::from_mode(0o644)).unwrap();
    let before = fs::read(f.path()).unwrap();
    let (out, _) = waiting::show(&f.store(), &f.dir, NOW).unwrap();
    assert!(matches!(out, Outcome::Waits { .. }), "{out:?}");
    assert_eq!(fs::read(f.path()).unwrap(), before);
}

#[test]
fn an_unanswered_file_closes_when_the_change_was_answered_another_way() {
    let f = Fixture::new();
    // The drafted file holds no answer.
    f.write(&f.value());
    refresh::answer(
        &f.store(),
        &f.dir,
        &f.proposal.id,
        Decision::Rejected,
        None,
        NOW,
    )
    .unwrap();
    let out = waiting::settle(&f.store(), &f.dir, NOW).unwrap();
    assert!(
        matches!(
            out,
            Outcome::Settled {
                decision: Decision::Rejected,
                ..
            }
        ),
        "{out:?}"
    );
    assert_eq!(f.read()["closed"]["as"], "declined");
    assert_eq!(f.store().approvals().unwrap().len(), 1);
}

#[test]
fn an_unanswered_file_closes_as_superseded_when_the_decisions_move() {
    let f = Fixture::new();
    f.write(&f.value());
    f.move_base();
    let out = waiting::settle(&f.store(), &f.dir, NOW).unwrap();
    assert!(matches!(out, Outcome::Superseded { .. }), "{out:?}");
    assert_eq!(f.read()["closed"]["as"], "superseded");
    assert!(f.store().approvals().unwrap().is_empty());
}

fn newer_change_waits(f: &Fixture) {
    let mut newer = f.proposal.clone();
    newer.id = "prop-2026-03-04-002".into();
    f.store().save_proposal(&newer).unwrap();
    let (waiting, _) = refresh::waiting(&f.store(), &f.dir).unwrap().unwrap();
    assert_eq!(waiting.id, newer.id, "the newer change is the one waiting");
}

#[test]
fn an_answer_for_a_change_that_is_no_longer_the_waiting_one_waits() {
    let f = Fixture::new();
    // The file is right for change 001 in every other way: its own path and base.
    f.write(&f.answered());
    newer_change_waits(&f);
    let before = fs::read(f.path()).unwrap();
    let out = waiting::settle(&f.store(), &f.dir, NOW).unwrap();
    assert!(
        matches!(&out, Outcome::Waits { reason } if reason.contains("prop-2026-03-04-002")),
        "{out:?}"
    );
    assert_eq!(fs::read(f.path()).unwrap(), before);
    assert!(f.store().approvals().unwrap().is_empty());
}

#[test]
fn an_answer_settle_refuses_is_taken_back_so_nothing_changes() {
    let f = Fixture::new();
    f.write(&f.value());
    newer_change_waits(&f);
    let before = f.read();
    let out = waiting::answer(
        &f.store(),
        &f.dir,
        &f.proposal.id,
        Choice::Approve,
        Via::Command,
        None,
        NOW,
    )
    .unwrap();
    assert!(matches!(out, Outcome::Waits { .. }), "{out:?}");
    // Voice rewrites the file in its own layout, so compare what it says.
    assert_eq!(f.read(), before);
    assert!(f.store().approvals().unwrap().is_empty());
}
