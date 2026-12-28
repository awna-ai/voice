//! Weekly checks use isolated assistants, a fixed clock and an injected drafter.
use serde_json::json;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use voice_api::{dto::*, save::UnattendedSave, weekly::*};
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
        h.month("2026-03");
        let member = voice_core::member::read_member(&h.dir().join("member.json")).unwrap();
        for _ in 0..count {
            keep::keep(&h.store(), &member, &Filters::compile(&member.filters).unwrap(), &serde_json::to_vec(&json!({"kind":"instruction","area":"scope","situation":"Choose the next classroom activity.","wanted":"Start with a quiet exercise before a group task."})).unwrap(), &utc_stamp(slot())).unwrap();
        }
        h
    }
    fn month_path(&self) -> PathBuf {
        self.path
            .join(".claude/state/wren/growth/backtest-month.json")
    }
    fn month(&self, month: &str) {
        write_private_at(
            &self.path,
            "wren",
            Some("growth"),
            "backtest-month.json",
            &serde_json::to_vec(&json!({"schema":"voice.weekly-backtest/v1","month":month}))
                .unwrap(),
        )
        .unwrap();
    }
    fn fresh(count: usize) -> Self {
        let h = Self::new(count);
        fs::remove_file(h.month_path()).unwrap();
        h
    }
    fn monthly(&self, result: Result<Option<String>, Failure>) -> usize {
        let mut calls = 0;
        run_due_in(
            &self.path,
            slot(),
            wall(1, 9, 30),
            Some("Studio"),
            &mut |_| panic!("unexpected draft"),
            &mut |slug| {
                assert_eq!(slug, "wren");
                calls += 1;
                // The record must already be durable when the backtest starts.
                let value: serde_json::Value =
                    serde_json::from_slice(&fs::read(self.month_path()).unwrap()).unwrap();
                assert_eq!(value["month"], "2026-03");
                result.clone()
            },
            &mut |_| Ok(None),
        );
        calls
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
        let ran = run_due_in(
            &self.path,
            now,
            wall,
            computer,
            &mut |slug| {
                assert_eq!(slug, "wren");
                calls += 1;
                result.clone()
            },
            &mut |_| panic!("unexpected backtest"),
            &mut |_| Ok(None),
        );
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
                week: utc_stamp(at),
                outcome,
                change: None,
                new_cases: Some(19),
                computer: None,
                detail: None,
                practice: None,
                practice_round: None,
                practice_detail: None,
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
    let ran = run_due_in(
        &h.path,
        slot(),
        wall(1, 9, 30),
        Some("Studio"),
        &mut |_| {
            calls += 1;
            let nested = run_due_in(
                &h.path,
                slot(),
                wall(1, 9, 30),
                Some("Studio"),
                &mut |_| {
                    calls += 1;
                    Ok(None)
                },
                &mut |_| panic!("unexpected backtest"),
                &mut |_| Ok(None),
            );
            assert!(nested.is_empty());
            Ok(None)
        },
        &mut |_| panic!("unexpected backtest"),
        &mut |_| Ok(None),
    );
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

// A second assistant sorts after Wren, so the first assistant can pause or fail first.
fn add_second(h: &Home) -> Store {
    voice_api::new_assistant_in(
        &h.path,
        &h.path.join(".claude"),
        NewAssistantRequest {
            name: "Yarrow".into(),
            pronouns: "she/her".into(),
            principal: "Robin".into(),
            principal_pronouns: "they/them".into(),
        },
    )
    .unwrap();
    voice_api::agree_consent_in(
        &h.path,
        SlugRequest {
            slug: "yarrow".into(),
        },
    )
    .unwrap();
    let path = h.path.join(".claude/crew/yarrow/member.json");
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    value["weekly_learning"] = json!({"computer": "Studio"});
    fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    let member = voice_core::member::read_member(&path).unwrap();
    let store = Store::open(&h.path, &member).unwrap();
    write_private_at(
        &h.path,
        "yarrow",
        Some("growth"),
        "backtest-month.json",
        br#"{"schema":"voice.weekly-backtest/v1","month":"2026-03"}"#,
    )
    .unwrap();
    for _ in 0..20 {
        keep::keep(&store, &member, &Filters::compile(&member.filters).unwrap(), &serde_json::to_vec(&json!({"kind":"instruction","area":"scope","situation":"Choose the next classroom activity.","wanted":"Start with a quiet exercise before a group task."})).unwrap(), &utc_stamp(slot())).unwrap();
    }
    store
}
#[test]
fn damaged_first_log_does_not_stop_second_assistant() {
    let h = Home::new(20);
    let second = add_second(&h);
    write_private_at(
        &h.path,
        "wren",
        Some("growth"),
        "schedule.jsonl",
        b"broken\n",
    )
    .unwrap();
    let mut calls = 0;
    let ran = run_due_in(
        &h.path,
        slot(),
        wall(1, 9, 30),
        Some("Studio"),
        &mut |slug| {
            assert_eq!(slug, "yarrow");
            calls += 1;
            Ok(None)
        },
        &mut |_| panic!("unexpected backtest"),
        &mut |_| Ok(None),
    );
    assert_eq!(calls, 1);
    assert_eq!(ran.len(), 1);
    assert_eq!(ran[0].slug, "yarrow");
    assert_eq!(second.schedule_lines().unwrap().len(), 1);
    assert_eq!(fs::read(h.log()).unwrap(), b"broken\n");
}
#[test]
fn pause_between_assistants_stops_the_second() {
    let h = Home::new(20);
    let second = add_second(&h);
    let mut calls = 0;
    let ran = run_due_in(
        &h.path,
        slot(),
        wall(1, 9, 30),
        Some("Studio"),
        &mut |_| {
            calls += 1;
            pause_in(&h.path).unwrap();
            Ok(None)
        },
        &mut |_| panic!("unexpected backtest"),
        &mut |_| Ok(None),
    );
    assert_eq!(calls, 1);
    assert_eq!(ran.len(), 1);
    assert_eq!(h.lines().len(), 1);
    assert!(second.schedule_lines().unwrap().is_empty());
}
#[test]
fn unsaved_log_holds_drafting_for_the_rest_of_the_week() {
    let h = Home::new(20);
    // Only this test uses this slug; the process-wide unsaved map cannot share its key.
    let slug = "unsaved-wren";
    let old_dir = h.dir();
    let dir = h.path.join(".claude/crew").join(slug);
    fs::rename(&old_dir, &dir).unwrap();
    let path = dir.join("member.json");
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    value["slug"] = json!(slug);
    fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    fs::rename(
        h.path.join(".claude/state/wren"),
        h.path.join(".claude/state").join(slug),
    )
    .unwrap();
    let log = h
        .path
        .join(".claude/state")
        .join(slug)
        .join("growth/schedule.jsonl");
    let mut calls = 0;
    let mut observed = vec![];
    let mut held_line = None;
    for (minutes, weekday, hour, minute) in [
        (0, 1, 9, 30),
        (5, 1, 9, 35),
        (61, 1, 10, 31),
        (3 * 24 * 60, 4, 9, 30),
        (7 * 24 * 60, 1, 9, 30),
    ] {
        // Restore a readable empty log before each check; otherwise read failure alone blocks retries.
        if log.is_dir() {
            fs::remove_dir(&log).unwrap();
        }
        write_private_at(&h.path, slug, Some("growth"), "schedule.jsonl", b"").unwrap();
        run_due_in(
            &h.path,
            slot() + Duration::from_secs(minutes * 60),
            wall(weekday, hour, minute),
            Some("Studio"),
            &mut |called| {
                assert_eq!(called, slug);
                calls += 1;
                if minutes < 7 * 24 * 60 {
                    fs::remove_file(&log).unwrap();
                    fs::create_dir(&log).unwrap();
                }
                Ok(None)
            },
            &mut |_| panic!("unexpected backtest"),
            &mut |_| Ok(None),
        );
        observed.push(calls);
        if minutes == 5 {
            let member = voice_core::member::read_member(&path).unwrap();
            let lines = Store::open(&h.path, &member)
                .unwrap()
                .schedule_lines()
                .unwrap();
            assert_eq!(lines.len(), 1);
            held_line = Some(lines[0].clone());
        }
    }
    assert_eq!(observed, vec![1, 1, 1, 1, 2], "drafter calls across checks");
    let held = held_line.unwrap();
    assert_eq!(held.outcome, Outcome::Failed);
    assert_eq!(
        held.detail.as_deref(),
        Some(
            "Voice couldn't save this assistant's weekly learning log, so it won't draft again this week."
        )
    );
    let member = voice_core::member::read_member(&path).unwrap();
    let lines = Store::open(&h.path, &member)
        .unwrap()
        .schedule_lines()
        .unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].outcome, Outcome::NothingNew);
    assert_eq!(
        lines[0].week,
        utc_stamp(slot() + Duration::from_secs(7 * 86400))
    );

    let h = Home::new(20);
    let slug = "unsaved-sunday-wren";
    let dir = h.path.join(".claude/crew").join(slug);
    fs::rename(h.dir(), &dir).unwrap();
    let path = dir.join("member.json");
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    value["slug"] = json!(slug);
    fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    fs::rename(
        h.path.join(".claude/state/wren"),
        h.path.join(".claude/state").join(slug),
    )
    .unwrap();
    let log = h
        .path
        .join(".claude/state")
        .join(slug)
        .join("growth/schedule.jsonl");
    let mut calls = 0;
    for (hours, local_wall) in [(6 * 24 + 14, wall(0, 23, 30)), (7 * 24, wall(1, 9, 30))] {
        if log.is_dir() {
            fs::remove_dir(&log).unwrap();
        }
        write_private_at(&h.path, slug, Some("growth"), "schedule.jsonl", b"").unwrap();
        run_due_in(
            &h.path,
            slot() + Duration::from_secs(hours * 3600),
            local_wall,
            Some("Studio"),
            &mut |called| {
                assert_eq!(called, slug);
                calls += 1;
                if hours < 7 * 24 {
                    fs::remove_file(&log).unwrap();
                    fs::create_dir(&log).unwrap();
                }
                Ok(None)
            },
            &mut |_| panic!("unexpected backtest"),
            &mut |_| Ok(None),
        );
        assert_eq!(calls, if hours < 7 * 24 { 1 } else { 2 });
    }
    let member = voice_core::member::read_member(&path).unwrap();
    let lines = Store::open(&h.path, &member)
        .unwrap()
        .schedule_lines()
        .unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].outcome, Outcome::NothingNew);
    assert_eq!(
        lines[0].week,
        utc_stamp(slot() + Duration::from_secs(7 * 86400))
    );
}

// These proposals and answers are fictional, and need no model process.
impl Home {
    fn approved_change(&self, choice: Option<voice_grow::waiting::Choice>) -> String {
        let store = self.store();
        let base = fs::read_to_string(self.dir().join("decisions.md")).unwrap();
        let proposal = Proposal {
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
            cases: store
                .cases()
                .unwrap()
                .iter()
                .map(|c| c.id.clone())
                .collect(),
        };
        store.save_proposal(&proposal).unwrap();
        voice_grow::waiting::draft_locked(&store, &proposal).unwrap();
        if let Some(answer) = choice {
            let path = self
                .path
                .join(".claude/state/wren/growth")
                .join(voice_grow::waiting::FILE);
            let mut file: voice_grow::waiting::WaitingChange =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            file.answers.push(voice_grow::waiting::Answer {
                answer,
                via: voice_grow::waiting::Via::Command,
                at: utc_stamp(slot()),
                note: None,
            });
            fs::write(path, serde_json::to_vec(&file).unwrap()).unwrap();
        }
        proposal.id
    }
}
fn applied(kept: bool) -> RefreshApplied {
    RefreshApplied {
        kept,
        reason: "The answers were tested.".into(),
        spend: Spend {
            usage: None,
            spent_usd: 0.0,
            daily_cap_usd: 0.0,
        },
    }
}
#[test]
fn approved_tick_settles_external_answer_and_reports_apply_then_save() {
    use voice_grow::waiting::Choice;
    for (kept, save_result, expected) in [
        (
            true,
            Ok(UnattendedSave::Saved(Said {
                message: "Saved.".into(),
            })),
            AfterApply::Saved,
        ),
        (true, Ok(UnattendedSave::NotSetUp), AfterApply::NoSave),
        (
            true,
            Ok(UnattendedSave::LeftForSavePage),
            AfterApply::LeftForSavePage,
        ),
        (
            true,
            Err(Failure {
                message: "Could not save.".into(),
            }),
            AfterApply::SaveFailed,
        ),
        (false, Ok(UnattendedSave::NotSetUp), AfterApply::Reverted),
    ] {
        let h = Home::new(1);
        let id = h.approved_change(Some(Choice::Approve));
        let calls = std::cell::RefCell::new(vec![]);
        let ran = apply_approved_in(
            &h.path,
            slot(),
            Some("Studio"),
            &mut |slug, change| {
                assert_eq!((slug, change), ("wren", id.as_str()));
                assert!(
                    voice_grow::refresh::waiting(&h.store(), &h.dir())
                        .unwrap()
                        .unwrap()
                        .1
                );
                calls.borrow_mut().push("apply");
                Ok(applied(kept))
            },
            &mut |slug| {
                assert_eq!(slug, "wren");
                calls.borrow_mut().push("save");
                save_result.clone()
            },
        );
        assert_eq!(
            *calls.borrow(),
            if kept {
                vec!["apply", "save"]
            } else {
                vec!["apply"]
            }
        );
        assert_eq!(ran.len(), 1);
        assert_eq!(
            (&ran[0].slug, &ran[0].change, ran[0].after),
            (&"wren".to_string(), &id, expected)
        );
        assert!(h.lines().is_empty());
        // The run lock is released before drafting takes its turn.
        assert_eq!(h.draft().0.len(), 1);
    }
}
#[test]
fn existing_repo_save_left_for_the_save_page_says_so_once() {
    if std::env::var_os("VOICE_TEST_SAVE_PAGE_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "existing_repo_save_left_for_the_save_page_says_so_once",
                "--nocapture",
                "--test-threads=2",
            ])
            .env("VOICE_TEST_SAVE_PAGE_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(
            stderr
                .matches(
                    "Voice kept an approved change. Open the assistant's Save page to save it."
                )
                .count(),
            1
        );
        return;
    }
    let h = Home::new(1);
    let id = h.approved_change(Some(voice_grow::waiting::Choice::Approve));
    let mut saves = 0;
    let ran = apply_approved_in(
        &h.path,
        slot(),
        Some("Studio"),
        &mut |_, change| {
            assert_eq!(change, id.as_str());
            Ok(applied(true))
        },
        &mut |_| {
            saves += 1;
            Ok(UnattendedSave::LeftForSavePage)
        },
    );
    assert_eq!(saves, 1);
    assert_eq!(ran.len(), 1);
    assert_eq!(ran[0].after, AfterApply::LeftForSavePage);
}
#[test]
fn failed_apply_retries_after_one_hour_and_preserves_approval() {
    if std::env::var_os("VOICE_TEST_FAILED_APPLY_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "failed_apply_retries_after_one_hour_and_preserves_approval",
                "--nocapture",
                "--test-threads=2",
            ])
            .env("VOICE_TEST_FAILED_APPLY_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(stderr.matches("so it will try again in an hour").count(), 2);
        assert_eq!(stderr.matches("Voice couldn't test an approved change after three tries, so it stopped trying. Open the assistant's Review page to test it.").count(), 1);
        return;
    }
    let h = Home::new(1);
    let id = h.approved_change(Some(voice_grow::waiting::Choice::Approve));
    let mut calls = 0;
    for (minutes, expected_calls) in [(0, 1), (10, 1), (61, 2), (122, 3), (183, 3)] {
        let ran = apply_approved_in(
            &h.path,
            slot() + Duration::from_secs(minutes * 60),
            Some("Studio"),
            &mut |_, _| {
                calls += 1;
                Err(Failure {
                    message: "Could not test.".into(),
                })
            },
            &mut |_| panic!("A failed apply must not save."),
        );
        assert_eq!(calls, expected_calls);
        assert_eq!(ran.len(), usize::from(matches!(minutes, 0 | 61 | 122)));
        if let Some(result) = ran.first() {
            assert_eq!(result.after, AfterApply::Failed);
        }
        let (proposal, approved) = voice_grow::refresh::waiting(&h.store(), &h.dir())
            .unwrap()
            .unwrap();
        assert_eq!(proposal.id, id);
        assert!(approved);
    }
}
#[test]
fn failed_apply_with_unreadable_waiting_file_preserves_backoff() {
    if std::env::var_os("VOICE_TEST_UNREADABLE_APPLY_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "failed_apply_with_unreadable_waiting_file_preserves_backoff",
                "--nocapture",
                "--test-threads=2",
            ])
            .env("VOICE_TEST_UNREADABLE_APPLY_CHILD", "1")
            .output()
            .unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{stderr}");
        assert_eq!(
            stderr
                .matches("Voice couldn't test an approved change, so it will try again in an hour.")
                .count(),
            1
        );
        assert!(!stderr.contains("Voice tested an approved change but couldn't finish it. Open the assistant's Review page to check it."));
        return;
    }
    let h = Home::new(1);
    let id = h.approved_change(Some(voice_grow::waiting::Choice::Approve));
    let path = h
        .path
        .join(".claude/state/wren/growth")
        .join(format!("{id}.json"));
    let mut calls = 0;
    let mut reread_failed = false;
    for (minutes, expected_calls) in [(0, 1), (10, 1), (61, 2)] {
        let saved = fs::read(&path).unwrap();
        let ran = apply_approved_in(
            &h.path,
            slot() + Duration::from_secs(minutes * 60),
            Some("Studio"),
            &mut |_, _| {
                calls += 1;
                if calls == 1 {
                    fs::write(&path, b"invalid waiting file").unwrap();
                    reread_failed = voice_grow::refresh::waiting(&h.store(), &h.dir()).is_err();
                    Err(Failure {
                        message: "Could not test.".into(),
                    })
                } else {
                    Ok(applied(false))
                }
            },
            &mut |_| panic!("A failed or reverted apply must not save."),
        );
        fs::write(&path, saved).unwrap();
        assert!(reread_failed);
        assert_eq!(calls, expected_calls, "tick at +{minutes} minutes");
        assert_eq!(ran.len(), usize::from(minutes != 10));
        if let Some(result) = ran.first() {
            assert_eq!(
                result.after,
                if minutes == 0 {
                    AfterApply::Failed
                } else {
                    AfterApply::Reverted
                }
            );
        }
    }
}
#[test]
fn approved_tick_requires_this_computer_an_approval_and_the_run_lock() {
    use std::os::fd::AsRawFd;
    use voice_grow::waiting::Choice;
    for scenario in [
        "paused", "unset", "other", "unknown", "invalid", "waiting", "declined", "locked",
    ] {
        let h = Home::new(1);
        h.approved_change(match scenario {
            "waiting" => None,
            "declined" => Some(Choice::Decline),
            _ => Some(Choice::Approve),
        });
        match scenario {
            "paused" => pause_in(&h.path).unwrap(),
            "unset" => h.setting(None),
            "invalid" => h.setting(Some("bad@name")),
            _ => (),
        }
        let computer = match scenario {
            "unknown" => None,
            "other" => Some("Attic"),
            "invalid" => Some("bad@name"),
            _ => Some("Studio"),
        };
        let lock = if scenario == "locked" {
            fs::create_dir_all(h.path.join(".claude/voice")).unwrap();
            let file = fs::File::open(h.path.join(".claude/voice")).unwrap();
            // SAFETY: the descriptor remains live through the tick.
            assert_eq!(
                unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
                0
            );
            Some(file)
        } else {
            None
        };
        assert!(
            apply_approved_in(
                &h.path,
                slot(),
                computer,
                &mut |_, _| panic!("Unexpected apply: {scenario}"),
                &mut |_| panic!("Unexpected save: {scenario}")
            )
            .is_empty()
        );
        drop(lock);
        assert!(h.lines().is_empty());
    }
}

#[test]
fn panicking_apply_counts_toward_the_retry_cap_and_returns_normally() {
    let h = Home::new(1);
    h.approved_change(Some(voice_grow::waiting::Choice::Approve));
    let mut calls = 0;
    for (minutes, expected_calls) in [(0, 1), (10, 1), (61, 2), (122, 3), (183, 3)] {
        let ran = apply_approved_in(
            &h.path,
            slot() + Duration::from_secs(minutes * 60),
            Some("Studio"),
            &mut |_, _| {
                calls += 1;
                panic!("The injected apply failed.");
            },
            &mut |_| panic!("A panicking apply must not save."),
        );
        assert_eq!(calls, expected_calls);
        assert_eq!(ran.len(), usize::from(matches!(minutes, 0 | 61 | 122)));
        if let Some(result) = ran.first() {
            assert_eq!(result.after, AfterApply::Failed);
        }
    }
}

#[test]
fn measured_change_is_not_retried_when_finishing_fails() {
    // Run the same test in isolation to check the public log without changing global stderr.
    if std::env::var_os("VOICE_TEST_MEASURED_APPLY_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "measured_change_is_not_retried_when_finishing_fails",
                "--nocapture",
                "--test-threads=2",
            ])
            .env("VOICE_TEST_MEASURED_APPLY_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(stderr.matches("Voice tested an approved change but couldn't finish it. Open the assistant's Review page to check it.").count(), 1);
        assert!(!stderr.contains("try again in an hour"));
        return;
    }
    let h = Home::new(1);
    let id = h.approved_change(Some(voice_grow::waiting::Choice::Approve));
    let mut calls = 0;
    for minutes in [0, 61] {
        let ran = apply_approved_in(
            &h.path,
            slot() + Duration::from_secs(minutes * 60),
            Some("Studio"),
            &mut |_, change| {
                calls += 1;
                let store = h.store();
                let approval = store.approvals().unwrap().pop().unwrap();
                let proposal = store.proposal(change).unwrap().unwrap();
                store
                    .save_measurement(&Measurement {
                        schema: MEASUREMENT_V1.into(),
                        id: "meas-2026-03-02-001".into(),
                        proposal: change.into(),
                        approval: approval.id,
                        at: utc_stamp(slot()),
                        base: proposal.base,
                        candidate: "measured-candidate".into(),
                        results: vec![CaseResult {
                            case: proposal.cases[0].clone(),
                            new: true,
                            before: Grade::Pass,
                            after: Grade::Pass,
                        }],
                        outcome: KeepOrRevert::Keep,
                        reason: "The answers passed.".into(),
                    })
                    .unwrap();
                Err(Failure {
                    message: "Could not finish.".into(),
                })
            },
            &mut |_| panic!("An unfinished apply must not save."),
        );
        assert_eq!(calls, 1);
        if minutes == 0 {
            assert_eq!(ran.len(), 1);
            assert_eq!(ran[0].change, id);
            assert_eq!(ran[0].after, AfterApply::Failed);
        } else {
            assert!(ran.is_empty());
        }
        assert!(
            voice_grow::refresh::waiting(&h.store(), &h.dir())
                .unwrap()
                .is_none()
        );
    }
}

#[test]
fn monthly_fresh_backtests_once_and_records_change_and_count() {
    let h = Home::fresh(20);
    assert_eq!(h.monthly(Ok(Some("prop-2026-03-02-001".into()))), 1);
    let line = &h.lines()[0];
    assert_eq!(line.outcome, Outcome::Backtested);
    assert_eq!(line.change.as_deref(), Some("prop-2026-03-02-001"));
    assert_eq!(line.new_cases, Some(20));
    assert_eq!(h.monthly(Ok(None)), 0);
}
#[test]
fn monthly_nothing_and_fewer_than_twenty_still_backtest() {
    for count in [0, 19, 20] {
        let h = Home::fresh(count);
        assert_eq!(h.monthly(Ok(None)), 1);
        assert_eq!(h.lines()[0].outcome, Outcome::BacktestedNothing);
        assert!(h.lines()[0].change.is_none());
    }
}
#[test]
fn monthly_waiting_or_approved_change_leaves_month_missing() {
    for choice in [None, Some(voice_grow::waiting::Choice::Approve)] {
        let h = Home::fresh(20);
        let id = h.approved_change(choice);
        assert_eq!(h.monthly(Ok(None)), 0);
        assert_eq!(h.lines()[0].outcome, Outcome::Waiting);
        assert_eq!(h.lines()[0].change.as_deref(), Some(id.as_str()));
        assert!(!h.month_path().exists());
    }
}
#[test]
fn unsaved_log_holds_backtesting_and_drafting_for_the_rest_of_the_week() {
    let h = Home::fresh(20);
    // Only this test uses this slug; the process-wide unsaved map cannot share its key.
    let slug = "unsaved-backtest-wren";
    let dir = h.path.join(".claude/crew").join(slug);
    fs::rename(h.dir(), &dir).unwrap();
    let path = dir.join("member.json");
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    value["slug"] = json!(slug);
    fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    fs::rename(
        h.path.join(".claude/state/wren"),
        h.path.join(".claude/state").join(slug),
    )
    .unwrap();
    let log = h
        .path
        .join(".claude/state")
        .join(slug)
        .join("growth/schedule.jsonl");
    write_private_at(&h.path, slug, Some("growth"), "schedule.jsonl", b"").unwrap();
    let mut calls = 0;
    let ran = run_due_in(
        &h.path,
        slot(),
        wall(1, 9, 30),
        Some("Studio"),
        &mut |_| panic!("unexpected draft"),
        &mut |called| {
            assert_eq!(called, slug);
            calls += 1;
            fs::remove_file(&log).unwrap();
            fs::create_dir(&log).unwrap();
            Ok(None)
        },
        &mut |_| Ok(None),
    );
    assert_eq!(calls, 1);
    assert!(ran.is_empty());
    // Restore a readable empty log so read failure alone cannot block the next check.
    fs::remove_dir(&log).unwrap();
    write_private_at(&h.path, slug, Some("growth"), "schedule.jsonl", b"").unwrap();
    let ran = run_due_in(
        &h.path,
        slot() + Duration::from_secs(5 * 60),
        wall(1, 9, 35),
        Some("Studio"),
        &mut |_| panic!("draft ran after an unsaved backtest"),
        &mut |_| panic!("backtest ran after an unsaved backtest"),
        &mut |_| Ok(None),
    );
    assert_eq!(ran.len(), 1);
    assert_eq!(ran[0].outcome, Outcome::Failed);
    let member = voice_core::member::read_member(&path).unwrap();
    let lines = Store::open(&h.path, &member)
        .unwrap()
        .schedule_lines()
        .unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].outcome, Outcome::Failed);
    assert_eq!(
        lines[0].detail.as_deref(),
        Some(
            "Voice couldn't save this assistant's weekly learning log, so it won't draft again this week."
        )
    );
}
#[test]
fn monthly_error_records_month_then_retry_proposes() {
    let h = Home::fresh(20);
    assert_eq!(
        h.monthly(Err(Failure {
            message: "The backtest stopped.".into()
        })),
        1
    );
    assert_eq!(h.lines()[0].outcome, Outcome::Failed);
    assert_eq!(
        h.lines()[0].detail.as_deref(),
        Some("The backtest stopped.")
    );
    assert_eq!(
        h.check(
            slot() + Duration::from_secs(3600),
            wall(1, 10, 30),
            Some("Studio"),
            Ok(None)
        )
        .1,
        1
    );
    assert_eq!(h.lines()[1].outcome, Outcome::NothingNew);
}
#[test]
fn monthly_previous_month_backtests_current_month_proposes() {
    let h = Home::new(20);
    h.month("2026-02");
    assert_eq!(h.monthly(Ok(None)), 1);
    let h = Home::new(20);
    assert_eq!(h.draft().1, 1);
}
#[test]
fn monthly_unsafe_records_are_never_overwritten() {
    for kind in ["link", "mode", "oversized", "damaged", "directory"] {
        let h = Home::new(20);
        let path = h.month_path();
        match kind {
            "link" => {
                let record = fs::read(&path).unwrap();
                fs::remove_file(&path).unwrap();
                let target = h.path.join("outside-month");
                fs::write(&target, record).unwrap();
                fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
                symlink(target, &path).unwrap();
            }
            "mode" => fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap(),
            "oversized" => {
                let mut record = fs::read(&path).unwrap();
                record.resize(4097, b' ');
                fs::write(&path, record).unwrap();
            }
            "damaged" => fs::write(&path, b"broken").unwrap(),
            "directory" => {
                fs::remove_file(&path).unwrap();
                fs::create_dir(&path).unwrap();
            }
            _ => unreachable!(),
        }
        let before = fs::read(&path).ok();
        assert_eq!(h.monthly(Ok(None)), 0);
        assert_eq!(h.lines()[0].outcome, Outcome::Failed);
        assert_eq!(
            h.lines()[0].detail.as_deref(),
            Some(
                "Voice couldn't read the assistant's monthly backtest record, so it didn't backtest or draft this time."
            )
        );
        assert_eq!(fs::read(&path).ok(), before);
        assert_eq!(
            fs::symlink_metadata(&path)
                .unwrap()
                .file_type()
                .is_symlink(),
            kind == "link"
        );
    }
}
#[test]
fn monthly_record_write_failure_calls_neither_closure() {
    let h = Home::fresh(20);
    write_private_at(&h.path, "wren", Some("growth"), "schedule.jsonl", b"").unwrap();
    let folder = h.month_path().parent().unwrap().to_path_buf();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
    let calls = h.monthly(Ok(None));
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(calls, 0);
    // The log also uses atomic replacement in the read-only folder.
    assert!(h.lines().is_empty());
    assert!(!h.month_path().exists());
}
#[test]
fn monthly_uses_utc_even_when_local_wall_is_in_the_next_month() {
    // 2026-03-31 23:59 UTC, with a local clock already on Wednesday in April.
    let now = UNIX_EPOCH + Duration::from_secs(1_775_001_540);
    assert_eq!(utc_stamp(now), "2026-03-31T23:59:00Z");
    let h = Home::new(20);
    let mut calls = 0;
    run_due_in(
        &h.path,
        now,
        wall(3, 1, 59),
        Some("Studio"),
        &mut |_| {
            calls += 1;
            Ok(None)
        },
        &mut |_| panic!("April backtest ran in March"),
        &mut |_| Ok(None),
    );
    assert_eq!(calls, 1);
    let value: serde_json::Value =
        serde_json::from_slice(&fs::read(h.month_path()).unwrap()).unwrap();
    assert_eq!(value["month"], "2026-03");
    let h = Home::fresh(0);
    run_due_in(
        &h.path,
        now,
        wall(3, 1, 59),
        Some("Studio"),
        &mut |_| panic!("unexpected draft"),
        &mut |_| Ok(None),
        &mut |_| Ok(None),
    );
    let value: serde_json::Value =
        serde_json::from_slice(&fs::read(h.month_path()).unwrap()).unwrap();
    assert_eq!(value["month"], "2026-03");

    // 2026-04-01 00:01 UTC, with a local clock still on Tuesday in March.
    let now = now + Duration::from_secs(2 * 60);
    assert_eq!(utc_stamp(now), "2026-04-01T00:01:00Z");
    let h = Home::new(20);
    h.month("2026-04");
    let mut calls = 0;
    run_due_in(
        &h.path,
        now,
        wall(2, 20, 1),
        Some("Studio"),
        &mut |_| {
            calls += 1;
            Ok(None)
        },
        &mut |_| panic!("March backtest ran in April"),
        &mut |_| Ok(None),
    );
    assert_eq!(calls, 1);
    let value: serde_json::Value =
        serde_json::from_slice(&fs::read(h.month_path()).unwrap()).unwrap();
    assert_eq!(value["month"], "2026-04");
    let h = Home::new(20);
    let mut calls = 0;
    run_due_in(
        &h.path,
        now,
        wall(2, 20, 1),
        Some("Studio"),
        &mut |_| panic!("unexpected draft"),
        &mut |_| {
            calls += 1;
            Ok(None)
        },
        &mut |_| Ok(None),
    );
    assert_eq!(calls, 1);
    let value: serde_json::Value =
        serde_json::from_slice(&fs::read(h.month_path()).unwrap()).unwrap();
    assert_eq!(value["month"], "2026-04");
}

impl Home {
    fn practice_path(&self) -> PathBuf {
        self.path
            .join(".claude/state/wren/growth/practice-round.json")
    }
    fn round(&self, at: SystemTime, answered: bool, closed: bool) -> voice_grow::practice::Round {
        use voice_grow::{practice, waiting::Via};
        let drafted = json!({"questions":[{"n":1,"header":"scope","question":"Which classroom task comes first?","options":[{"label":"Read quietly"},{"label":"Work together"}]}]});
        let mut r = practice::open(
            &self.store(),
            drafted.as_object().unwrap(),
            &["scope".into()],
            &utc_stamp(at),
        )
        .unwrap();
        if answered {
            r.answer = Some(practice::RoundAnswer {
                via: Via::Voice,
                at: utc_stamp(at),
                picks: [(1, 'a')].into(),
                words: Default::default(),
            });
        }
        if closed {
            r.kept = vec![1];
            r.closed = Some(utc_stamp(at));
        }
        write_private_at(
            &self.path,
            "wren",
            Some("growth"),
            practice::FILE,
            &serde_json::to_vec(&r).unwrap(),
        )
        .unwrap();
        r
    }
    fn practice_tick(
        &self,
        now: SystemTime,
        computer: Option<&str>,
        change: Result<Option<String>, Failure>,
        practice: &mut dyn FnMut(&str) -> Result<Option<String>, Failure>,
    ) -> Vec<Ran> {
        run_due_in(
            &self.path,
            now,
            wall(1, 9, 30),
            computer,
            &mut |_| change.clone(),
            &mut |_| panic!("unexpected backtest"),
            practice,
        )
    }
}
const PRACTICE_READ: &str =
    "Voice couldn't read the assistant's practice round, so it didn't draft a new one.";
const PRACTICE_KEEP: &str =
    "Voice couldn't read or keep an assistant's practice round. It tries again at the next check.";
#[test]
fn practice_drafts_once_without_changing_the_change_outcome() {
    use voice_grow::schedule::Practice;
    for (count, change, outcome) in [
        (0, None, Outcome::TooFew),
        (20, Some("change-1".into()), Outcome::Drafted),
    ] {
        let h = Home::new(count);
        let mut calls = 0;
        for _ in 0..2 {
            h.practice_tick(slot(), Some("Studio"), Ok(change.clone()), &mut |slug| {
                assert_eq!(slug, "wren");
                calls += 1;
                Ok(Some("practice-2026-03-02".into()))
            });
        }
        assert_eq!(calls, 1);
        let lines = h.lines();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].outcome, outcome);
        assert_eq!(lines[0].change, change);
        assert_eq!(lines[0].practice, Some(Practice::Drafted));
        assert_eq!(
            lines[0].practice_round.as_deref(),
            Some("practice-2026-03-02")
        );
        assert_eq!(lines[0].practice_detail, None);
    }
}
#[test]
fn practice_nothing_and_failure_leave_the_change_outcome_alone() {
    for (result, expected, detail) in [
        (Ok(None), "nothing_to_practise", None),
        (
            Err(Failure {
                message: "The practice draft stopped.".into(),
            }),
            "failed",
            Some("The practice draft stopped."),
        ),
    ] {
        let h = Home::new(0);
        h.practice_tick(slot(), Some("Studio"), Ok(None), &mut |_| result.clone());
        let line = &h.lines()[0];
        assert_eq!(line.outcome, Outcome::TooFew);
        assert_eq!(serde_json::to_value(line).unwrap()["practice"], expected);
        assert_eq!(line.practice_round, None);
        assert_eq!(line.practice_detail.as_deref(), detail);
    }
}
#[test]
fn practice_waits_for_an_unanswered_round() {
    let h = Home::new(0);
    let r = h.round(slot(), false, false);
    h.practice_tick(slot(), Some("Studio"), Ok(None), &mut |_| {
        panic!("round waits")
    });
    let line = &h.lines()[0];
    assert_eq!(line.practice, Some(voice_grow::schedule::Practice::Waiting));
    assert_eq!(line.practice_round.as_deref(), Some(r.round.as_str()));
    assert_eq!(line.practice_detail, None);
}
#[test]
fn practice_closed_this_week_is_not_redrafted_on_a_change_retry() {
    let h = Home::new(20);
    h.round(slot(), true, true);
    for hours in [0, 1] {
        run_due_in(
            &h.path,
            slot() + Duration::from_secs(hours * 3600),
            wall(1, 9 + hours as u8, 30),
            Some("Studio"),
            &mut |_| {
                Err(Failure {
                    message: "The change draft stopped.".into(),
                })
            },
            &mut |_| panic!("unexpected backtest"),
            &mut |_| panic!("already drafted this week"),
        );
    }
    assert_eq!(h.lines().len(), 2);
    for line in h.lines() {
        assert_eq!(line.outcome, Outcome::Failed);
        assert_eq!(
            (line.practice, line.practice_round, line.practice_detail),
            (None, None, None)
        );
    }
    let h = Home::new(0);
    h.round(slot() - Duration::from_secs(604800), true, true);
    let mut calls = 0;
    h.practice_tick(slot(), Some("Studio"), Ok(None), &mut |_| {
        calls += 1;
        Ok(None)
    });
    assert_eq!(calls, 1);
}
#[test]
fn practice_drafted_three_days_before_the_slot_does_not_block_a_new_round() {
    let h = Home::new(0);
    h.round(slot() - Duration::from_secs(3 * 86400), true, true);
    let mut calls = 0;
    h.practice_tick(slot(), Some("Studio"), Ok(None), &mut |_| {
        calls += 1;
        Ok(Some("new-round".into()))
    });
    assert_eq!(calls, 1);
    assert_eq!(
        h.lines()[0].practice,
        Some(voice_grow::schedule::Practice::Drafted)
    );
}
#[test]
fn practice_drafted_five_days_after_the_slot_blocks_a_change_retry() {
    let h = Home::new(20);
    let drafted = slot() + Duration::from_secs(5 * 86400);
    h.round(drafted, true, true);
    h.seed(drafted, Outcome::Failed);
    // The failed line records Monday's slot, rather than Saturday's check time.
    let mut line = h.lines().remove(0);
    line.week = utc_stamp(slot());
    fs::remove_file(h.log()).unwrap();
    h.store().append_schedule_line(&line).unwrap();
    run_due_in(
        &h.path,
        drafted + Duration::from_secs(3600),
        wall(6, 10, 30),
        Some("Studio"),
        &mut |_| {
            Err(Failure {
                message: "The change draft stopped.".into(),
            })
        },
        &mut |_| panic!("unexpected backtest"),
        &mut |_| panic!("already drafted after this slot"),
    );
    let lines = h.lines();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        (
            lines[1].practice,
            &lines[1].practice_round,
            &lines[1].practice_detail
        ),
        (None, &None, &None)
    );
}
#[test]
fn practice_drafted_fifteen_days_after_the_slot_does_not_block_a_new_round() {
    let h = Home::new(0);
    h.round(slot() + Duration::from_secs(15 * 86400), true, true);
    let mut calls = 0;
    h.practice_tick(slot(), Some("Studio"), Ok(None), &mut |_| {
        calls += 1;
        Ok(Some("new-round".into()))
    });
    assert_eq!(calls, 1);
    assert_eq!(
        h.lines()[0].practice,
        Some(voice_grow::schedule::Practice::Drafted)
    );
}
#[test]
fn practice_log_drafted_this_week_blocks_a_round_stamped_before_the_slot() {
    let h = Home::new(20);
    h.round(slot() - Duration::from_secs(4 * 86400), true, true);
    h.seed(slot(), Outcome::Failed);
    let mut line = h.lines().remove(0);
    line.practice = Some(voice_grow::schedule::Practice::Drafted);
    line.practice_round = Some("earlier-round".into());
    fs::remove_file(h.log()).unwrap();
    h.store().append_schedule_line(&line).unwrap();
    run_due_in(
        &h.path,
        slot() + Duration::from_secs(3600),
        wall(1, 10, 30),
        Some("Studio"),
        &mut |_| Ok(None),
        &mut |_| panic!("unexpected backtest"),
        &mut |_| panic!("the log already records a draft this week"),
    );
    let lines = h.lines();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        (
            lines[1].practice,
            &lines[1].practice_round,
            &lines[1].practice_detail
        ),
        (None, &None, &None)
    );
}
#[test]
fn practice_does_not_run_if_the_change_draft_pauses_the_folder() {
    let h = Home::new(20);
    run_due_in(
        &h.path,
        slot(),
        wall(1, 9, 30),
        Some("Studio"),
        &mut |_| {
            pause_in(&h.path).unwrap();
            Ok(Some("change-1".into()))
        },
        &mut |_| panic!("unexpected backtest"),
        &mut |_| panic!("paused between change and practice"),
    );
    let line = h.lines().remove(0);
    assert_eq!(line.outcome, Outcome::Drafted);
    assert_eq!(
        (line.practice, line.practice_round, line.practice_detail),
        (None, None, None)
    );
}
#[test]
fn practice_refused_files_are_unchanged_and_never_drafted_over() {
    for kind in ["linked", "mode", "oversized", "damaged"] {
        let h = Home::new(0);
        h.round(slot(), false, false);
        let path = h.practice_path();
        match kind {
            "linked" => {
                let target = h.path.join("round-target");
                fs::rename(&path, &target).unwrap();
                symlink(target, &path).unwrap();
            }
            "mode" => fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap(),
            "oversized" => fs::write(&path, vec![b' '; 65537]).unwrap(),
            "damaged" => fs::write(&path, b"broken").unwrap(),
            _ => unreachable!(),
        }
        let before = fs::read(&path).unwrap();
        h.practice_tick(slot(), Some("Studio"), Ok(None), &mut |_| {
            panic!("refused file")
        });
        let line = &h.lines()[0];
        assert_eq!(line.outcome, Outcome::TooFew);
        assert_eq!(line.practice, Some(voice_grow::schedule::Practice::Failed));
        assert_eq!(line.practice_detail.as_deref(), Some(PRACTICE_READ));
        assert_eq!(line.practice_round, None);
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(
            fs::symlink_metadata(&path)
                .unwrap()
                .file_type()
                .is_symlink(),
            kind == "linked"
        );
    }
}
#[test]
fn practice_keeps_external_answers_even_when_the_week_is_not_due() {
    use voice_grow::practice;
    let h = Home::new(0);
    h.seed(slot(), Outcome::TooFew);
    h.round(slot(), true, false);
    assert!(
        h.practice_tick(slot(), Some("Studio"), Ok(None), &mut |_| panic!("not due"))
            .is_empty()
    );
    let r = practice::read(&h.store()).unwrap().unwrap();
    assert_eq!(r.kept, vec![1]);
    assert!(r.refused.is_empty());
    assert_eq!(r.closed.as_deref(), Some("2026-03-02T09:30:00Z"));
    let cases = h.store().cases().unwrap();
    assert_eq!(cases.iter().count(), 1);
    assert_eq!(cases.iter().next().unwrap().expected, "Read quietly");
    assert_eq!(h.lines().len(), 1);
    let mut calls = 0;
    h.practice_tick(
        slot() + Duration::from_secs(604800),
        Some("Studio"),
        Ok(None),
        &mut |_| {
            calls += 1;
            Ok(Some("practice-2026-03-09".into()))
        },
    );
    assert_eq!(calls, 1);
    assert_eq!(h.store().cases().unwrap().iter().count(), 1);
    assert_eq!(
        h.lines()[1].practice,
        Some(voice_grow::schedule::Practice::Drafted)
    );
}
#[test]
fn practice_never_keeps_or_drafts_on_other_invalid_or_paused_computers() {
    for scenario in ["other", "invalid", "paused"] {
        let h = Home::new(0);
        h.round(slot(), true, false);
        let before = fs::read(h.practice_path()).unwrap();
        match scenario {
            "invalid" => h.setting(Some("bad@name")),
            "paused" => pause_in(&h.path).unwrap(),
            _ => (),
        }
        h.practice_tick(
            slot(),
            Some(if scenario == "invalid" {
                "bad@name"
            } else if scenario == "paused" {
                "Studio"
            } else {
                "Attic"
            }),
            Ok(None),
            &mut |_| panic!("wrong computer or paused"),
        );
        assert_eq!(fs::read(h.practice_path()).unwrap(), before);
        assert!(h.store().cases().unwrap().iter().next().is_none());
        for line in h.lines() {
            assert_eq!(
                (line.practice, line.practice_round, line.practice_detail),
                (None, None, None)
            );
        }
    }
}
#[test]
fn practice_unsaved_log_blocks_every_drafter_until_next_week() {
    let h = Home::new(0);
    let mut calls = 0;
    for minutes in [0, 5, 61, 7 * 24 * 60] {
        if h.log().is_dir() {
            fs::remove_dir(h.log()).unwrap();
        }
        write_private_at(&h.path, "wren", Some("growth"), "schedule.jsonl", b"").unwrap();
        h.practice_tick(
            slot() + Duration::from_secs(minutes * 60),
            Some("Studio"),
            Ok(None),
            &mut |_| {
                calls += 1;
                fs::remove_file(h.log()).unwrap();
                fs::create_dir(h.log()).unwrap();
                Ok(None)
            },
        );
        assert_eq!(calls, if minutes < 7 * 24 * 60 { 1 } else { 2 });
    }
}
#[test]
fn practice_closed_answers_do_not_attempt_keeping_again() {
    if std::env::var_os("VOICE_TEST_CLOSED_PRACTICE_CHILD").is_none() {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "practice_closed_answers_do_not_attempt_keeping_again",
                "--test-threads=2",
                "--nocapture",
            ])
            .env("VOICE_TEST_CLOSED_PRACTICE_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!String::from_utf8_lossy(&out.stderr).contains(PRACTICE_KEEP));
        return;
    }
    let h = Home::new(0);
    h.round(slot(), true, true);
    h.seed(slot(), Outcome::TooFew);
    // An unavailable state lock exposes an unnecessary attempt to keep a closed round.
    let _lock = voice_ingest::private::lock_state(&h.path, "wren").unwrap();
    assert!(
        h.practice_tick(slot(), Some("Studio"), Ok(None), &mut |_| panic!("not due"))
            .is_empty()
    );
    assert!(h.store().cases().unwrap().iter().next().is_none());
}
#[test]
fn practice_read_and_keep_errors_print_the_keep_sentence() {
    if std::env::var_os("VOICE_TEST_PRACTICE_ERRORS_CHILD").is_none() {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "practice_read_and_keep_errors_print_the_keep_sentence",
                "--nocapture",
            ])
            .env("VOICE_TEST_PRACTICE_ERRORS_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .filter(|line| line.contains("practice round"))
                .collect::<Vec<_>>(),
            vec![PRACTICE_KEEP; 2]
        );
        return;
    }
    for damaged in [true, false] {
        let h = Home::new(0);
        h.round(slot(), true, false);
        h.seed(slot(), Outcome::TooFew);
        if damaged {
            fs::write(h.practice_path(), b"broken").unwrap();
        }
        let _lock = voice_ingest::private::lock_state(&h.path, "wren").unwrap();
        assert!(
            h.practice_tick(slot(), Some("Studio"), Ok(None), &mut |_| panic!("not due"))
                .is_empty()
        );
    }
}

fn retry_path(h: &Home) -> PathBuf {
    h.path.join(".claude/state/wren/growth/apply-retry.json")
}

fn retry_child_home() -> Option<std::mem::ManuallyDrop<Home>> {
    std::env::var_os("VOICE_TEST_RETRY_HOME").map(|path| {
        // The parent owns cleanup; each child only borrows the fixture on disk.
        std::mem::ManuallyDrop::new(Home { path: path.into() })
    })
}

fn retry_child(h: &Home, test: &str, phase: &str) -> String {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture", "--test-threads=2"])
        .env("VOICE_TEST_RETRY_HOME", &h.path)
        .env("VOICE_TEST_RETRY_PHASE", phase)
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{stderr}");
    stderr
}

fn retry_tick(h: &Home, minutes: u64, expected: usize) {
    let mut calls = 0;
    let ran = apply_approved_in(
        &h.path,
        slot() + Duration::from_secs(minutes * 60),
        Some("Studio"),
        &mut |_, _| {
            calls += 1;
            Err(Failure {
                message: "Could not test.".into(),
            })
        },
        &mut |_| panic!("A failed apply must not save."),
    );
    assert_eq!(calls, expected, "tick at +{minutes} minutes");
    assert_eq!(ran.len(), expected);
    for result in ran {
        assert_eq!(result.after, AfterApply::Failed);
    }
}

#[test]
fn apply_retry_cap_holds_across_restart() {
    if let Some(h) = retry_child_home() {
        if std::env::var("VOICE_TEST_RETRY_PHASE").unwrap() == "first" {
            for minutes in [0, 61, 122] {
                retry_tick(&h, minutes, 1);
            }
        } else {
            for minutes in [300, 600] {
                retry_tick(&h, minutes, 0);
            }
        }
        return;
    }
    let h = Home::new(1);
    h.approved_change(Some(voice_grow::waiting::Choice::Approve));
    let first = retry_child(&h, "apply_retry_cap_holds_across_restart", "first");
    let second = retry_child(&h, "apply_retry_cap_holds_across_restart", "second");
    assert_eq!(format!("{first}{second}").matches("Voice couldn't test an approved change after three tries, so it stopped trying. Open the assistant's Review page to test it.").count(), 1);
    assert!(!second.contains("try again in an hour"));
    assert!(!second.contains("stopped trying"));
    let meta = fs::symlink_metadata(retry_path(&h)).unwrap();
    assert!(meta.is_file());
    assert_eq!(meta.permissions().mode() & 0o777, 0o600);
    let record: serde_json::Value =
        serde_json::from_slice(&fs::read(retry_path(&h)).unwrap()).unwrap();
    assert_eq!(record["failures"], 3);
}

#[test]
fn apply_retry_hour_holds_across_restart() {
    if let Some(h) = retry_child_home() {
        match std::env::var("VOICE_TEST_RETRY_PHASE").unwrap().as_str() {
            "first" => retry_tick(&h, 0, 1),
            "early" => retry_tick(&h, 10, 0),
            "later" => retry_tick(&h, 61, 1),
            _ => panic!("Unexpected phase."),
        }
        return;
    }
    let h = Home::new(1);
    h.approved_change(Some(voice_grow::waiting::Choice::Approve));
    for phase in ["first", "early", "later"] {
        retry_child(&h, "apply_retry_hour_holds_across_restart", phase);
    }
    let record: serde_json::Value =
        serde_json::from_slice(&fs::read(retry_path(&h)).unwrap()).unwrap();
    assert_eq!(record["failures"], 2);
    assert_eq!(
        record["at"],
        (slot() + Duration::from_secs(61 * 60))
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    );
}

#[test]
fn apply_retry_new_approval_starts_again() {
    for field in ["approval", "proposal"] {
        let h = Home::new(1);
        let proposal = h.approved_change(Some(voice_grow::waiting::Choice::Approve));
        voice_grow::waiting::settle(&h.store(), &h.dir(), &utc_stamp(slot())).unwrap();
        let approval = h.store().approvals().unwrap().pop().unwrap().id;
        let mut record = json!({"schema":"voice.apply-retry.v1", "proposal":proposal, "approval":approval, "failures":3, "at":slot().duration_since(UNIX_EPOCH).unwrap().as_secs()});
        record[field] = json!(if field == "approval" {
            "appr-other"
        } else {
            "prop-other"
        });
        write_private_at(
            &h.path,
            "wren",
            Some("growth"),
            "apply-retry.json",
            &serde_json::to_vec(&record).unwrap(),
        )
        .unwrap();
        retry_tick(&h, 0, 1);
        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(retry_path(&h)).unwrap()).unwrap();
        assert_eq!(saved["failures"], 1);
        assert_eq!(saved["proposal"], proposal);
        assert_eq!(saved["approval"], approval);
    }
}

#[test]
fn apply_retry_damaged_record_fails_closed() {
    if let Some(h) = retry_child_home() {
        retry_tick(&h, 0, 0);
        return;
    }
    for case in ["garbage", "link", "group-readable"] {
        let h = Home::new(1);
        let proposal = h.approved_change(Some(voice_grow::waiting::Choice::Approve));
        voice_grow::waiting::settle(&h.store(), &h.dir(), &utc_stamp(slot())).unwrap();
        if case == "link" {
            let approval = h.store().approvals().unwrap().pop().unwrap().id;
            let target = h.path.join("retry-target.json");
            fs::write(&target, serde_json::to_vec(&json!({"schema":"voice.apply-retry.v1", "proposal":proposal, "approval":approval, "failures":1, "at":0})).unwrap()).unwrap();
            fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
            symlink(target, retry_path(&h)).unwrap();
        } else if case == "group-readable" {
            let approval = h.store().approvals().unwrap().pop().unwrap().id;
            write_private_at(
                &h.path,
                "wren",
                Some("growth"),
                "apply-retry.json",
                &serde_json::to_vec(&json!({"schema":"voice.apply-retry.v1", "proposal":proposal, "approval":approval, "failures":1, "at":0})).unwrap(),
            )
            .unwrap();
            fs::set_permissions(retry_path(&h), fs::Permissions::from_mode(0o640)).unwrap();
        } else {
            write_private_at(
                &h.path,
                "wren",
                Some("growth"),
                "apply-retry.json",
                b"not json",
            )
            .unwrap();
        }
        let stderr = retry_child(&h, "apply_retry_damaged_record_fails_closed", "check");
        assert!(stderr.contains("Voice couldn't read or save an assistant's weekly learning log, so it skipped that assistant."));
    }
}

#[test]
fn apply_retry_write_failure_stops_process() {
    if let Some(h) = retry_child_home() {
        let ran = apply_approved_in(
            &h.path,
            slot(),
            Some("Studio"),
            &mut |_, _| {
                // The read has succeeded. A directory now prevents the atomic replacement.
                fs::create_dir(retry_path(&h)).unwrap();
                Err(Failure {
                    message: "Could not test.".into(),
                })
            },
            &mut |_| panic!("A failed apply must not save."),
        );
        fs::remove_dir(retry_path(&h)).unwrap();
        assert_eq!(ran.len(), 1);
        assert_eq!(ran[0].after, AfterApply::Failed);
        // Restore readable storage so only the memory floor can block this tick.
        retry_tick(&h, 120, 0);
        return;
    }
    let h = Home::new(1);
    h.approved_change(Some(voice_grow::waiting::Choice::Approve));
    let stderr = retry_child(&h, "apply_retry_write_failure_stops_process", "check");
    assert_eq!(stderr.matches("Voice couldn't keep count of a failed approved change, so it stopped trying. Open the assistant's Review page to test it.").count(), 1);
    assert!(!stderr.contains("try again in an hour"));
    assert!(!stderr.contains("after three tries"));
}

/// A child that holds a copy of every descriptor this process has open, as one another thread is starting does
/// until it execs. It is stopped and reaped on drop.
struct HoldingChild(libc::pid_t);
impl HoldingChild {
    fn start() -> Self {
        // SAFETY: getpid has no preconditions.
        let test = unsafe { libc::getpid() };
        // SAFETY: the child calls only async-signal-safe functions and never returns to this program.
        let pid = unsafe { libc::fork() };
        if pid == 0 {
            // SAFETY: as above. The child ends itself once the test's process is gone, however it ended.
            unsafe {
                while libc::getppid() == test {
                    libc::sleep(1);
                }
                libc::_exit(0);
            }
        }
        assert!(pid > 0, "fork: {}", std::io::Error::last_os_error());
        Self(pid)
    }
    /// Stops the child, and says whether it was still running until then.
    fn stop(self) -> bool {
        let mut status = 0;
        // SAFETY: the process is this test's own child, reaped only here: forget skips the drop.
        unsafe {
            libc::kill(self.0, libc::SIGKILL);
            libc::waitpid(self.0, &mut status, 0);
        }
        std::mem::forget(self);
        libc::WIFSIGNALED(status) && libc::WTERMSIG(status) == libc::SIGKILL
    }
}
impl Drop for HoldingChild {
    fn drop(&mut self) {
        // SAFETY: the process is this test's own child, not yet reaped.
        unsafe {
            libc::kill(self.0, libc::SIGKILL);
            libc::waitpid(self.0, std::ptr::null_mut(), 0);
        }
    }
}
/// Runs the named test in a process of its own, so a `HoldingChild` copies no other test's descriptors.
fn alone(name: &str) -> bool {
    if std::env::var_os("VOICE_TEST_HOLDING_CHILD").is_some() {
        return true;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=2"])
        .env("VOICE_TEST_HOLDING_CHILD", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    false
}
#[test]
fn applying_releases_the_run_lock_while_a_starting_child_holds_a_copy() {
    if !alone("applying_releases_the_run_lock_while_a_starting_child_holds_a_copy") {
        return;
    }
    let h = Home::new(1);
    h.approved_change(Some(voice_grow::waiting::Choice::Approve));
    let mut child = None;
    let ran = apply_approved_in(
        &h.path,
        slot(),
        Some("Studio"),
        &mut |_, _| {
            child = Some(HoldingChild::start());
            Ok(applied(false))
        },
        &mut |_| panic!("A reverted apply must not save."),
    );
    assert_eq!(ran.len(), 1);
    let drafted = h.draft().0.len();
    assert!(child.is_some_and(HoldingChild::stop));
    assert_eq!(drafted, 1, "the finished run still holds the run lock");
}
#[test]
fn drafting_releases_the_run_lock_while_a_starting_child_holds_a_copy() {
    if !alone("drafting_releases_the_run_lock_while_a_starting_child_holds_a_copy") {
        return;
    }
    let h = Home::new(20);
    let mut child = None;
    let ran = run_due_in(
        &h.path,
        slot(),
        wall(1, 9, 30),
        Some("Studio"),
        &mut |_| {
            child = Some(HoldingChild::start());
            Ok(None)
        },
        &mut |_| panic!("unexpected backtest"),
        &mut |_| Ok(None),
    );
    assert_eq!(ran.len(), 1);
    let (next_week, _) = h.check(
        slot() + Duration::from_secs(7 * 86400),
        wall(1, 9, 30),
        Some("Studio"),
        Ok(None),
    );
    assert!(child.is_some_and(HoldingChild::stop));
    assert_eq!(
        next_week.len(),
        1,
        "the finished run still holds the run lock"
    );
}
#[test]
fn a_run_holds_the_run_lock_until_it_ends() {
    let h = Home::new(20);
    h.approved_change(Some(voice_grow::waiting::Choice::Approve));
    let mut during = None;
    apply_approved_in(
        &h.path,
        slot(),
        Some("Studio"),
        &mut |_, _| {
            during = Some(h.draft().0.len());
            Ok(applied(false))
        },
        &mut |_| panic!("A reverted apply must not save."),
    );
    assert_eq!(during, Some(0), "a check ran while a change was applied");
    let h = Home::new(20);
    let mut during = None;
    let ran = run_due_in(
        &h.path,
        slot(),
        wall(1, 9, 30),
        Some("Studio"),
        &mut |_| {
            during = Some(h.draft().0.len());
            Ok(None)
        },
        &mut |_| panic!("unexpected backtest"),
        &mut |_| Ok(None),
    );
    assert_eq!(during, Some(0), "a check ran while a change was drafted");
    assert_eq!(ran.len(), 1);
}
