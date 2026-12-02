//! Weekly checks use isolated assistants, a fixed clock and an injected drafter.
use serde_json::json;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use voice_api::{dto::*, weekly::*};
use voice_grow::{
    diff, keep,
    record::*,
    schedule::{LocalWall, Outcome, ScheduleLine},
    store::{Store, utc_stamp},
    version::version,
};
use voice_ingest::{filters::Filters, private::write_private_at};
static NEXT: AtomicUsize = AtomicUsize::new(0);
// Monday 2026-03-02 at 09:30 UTC; the fake local clock also uses UTC.
fn slot() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_772_443_800)
}
fn wall(weekday: u8, hour: u8, minute: u8) -> LocalWall {
    LocalWall {
        weekday,
        hour,
        minute,
        second: 0,
    }
}
struct Home {
    path: PathBuf,
}
impl Home {
    fn new(count: usize) -> Self {
        let path = std::env::temp_dir().join(format!(
            "voice-weekly-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        let h = Self {
            path: path.canonicalize().unwrap(),
        };
        voice_api::new_assistant_in(
            &h.path,
            &h.path.join(".claude"),
            NewAssistantRequest {
                name: "Wren".into(),
                pronouns: "she/her".into(),
                principal: "Robin".into(),
                principal_pronouns: "they/them".into(),
            },
        )
        .unwrap();
        voice_api::agree_consent_in(
            &h.path,
            SlugRequest {
                slug: "wren".into(),
            },
        )
        .unwrap();
        h.setting(Some("Studio"));
        let member = voice_core::member::read_member(&h.dir().join("member.json")).unwrap();
        for _ in 0..count {
            keep::keep(&h.store(), &member, &Filters::compile(&member.filters).unwrap(), &serde_json::to_vec(&json!({"kind":"instruction","area":"scope","situation":"Choose the next classroom activity.","wanted":"Start with a quiet exercise before a group task."})).unwrap(), &utc_stamp(slot())).unwrap();
        }
        h
    }
    fn dir(&self) -> PathBuf {
        self.path.join(".claude/crew/wren")
    }
    fn setting(&self, computer: Option<&str>) {
        let path = self.dir().join("member.json");
        let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        v.as_object_mut().unwrap().remove("weekly_learning");
        if let Some(computer) = computer {
            v["weekly_learning"] = json!({"computer": computer});
        }
        fs::write(path, serde_json::to_vec(&v).unwrap()).unwrap();
    }
    fn store(&self) -> Store {
        Store::open(
            &self.path,
            &voice_core::member::read_member(&self.dir().join("member.json")).unwrap(),
        )
        .unwrap()
    }
    fn lines(&self) -> Vec<ScheduleLine> {
        self.store().schedule_lines().unwrap()
    }
    fn log(&self) -> PathBuf {
        self.path.join(".claude/state/wren/growth/schedule.jsonl")
    }
    fn check(
        &self,
        now: SystemTime,
        wall: LocalWall,
        computer: Option<&str>,
        result: Result<Option<String>, Failure>,
    ) -> (Vec<Ran>, usize) {
        let mut calls = 0;
        let ran = run_due_in(&self.path, now, wall, computer, &mut |slug| {
            assert_eq!(slug, "wren");
            calls += 1;
            result.clone()
        });
        (ran, calls)
    }
    fn draft(&self) -> (Vec<Ran>, usize) {
        self.check(
            slot(),
            wall(1, 9, 30),
            Some("Studio"),
            Ok(Some("prop-2026-03-02-001".into())),
        )
    }
    fn seed(&self, at: SystemTime, outcome: Outcome) {
        self.store()
            .append_schedule_line(&ScheduleLine {
                schema: "voice.weekly-learning/v1".into(),
                at: utc_stamp(at),
                outcome,
                change: None,
                new_cases: Some(19),
                computer: None,
                detail: None,
            })
            .unwrap();
    }
}
impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
#[test]
fn monday_slot_drafts_once_and_records_id() {
    let h = Home::new(20);
    let (ran, calls) = h.draft();
    assert_eq!(calls, 1);
    assert_eq!(ran.len(), 1);
    assert_eq!(ran[0].slug, "wren");
    assert_eq!(ran[0].outcome, Outcome::Drafted);
    let lines = h.lines();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].change.as_deref(), Some("prop-2026-03-02-001"));
    assert_eq!(lines[0].new_cases, Some(20));
}
#[test]
fn before_slot_keeps_last_week_finished_then_runs_at_slot() {
    let h = Home::new(20);
    h.seed(slot() - Duration::from_secs(604800), Outcome::TooFew);
    assert_eq!(
        h.check(
            slot() - Duration::from_secs(60),
            wall(1, 9, 29),
            Some("Studio"),
            Ok(None)
        )
        .1,
        0
    );
    assert_eq!(h.lines().len(), 1);
    assert_eq!(h.draft().1, 1);
    assert_eq!(h.lines().len(), 2);
}
#[test]
fn thursday_catches_up_after_a_missed_slot() {
    let h = Home::new(20);
    assert_eq!(
        h.check(
            slot() + Duration::from_secs(3 * 86400 + 1800),
            wall(4, 10, 0),
            Some("Studio"),
            Ok(None)
        )
        .1,
        1
    );
    assert_eq!(h.lines().len(), 1);
    assert_eq!(h.lines()[0].outcome, Outcome::NothingNew);
}
#[test]
fn second_check_and_reopened_store_do_not_draft_twice() {
    let h = Home::new(20);
    assert_eq!(h.draft().1, 1);
    assert_eq!(h.draft().1, 0);
    assert_eq!(
        h.check(
            slot() + Duration::from_secs(300),
            wall(1, 9, 35),
            Some("Studio"),
            Ok(None)
        )
        .1,
        0
    );
    assert_eq!(h.lines().len(), 1);
}
#[test]
fn other_or_unknown_computer_records_once() {
    for computer in [Some("Attic"), None, Some("studio")] {
        let h = Home::new(20);
        let (ran, calls) = h.check(slot(), wall(1, 9, 30), computer, Ok(None));
        assert_eq!(calls, 0);
        assert_eq!(ran.len(), 1);
        let lines = h.lines();
        assert_eq!(lines[0].outcome, Outcome::OtherComputer);
        assert_eq!(lines[0].computer.as_deref(), Some("Studio"));
        assert_eq!(lines[0].detail.is_some(), computer.is_none());
        h.check(slot(), wall(1, 9, 30), computer, Ok(None));
        assert_eq!(h.lines().len(), 1);
    }
}
#[test]
fn pause_reads_nothing_and_resume_allows_this_week() {
    let h = Home::new(20);
    pause_in(&h.path).unwrap();
    let (ran, calls) = h.draft();
    assert!(ran.is_empty());
    assert_eq!(calls, 0);
    assert!(!h.log().exists());
    // A damaged member file must not be read while paused.
    let path = h.dir().join("member.json");
    let saved = fs::read(&path).unwrap();
    fs::write(&path, b"broken").unwrap();
    assert!(h.draft().0.is_empty());
    assert!(!h.log().exists());
    fs::write(path, saved).unwrap();
    resume_in(&h.path).unwrap();
    assert_eq!(h.draft().1, 1);
}
#[test]
fn nineteen_new_cases_records_too_few() {
    let h = Home::new(19);
    let (ran, calls) = h.draft();
    assert_eq!(calls, 0);
    assert_eq!(ran.len(), 1);
    assert_eq!(h.lines()[0].outcome, Outcome::TooFew);
    assert_eq!(h.lines()[0].new_cases, Some(19));
}
#[test]
fn latest_case_status_is_counted() {
    let h = Home::new(20);
    let store = h.store();
    let mut case = store.cases().unwrap().iter().next().unwrap().clone();
    case.status = Status::Active;
    store.append_case(&case).unwrap();
    assert_eq!(h.draft().1, 0);
    assert_eq!(h.lines()[0].new_cases, Some(19));
}
#[test]
fn waiting_change_prevents_drafting() {
    let h = Home::new(20);
    let base = fs::read_to_string(h.dir().join("decisions.md")).unwrap();
    let p = Proposal {
        schema: PROPOSAL_V1.into(),
        id: "prop-2026-03-02-001".into(),
        persona: "wren".into(),
        persona_kind: PersonaKind::Person,
        created: utc_stamp(slot()),
        base: version(base.as_bytes()),
        summary: "Start with a small exercise.".into(),
        changes: vec![Change {
            file: "decisions.md".into(),
            diff: diff::unified(
                "decisions.md",
                &base,
                &format!("{base}\nTry a quiet exercise.\n"),
            )
            .unwrap(),
            why: "Leave room to adjust.".into(),
        }],
        cases: h
            .store()
            .cases()
            .unwrap()
            .iter()
            .map(|c| c.id.clone())
            .collect(),
    };
    h.store().save_proposal(&p).unwrap();
    let (ran, calls) = h.draft();
    assert_eq!(calls, 0);
    assert_eq!(ran.len(), 1);
    assert_eq!(h.lines()[0].outcome, Outcome::Waiting);
    assert_eq!(h.lines()[0].change.as_deref(), Some(p.id.as_str()));
}
#[test]
fn no_setting_is_silent() {
    let h = Home::new(20);
    h.setting(None);
    assert!(h.draft().0.is_empty());
    assert!(!h.log().exists());
}
#[test]
fn failures_wait_an_hour_and_stop_after_three() {
    let h = Home::new(20);
    let fail = || {
        Err(Failure {
            message: "The draft could not be saved.".into(),
        })
    };
    assert_eq!(h.check(slot(), wall(1, 9, 30), Some("Studio"), fail()).1, 1);
    assert_eq!(h.lines().len(), 1);
    assert_eq!(
        h.lines()[0].detail.as_deref(),
        Some("The draft could not be saved.")
    );
    assert_eq!(
        h.check(
            slot() + Duration::from_secs(1800),
            wall(1, 10, 0),
            Some("Studio"),
            fail()
        )
        .1,
        0
    );
    assert_eq!(
        h.check(
            slot() + Duration::from_secs(3660),
            wall(1, 10, 31),
            Some("Studio"),
            fail()
        )
        .1,
        1
    );
    assert_eq!(
        h.check(
            slot() + Duration::from_secs(7320),
            wall(1, 11, 32),
            Some("Studio"),
            fail()
        )
        .1,
        1
    );
    assert_eq!(
        h.check(
            slot() + Duration::from_secs(14400),
            wall(1, 13, 30),
            Some("Studio"),
            fail()
        )
        .1,
        0
    );
    assert_eq!(h.lines().len(), 3);
}
#[test]
fn invalid_computer_name_records_a_failure() {
    let h = Home::new(20);
    h.setting(Some("bad@name"));
    let (ran, calls) = h.draft();
    assert_eq!(calls, 0);
    assert_eq!(ran.len(), 1);
    assert_eq!(h.lines()[0].outcome, Outcome::Failed);
    assert!(h.lines()[0].detail.as_ref().unwrap().ends_with('.'));
    assert!(h.lines()[0].computer.is_none());
}
#[test]
fn pause_file_permissions_and_unsafe_entries() {
    let h = Home::new(0);
    let dir = h.path.join(".claude/voice");
    let path = dir.join("weekly-learning-paused");
    assert!(!paused_in(&h.path));
    pause_in(&h.path).unwrap();
    pause_in(&h.path).unwrap();
    assert!(paused_in(&h.path));
    assert_eq!(
        fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    resume_in(&h.path).unwrap();
    resume_in(&h.path).unwrap();
    assert!(!path.exists());
    let target = h.path.join("target");
    fs::write(&target, b"unchanged").unwrap();
    symlink(&target, &path).unwrap();
    assert!(paused_in(&h.path));
    assert!(pause_in(&h.path).is_err());
    assert_eq!(fs::read(&target).unwrap(), b"unchanged");
    resume_in(&h.path).unwrap();
    assert!(target.exists());
    fs::create_dir(&path).unwrap();
    assert!(paused_in(&h.path));
    assert!(pause_in(&h.path).is_err());
}
#[test]
fn pause_refuses_linked_or_nonfolder_parent() {
    for link in [false, true] {
        let h = Home::new(0);
        let dir = h.path.join(".claude/voice");
        if link {
            symlink(&h.path, &dir).unwrap();
        } else {
            fs::write(&dir, b"unchanged").unwrap();
        }
        assert!(pause_in(&h.path).is_err());
        assert!(!h.path.join("weekly-learning-paused").exists());
    }
}
#[test]
fn damaged_or_linked_log_is_untouched() {
    for linked in [false, true] {
        let h = Home::new(20);
        let bytes = b"{\"unexpected\":true}\n";
        if linked {
            let target = h.path.join("log");
            fs::write(&target, bytes).unwrap();
            symlink(target, h.log()).unwrap();
        } else {
            write_private_at(&h.path, "wren", Some("growth"), "schedule.jsonl", bytes).unwrap();
        }
        assert!(h.draft().0.is_empty());
        assert_eq!(h.draft().1, 0);
        assert_eq!(fs::read(h.log()).unwrap(), bytes);
    }
}
#[test]
fn unreadable_cases_or_decisions_records_failed() {
    for cases in [false, true] {
        let h = Home::new(20);
        if cases {
            write_private_at(&h.path, "wren", Some("growth"), "cases.jsonl", b"broken\n").unwrap();
        } else {
            fs::remove_file(h.dir().join("decisions.md")).unwrap();
        }
        let (ran, calls) = h.draft();
        assert_eq!(calls, 0);
        assert_eq!(ran.len(), 1);
        assert_eq!(h.lines()[0].outcome, Outcome::Failed);
        assert!(h.lines()[0].detail.is_some());
    }
}

#[test]
fn interleaved_checks_cannot_draft_twice() {
    let h = Home::new(20);
    let mut calls = 0;
    let ran = run_due_in(&h.path, slot(), wall(1, 9, 30), Some("Studio"), &mut |_| {
        calls += 1;
        let nested = run_due_in(&h.path, slot(), wall(1, 9, 30), Some("Studio"), &mut |_| {
            calls += 1;
            Ok(None)
        });
        assert!(nested.is_empty());
        Ok(None)
    });
    assert_eq!(calls, 1);
    assert_eq!(ran.len(), 1);
    assert_eq!(h.lines().len(), 1);
}

#[test]
fn resume_refuses_linked_parent_folders() {
    for parent in [".claude", ".claude/voice"] {
        let h = Home::new(0);
        let outside = h.path.join("outside");
        fs::create_dir(&outside).unwrap();
        let target = if parent == ".claude" {
            fs::create_dir(outside.join("voice")).unwrap();
            outside.join("voice/weekly-learning-paused")
        } else {
            outside.join("weekly-learning-paused")
        };
        fs::write(&target, b"unchanged").unwrap();
        let path = h.path.join(parent);
        if path.exists() {
            fs::remove_dir_all(&path).unwrap();
        }
        symlink(&outside, path).unwrap();
        assert!(resume_in(&h.path).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"unchanged");
    }
}
