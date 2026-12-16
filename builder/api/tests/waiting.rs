//! Waiting changes against invented assistants and isolated Claude Code stubs.
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};
use voice_api::{dto::*, *};
use voice_grow::store::Store;
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Home {
    path: PathBuf,
    bin: PathBuf,
}
impl Home {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "pb-waiting-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        let path = path.canonicalize().unwrap();
        new_assistant_in(
            &path,
            &path.join(".claude"),
            NewAssistantRequest {
                name: "Wren".into(),
                pronouns: "she/her".into(),
                principal: "Robin".into(),
                principal_pronouns: "they/them".into(),
            },
        )
        .unwrap();
        agree_consent_in(&path, slug()).unwrap();
        fs::remove_file(path.join(".claude/crew/wren/decisions.md")).unwrap();
        let bin = path.join("bin");
        fs::create_dir(&bin).unwrap();
        Self { path, bin }
    }
    fn dir(&self) -> PathBuf {
        self.path.join(".claude/crew/wren")
    }
    fn state(&self, name: &str) -> PathBuf {
        self.path.join(".claude/state/wren").join(name)
    }
    fn store(&self) -> Store {
        Store::open(
            &self.path,
            &voice_core::member::read_member(&self.dir().join("member.json")).unwrap(),
        )
        .unwrap()
    }
    fn built(&self) {
        fs::write(self.dir().join("decisions.md"),"# Decisions\n\n## By kind of question\n\n### scope\n\n- Keep each step reversible.\n\n### sequencing\n\n- Start with a small task.\n").unwrap();
    }
    fn stub(&self) {
        let out = Command::new("python3")
            .args(["-c", "import sys; print(sys.executable)"])
            .output()
            .unwrap();
        assert!(out.status.success());
        let source = include_str!("../../grow/tests/fixtures/refresh_stub.py");
        let p = self.bin.join("claude");
        fs::write(
            &p,
            format!(
                "#!{} -I\n{}",
                String::from_utf8(out.stdout).unwrap().trim(),
                source
            ),
        )
        .unwrap();
        fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fn prepared(&self) -> RefreshChange {
        self.built();
        keep_answer_in(
            &self.path,
            KeepAnswerRequest {
                slug: "wren".into(),
                area: "scope".into(),
                situation: "Choose the next classroom activity.".into(),
                wanted: "Begin quietly before the group work.".into(),
                assistant_said: "".into(),
            },
        )
        .unwrap();
        self.stub();
        draft_refresh_in(&self.path, Some(self.bin.as_os_str()), &[], slug())
            .unwrap()
            .change
            .unwrap()
    }
    fn show(&self) -> WaitingChangeView {
        waiting_change_in(&self.path, slug(), None).unwrap()
    }
    fn answer(&self, id: &str, approve: bool) -> Result<WaitingChangeView, Failure> {
        answer_waiting_change_in(
            &self.path,
            WaitingAnswerRequest {
                slug: "wren".into(),
                id: id.into(),
                approve,
            },
            None,
        )
    }
}
impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
fn slug() -> SlugRequest {
    SlugRequest {
        slug: "wren".into(),
    }
}
fn closed(view: WaitingChangeView, id: &str, decision: WaitingDecision, elsewhere: bool) {
    assert_eq!(
        view,
        WaitingChangeView {
            change: None,
            refused: None,
            closed: Some(WaitingClosed {
                id: id.into(),
                decision: decision.clone(),
                next: if decision == WaitingDecision::Approved {
                    Some(ApprovedNext::TestOnReview)
                } else {
                    None
                },
                elsewhere
            }),
        }
    );
}
#[test]
fn nothing_drafted_is_empty_even_before_the_first_build() {
    let h = Home::new();
    assert_eq!(
        h.show(),
        WaitingChangeView {
            change: None,
            closed: None,
            refused: None
        }
    );
    h.built();
    assert_eq!(
        h.show(),
        WaitingChangeView {
            change: None,
            closed: None,
            refused: None
        }
    );
}
#[test]
fn drafted_change_matches_reviews_id_summary_and_points() {
    let h = Home::new();
    let change = h.prepared();
    assert!(!change.points.is_empty());
    assert_eq!(
        h.show(),
        WaitingChangeView {
            change: Some(change),
            closed: None,
            refused: None
        }
    );
}
#[test]
fn app_approval_closes_here_and_approves_the_proposal() {
    let h = Home::new();
    let change = h.prepared();
    h.show();
    closed(
        h.answer(&change.id, true).unwrap(),
        &change.id,
        WaitingDecision::Approved,
        false,
    );
    let (proposal, approved) = voice_grow::refresh::waiting(&h.store(), &h.dir())
        .unwrap()
        .unwrap();
    assert_eq!(proposal.id, change.id);
    assert!(approved);
}
#[test]
fn app_decline_closes_here() {
    let h = Home::new();
    let change = h.prepared();
    h.show();
    closed(
        h.answer(&change.id, false).unwrap(),
        &change.id,
        WaitingDecision::Declined,
        false,
    );
    assert!(
        voice_grow::refresh::waiting(&h.store(), &h.dir())
            .unwrap()
            .is_none()
    );
}
#[test]
fn command_answer_is_elsewhere() {
    let h = Home::new();
    let change = h.prepared();
    h.show();
    voice_grow::waiting::answer(
        &h.store(),
        &h.dir(),
        &change.id,
        voice_grow::waiting::Choice::Approve,
        voice_grow::waiting::Via::Command,
        None,
        &voice_grow::store::utc_now(),
    )
    .unwrap();
    closed(h.show(), &change.id, WaitingDecision::Approved, true);
}
#[test]
fn review_approval_is_elsewhere() {
    let h = Home::new();
    let change = h.prepared();
    h.show();
    answer_refresh_in(
        &h.path,
        RefreshAnswerRequest {
            slug: "wren".into(),
            id: change.id.clone(),
            approve: true,
        },
    )
    .unwrap();
    closed(h.show(), &change.id, WaitingDecision::Approved, true);
}
#[test]
fn public_waiting_file_is_refused_without_changing_the_proposal() {
    let h = Home::new();
    let change = h.prepared();
    h.show();
    let file = h.state("growth/waiting-change.json");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    let before = fs::read(&file).unwrap();
    let view = h.show();
    assert!(view.change.is_none());
    assert!(view.closed.is_none());
    let refused = view.refused.unwrap();
    assert!(refused.contains("0600"), "{refused}");
    assert_eq!(h.answer(&change.id, true).unwrap_err().message, refused);
    assert_eq!(fs::read(file).unwrap(), before);
    assert!(
        !voice_grow::refresh::waiting(&h.store(), &h.dir())
            .unwrap()
            .unwrap()
            .1
    );
}
#[test]
fn wrong_change_id_fails_and_changes_nothing() {
    let h = Home::new();
    let change = h.prepared();
    h.show();
    let before = fs::read(h.state("growth/waiting-change.json")).unwrap();
    assert!(h.answer("prop-other", true).is_err());
    assert_eq!(
        fs::read(h.state("growth/waiting-change.json")).unwrap(),
        before
    );
    assert_eq!(h.show().change, Some(change));
    assert!(
        !voice_grow::refresh::waiting(&h.store(), &h.dir())
            .unwrap()
            .unwrap()
            .1
    );
}

#[test]
fn app_answer_reports_superseded_here_when_decisions_changed() {
    let h = Home::new();
    let change = h.prepared();
    h.show();
    fs::write(
        h.dir().join("decisions.md"),
        "# Decisions\n\n- Try a different first step.\n",
    )
    .unwrap();
    closed(
        h.answer(&change.id, true).unwrap(),
        &change.id,
        WaitingDecision::Superseded,
        false,
    );
}
#[test]
fn unanswered_change_superseded_by_decisions_is_elsewhere() {
    let h = Home::new();
    let change = h.prepared();
    h.show();
    fs::write(
        h.dir().join("decisions.md"),
        "# Decisions\n\n- Try a different first step.\n",
    )
    .unwrap();
    closed(h.show(), &change.id, WaitingDecision::Superseded, true);
}
#[test]
fn command_decline_is_elsewhere() {
    let h = Home::new();
    let change = h.prepared();
    h.show();
    voice_grow::waiting::answer(
        &h.store(),
        &h.dir(),
        &change.id,
        voice_grow::waiting::Choice::Decline,
        voice_grow::waiting::Via::Command,
        None,
        &voice_grow::store::utc_now(),
    )
    .unwrap();
    closed(h.show(), &change.id, WaitingDecision::Declined, true);
}
#[test]
fn new_draft_replaces_a_closed_change() {
    let h = Home::new();
    let old = h.prepared();
    h.show();
    h.answer(&old.id, false).unwrap();
    let new = draft_refresh_in(&h.path, Some(h.bin.as_os_str()), &[], slug())
        .unwrap()
        .change
        .unwrap();
    assert_ne!(new.id, old.id);
    assert_eq!(
        h.show(),
        WaitingChangeView {
            change: Some(new),
            closed: None,
            refused: None
        }
    );
}

fn check_next(
    computer: Option<&str>,
    here: Option<&str>,
    record: Option<voice_save::record::SaveRecord>,
    expected: ApprovedNext,
    damaged: bool,
    paused: bool,
) {
    let h = Home::new();
    let change = h.prepared();
    h.show();
    let path = h.dir().join("member.json");
    let mut member: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    if let Some(computer) = computer {
        member["weekly_learning"] = serde_json::json!({ "computer": computer });
    }
    fs::write(&path, serde_json::to_vec(&member).unwrap()).unwrap();
    if let Some(record) = record {
        voice_save::record::write_record(&h.state(""), &record).unwrap();
    }
    if damaged {
        fs::write(h.state("save.json"), "broken").unwrap();
    }
    if paused {
        voice_api::weekly::pause_in(&h.path).unwrap();
    }
    let answer = answer_waiting_change_in(
        &h.path,
        WaitingAnswerRequest {
            slug: "wren".into(),
            id: change.id,
            approve: true,
        },
        here,
    )
    .unwrap();
    assert_eq!(answer.closed.unwrap().next, Some(expected.clone()));
    assert_eq!(
        waiting_change_in(&h.path, slug(), here)
            .unwrap()
            .closed
            .unwrap()
            .next,
        Some(expected)
    );
}
#[test]
fn approved_next_tests_here_and_saves_only_repo_records() {
    use voice_save::record::{Role, SaveRecord};
    for record in [
        None,
        Some(SaveRecord::Local),
        Some(SaveRecord::Existing {
            repo: "/example/repo".into(),
            remote: "origin".into(),
            branch: "persona/wren".into(),
        }),
        Some(SaveRecord::Github {
            owner: "example-owner".into(),
            name: "wren-assistant".into(),
            branch: "main".into(),
            role: Role::Builder,
            builder: None,
        }),
    ] {
        // Only a GitHub save goes out unattended; an existing repo is saved from the Save page.
        let saves = matches!(record, Some(SaveRecord::Github { .. }));
        let save_page = matches!(record, Some(SaveRecord::Existing { .. }));
        check_next(
            Some("Studio"),
            Some("Studio"),
            record,
            ApprovedNext::TestsHere { saves, save_page },
            false,
            false,
        );
    }
    check_next(
        Some("Studio"),
        Some("Studio"),
        None,
        ApprovedNext::TestsHere {
            saves: false,
            save_page: false,
        },
        true,
        false,
    );
}
#[test]
fn approved_next_requires_review_on_other_or_unknown_computer() {
    for here in [Some("Attic"), None] {
        check_next(
            Some("Studio"),
            here,
            None,
            ApprovedNext::TestOnReview,
            false,
            false,
        );
    }
}
#[test]
fn approved_next_requires_review_without_a_valid_weekly_computer() {
    for computer in [None, Some("bad@name")] {
        check_next(
            computer,
            Some("Studio"),
            None,
            ApprovedNext::TestOnReview,
            false,
            false,
        );
    }
}

#[test]
fn approved_next_requires_review_while_weekly_learning_is_paused() {
    check_next(
        Some("Studio"),
        Some("Studio"),
        None,
        ApprovedNext::TestOnReview,
        false,
        true,
    );
}
#[test]
fn approved_next_does_not_promise_a_save_for_an_invalid_existing_record() {
    check_next(
        Some("Studio"),
        Some("Studio"),
        Some(voice_save::record::SaveRecord::Existing {
            repo: "/example/repo".into(),
            remote: "origin".into(),
            branch: "main".into(),
        }),
        ApprovedNext::TestsHere {
            saves: false,
            save_page: false,
        },
        false,
        false,
    );
}
#[test]
fn approved_next_names_the_save_page_flag_in_camel_case() {
    assert_eq!(
        serde_json::to_value(ApprovedNext::TestsHere {
            saves: false,
            save_page: true,
        })
        .unwrap(),
        serde_json::json!({"kind": "testsHere", "saves": false, "savePage": true})
    );
}
