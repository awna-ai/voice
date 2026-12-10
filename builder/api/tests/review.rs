//! Review against invented assistants and isolated Claude Code stubs.
use serde_json::json;
use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use voice_api::{dto::*, *};
use voice_build::report;
use voice_grow::{apply, diff, record::*, store::Store, text};
use voice_ingest::private::*;
static NEXT: AtomicUsize = AtomicUsize::new(0);
static CASES: Mutex<()> = Mutex::new(());
const PERMISSION: &str =
    "Voice needs your permission before it reads anything. Give it in the first step.";
const FIND: &str = "Voice couldn't find that assistant. Close it and open it again.";
const BUSY: &str =
    "Voice is already working on this assistant. Wait for it to finish, then try again.";
const GONE: &str =
    "That change isn't waiting for your answer any more. Close it and open it again.";
const PRIVATE: &str = "That looked personal or secret, so it wasn't kept. Leave out names and private details, then try again.";
struct Home {
    path: PathBuf,
    bin: PathBuf,
}
impl Home {
    fn new(agree: bool) -> Self {
        let path = std::env::temp_dir().join(format!(
            "pb-review-{}-{}",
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
        if agree {
            agree_consent_in(&path, slug()).unwrap();
        }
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
    fn stub(&self, apply: bool, transform: impl FnOnce(String) -> String) {
        let out = Command::new("python3")
            .args(["-c", "import sys; print(sys.executable)"])
            .output()
            .unwrap();
        assert!(out.status.success());
        let source = if apply {
            include_str!("../../grow/tests/fixtures/apply_stub.py")
        } else {
            include_str!("../../grow/tests/fixtures/refresh_stub.py")
        };
        let p = self.bin.join("claude");
        fs::write(
            &p,
            format!(
                "#!{} -I\n{}",
                String::from_utf8(out.stdout).unwrap().trim(),
                transform(source.into())
            ),
        )
        .unwrap();
        fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fn calls(&self) -> usize {
        (0..)
            .take_while(|n| self.bin.join(format!("stdin{n}")).exists())
            .count()
    }
    fn keep(&self) -> ReviewStatus {
        keep_answer_in(&self.path, answer()).unwrap()
    }
    fn draft(&self) -> Result<RefreshDrafted, Failure> {
        draft_refresh_in(&self.path, Some(self.bin.as_os_str()), &[], slug())
    }
    fn approve(&self, id: &str, approve: bool) -> Result<ReviewStatus, Failure> {
        answer_refresh_in(
            &self.path,
            RefreshAnswerRequest {
                slug: "wren".into(),
                id: id.into(),
                approve,
            },
        )
    }
    fn apply(
        &self,
        id: &str,
        progress: &mut dyn FnMut(BuildProgress),
    ) -> Result<RefreshApplied, Failure> {
        apply_refresh_in(
            &self.path,
            Some(self.bin.as_os_str()),
            &[],
            RefreshApplyRequest {
                slug: "wren".into(),
                id: id.into(),
            },
            progress,
        )
    }
    fn prepared(&self) -> String {
        self.built();
        self.keep();
        self.stub(false, |s| s);
        self.draft().unwrap().change.unwrap().id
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
fn answer() -> KeepAnswerRequest {
    KeepAnswerRequest {
        slug: "wren".into(),
        area: "scope".into(),
        situation: "Choose the next classroom activity.".into(),
        wanted: "Begin quietly before the group work.".into(),
        assistant_said: "".into(),
    }
}
fn safe<T: std::fmt::Debug>(h: &Home, r: Result<T, Failure>, expected: &str) {
    let m = r.unwrap_err().message;
    assert!(!m.contains(h.path.to_str().unwrap()), "home leaked: {m}");
    assert_eq!(m, expected);
}
#[test]
fn every_command_requires_permission_and_valid_slug_without_writes() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(false);
    for (s, e) in [("wren", PERMISSION), ("missing", FIND), ("../x", FIND)] {
        let req = || SlugRequest { slug: s.into() };
        let before = fs::read_dir(h.state("")).into_iter().flatten().count();
        safe(&h, show_report_in(&h.path, req()), e);
        safe(&h, review_status_in(&h.path, req()), e);
        let mut a = answer();
        a.slug = s.into();
        safe(&h, keep_answer_in(&h.path, a), e);
        safe(&h, draft_refresh_in(&h.path, None, &[], req()), e);
        safe(
            &h,
            answer_refresh_in(
                &h.path,
                RefreshAnswerRequest {
                    slug: s.into(),
                    id: "prop-no".into(),
                    approve: true,
                },
            ),
            e,
        );
        safe(
            &h,
            apply_refresh_in(
                &h.path,
                None,
                &[],
                RefreshApplyRequest {
                    slug: s.into(),
                    id: "prop-no".into(),
                },
                &mut |_| panic!("gate progress"),
            ),
            e,
        );
        assert_eq!(
            fs::read_dir(h.state("")).into_iter().flatten().count(),
            before
        );
    }
}
#[test]
fn report_maps_every_field_and_damage() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    assert_eq!(
        show_report_in(&h.path, slug()).unwrap(),
        ReportView {
            report: None,
            unreadable: false,
            growth: None
        }
    );
    write_private(&h.path, "wren", report::REPORT, b"broken").unwrap();
    assert!(show_report_in(&h.path, slug()).unwrap().unreadable);
    let r = report::Report {
        schema: report::SCHEMA.into(),
        built: "2026-10-24".into(),
        overall: report::Level::GettingThere,
        answered: 170,
        held: 31,
        test: Some(report::Test { right: 29, of: 31 }),
        areas: vec![report::Area {
            area: "scope".into(),
            level: report::Level::Thin,
            examples: 4,
            strengthen: vec![
                report::Strengthen::Interview,
                report::Strengthen::Claudeai,
                report::Strengthen::Time,
            ],
        }],
    };
    report::write(&h.path, "wren", &r).unwrap();
    let v = show_report_in(&h.path, slug()).unwrap();
    assert!(!v.unreadable);
    assert_eq!(
        v.report,
        Some(BuildReport {
            built: r.built,
            overall: ReportLevel::GettingThere,
            answered: 170,
            thin_below: 150,
            held_out: 31,
            test: Some(ReportTest { right: 29, of: 31 }),
            areas: vec![ReportArea {
                area: "scope".into(),
                level: ReportLevel::Thin,
                examples: 4,
                help: vec![
                    ReportHelp::Interview,
                    ReportHelp::Claudeai,
                    ReportHelp::Time
                ]
            }]
        })
    );
}
#[test]
fn keep_validates_and_saves_instruction_and_correction_under_one_lock() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    let mut a = answer();
    a.wanted = "  ".into();
    safe(
        &h,
        keep_answer_in(&h.path, a),
        "Say what was being decided and what you'd want, then keep it.",
    );
    for change in 0..3 {
        let mut a = answer();
        match change {
            0 => a.situation = "é".repeat(2001),
            1 => a.area = "unknown".into(),
            _ => a.area = "x".repeat(101),
        }
        safe(
            &h,
            keep_answer_in(&h.path, a),
            "Voice couldn't keep that answer. Check it and try again.",
        );
    }
    let mut a = answer();
    a.wanted = "My therapist asked about this.".into();
    safe(&h, keep_answer_in(&h.path, a), PRIVATE);
    assert_eq!(h.store().signals().unwrap().len(), 0);
    let status = h.keep();
    assert!(!status.built);
    assert_eq!(status.tests.waiting, 1);
    let mut a = answer();
    a.assistant_said = " Make it complicated. ".into();
    keep_answer_in(&h.path, a).unwrap();
    let signals = h.store().signals().unwrap();
    assert_eq!(signals[0].kind, SignalKind::Instruction);
    assert_eq!(signals[1].kind, SignalKind::Correction);
    assert_eq!(
        signals[1].persona_said.as_deref(),
        Some("Make it complicated.")
    );
    assert!(
        signals
            .iter()
            .all(|s| s.source.as_deref() == Some("review"))
    );
    let _lock = lock_existing_state(&h.path, "wren").unwrap();
    safe(&h, keep_answer_in(&h.path, answer()), BUSY);
}
#[test]
fn status_counts_latest_status_in_category_order() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.keep();
    let mut a = answer();
    a.area = "sequencing".into();
    keep_answer_in(&h.path, a).unwrap();
    h.keep();
    let store = h.store();
    let cases: Vec<_> = store.cases().unwrap().iter().cloned().collect();
    let mut c = cases[0].clone();
    c.status = Status::Active;
    store.append_case(&c).unwrap();
    let mut c = cases[1].clone();
    c.status = Status::Retired;
    store.append_case(&c).unwrap();
    let s = review_status_in(&h.path, slug()).unwrap();
    assert!(!s.built);
    assert_eq!(
        s.tests,
        TestCounts {
            waiting: 1,
            in_use: 1,
            retired: 1
        }
    );
    assert_eq!(
        s.by_area
            .iter()
            .map(|a| a.area.as_str())
            .collect::<Vec<_>>(),
        vec!["scope", "sequencing"]
    );
    assert_eq!(
        s.by_area[0].tests,
        TestCounts {
            waiting: 1,
            in_use: 1,
            retired: 0
        }
    );
    assert_eq!(s.by_area[1].tests.retired, 1);
}
#[test]
fn draft_maps_diff_and_refuses_second_draft_without_call() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.stub(false, |s| s);
    safe(&h, h.draft(), text::NOT_BUILT);
    h.built();
    assert!(h.draft().unwrap().change.is_none());
    assert_eq!(h.calls(), 0);
    h.keep();
    let d = h.draft().unwrap();
    let change = d.change.unwrap();
    assert!(!change.approved);
    assert_eq!(change.learned_from, 1);
    assert_eq!(change.drafted.len(), 10);
    let p = h.store().proposal(&change.id).unwrap().unwrap();
    assert_eq!(change.summary, p.summary);
    assert_eq!(change.points.len(), p.changes.len());
    for (point, c) in change.points.iter().zip(p.changes) {
        assert_eq!(point.why, c.why);
        assert_eq!(point.before, diff::removed_lines(&c.diff));
        assert_eq!(point.after, diff::added_lines(&c.diff));
    }
    safe(
        &h,
        h.draft(),
        "A change is already waiting for your answer. Approve or reject it first.",
    );
    assert_eq!(h.calls(), 1);
}
#[test]
fn answer_only_accepts_the_unanswered_waiting_change() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    let id = h.prepared();
    safe(&h, h.approve("prop-other", true), GONE);
    assert!(h.store().approvals().unwrap().is_empty());
    assert!(h.approve(&id, true).unwrap().change.unwrap().approved);
    safe(&h, h.approve(&id, true), GONE);
    let h = Home::new(true);
    let id = h.prepared();
    assert!(h.approve(&id, false).unwrap().change.is_none());
    let h = Home::new(true);
    let id = h.prepared();
    fs::write(h.dir().join("decisions.md"), "# changed\n").unwrap();
    safe(&h, h.approve(&id, true), GONE);
    assert!(h.store().approvals().unwrap().is_empty());
}
#[test]
fn apply_requires_approval_then_keeps_with_reason_progress_and_spend() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    let id = h.prepared();
    let calls = h.calls();
    safe(&h, h.apply(&id, &mut |_| {}), GONE);
    assert_eq!(h.calls(), calls);
    h.approve(&id, true).unwrap();
    let before = fs::read(h.dir().join("decisions.md")).unwrap();
    h.stub(true, |s| s);
    let mut lines = vec![];
    let done = h.apply(&id, &mut |p| lines.push(p)).unwrap();
    assert!(done.kept);
    assert_eq!(done.reason, text::KEEP_REASON);
    assert_ne!(fs::read(h.dir().join("decisions.md")).unwrap(), before);
    assert_eq!(
        lines.iter().map(|p| p.line.as_str()).collect::<Vec<_>>(),
        vec![
            "Testing your assistant as it is now on 1 test.",
            "Testing it with the change on 1 test.",
            "Checking the written answers against what you wanted."
        ]
    );
    assert!(
        lines
            .iter()
            .all(|p| p.spend.daily_cap_usd == 50.0 && p.spend.spent_usd >= 0.0)
    );
    assert!(done.spend.spent_usd > 0.0);
    assert!(review_status_in(&h.path, slug()).unwrap().change.is_none());
}
#[test]
fn undone_preserves_decisions_and_report_growth_matches_counts() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    let id = h.prepared();
    h.approve(&id, true).unwrap();
    h.stub(true, |s| {
        s.replace("Offer a smaller first step.", "Offer a huge first step.")
    });
    let before = fs::read(h.dir().join("decisions.md")).unwrap();
    let done = h.apply(&id, &mut |_| {}).unwrap();
    assert!(!done.kept);
    assert_eq!(fs::read(h.dir().join("decisions.md")).unwrap(), before);
    let id = {
        h.stub(false, |s| s.replace("reversible step", "flexible step"));
        h.draft().unwrap().change.unwrap().id
    };
    h.approve(&id, true).unwrap();
    h.stub(true, |s| s);
    assert!(h.apply(&id, &mut |_| {}).unwrap().kept);
    let r = report::Report {
        schema: report::SCHEMA.into(),
        built: "2026-01-01".into(),
        overall: report::Level::Thin,
        answered: 1,
        held: 0,
        test: None,
        areas: vec![],
    };
    report::write(&h.path, "wren", &r).unwrap();
    let g = apply::growth_counts(&h.store(), Some(&r.built))
        .unwrap()
        .unwrap();
    assert_eq!(
        show_report_in(&h.path, slug()).unwrap().growth,
        Some(GrowthCounts {
            kept: g.kept as u32,
            undone: g.undone as u32,
            passing: g.passing as u32,
            of: g.of as u32
        })
    );
    assert_eq!((g.kept, g.undone), (1, 1));
}
#[test]
fn apply_rechecks_permission_after_open_and_before_calls() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    let id = h.prepared();
    h.approve(&id, true).unwrap();
    let state = h.state("");
    h.stub(true, |s| {
        s.replace(
            "print(\"2.1.292 (Claude Code)\")",
            &format!(
                "os.remove({:?})\n        print(\"2.1.292 (Claude Code)\")",
                state.join("consent.json").to_str().unwrap()
            ),
        )
    });
    let before = fs::read(h.dir().join("decisions.md")).unwrap();
    let calls = h.calls();
    safe(&h, h.apply(&id, &mut |_| {}), PERMISSION);
    assert_eq!(h.calls(), calls);
    assert_eq!(fs::read(h.dir().join("decisions.md")).unwrap(), before);
}
#[test]
fn apply_cap_is_a_safe_sentence() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    let id = h.prepared();
    h.approve(&id, true).unwrap();
    h.stub(true, |s| s);
    let today = voice_agent::ledger::local_day(std::time::SystemTime::now());
    let row = json!({"at":format!("{today}T12:00:00Z"),"id":"seed","day":today,"agent":"claude","step":"label","model":"sonnet","outcome":"success","seconds":1,"input_tokens":0,"output_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"cost_usd":49.0,"cost_from":"reported"});
    write_private(&h.path, "wren", "runs.jsonl", format!("{row}\n").as_bytes()).unwrap();
    safe(
        &h,
        h.apply(&id, &mut |_| {}),
        "Today's spending limit for this assistant is reached: about $49.00 of $50.00, as Claude Code estimates it. Run the build again tomorrow to carry on.",
    );
}
#[test]
fn dtos_use_camel_case_and_requests_reject_unknown_fields() {
    assert_eq!(
        serde_json::to_value(ReportLevel::GettingThere).unwrap(),
        "gettingThere"
    );
    assert_eq!(
        serde_json::to_value(TestCounts {
            waiting: 1,
            in_use: 2,
            retired: 3
        })
        .unwrap()["inUse"],
        2
    );
    let a = serde_json::to_value(answer()).unwrap();
    assert_eq!(a["assistantSaid"], "");
    let mut a = a;
    a["extra"] = json!(true);
    assert!(serde_json::from_value::<KeepAnswerRequest>(a).is_err());
    assert!(
        serde_json::from_value::<RefreshAnswerRequest>(
            json!({"slug":"wren","id":"prop-a","approve":true,"extra":1})
        )
        .is_err()
    );
    assert!(
        serde_json::from_value::<RefreshApplyRequest>(
            json!({"slug":"wren","id":"prop-a","extra":1})
        )
        .is_err()
    );
    let view = serde_json::to_value(BuildReport {
        built: "2026-10-24".into(),
        overall: ReportLevel::Thin,
        answered: 1,
        thin_below: 150,
        held_out: 2,
        test: None,
        areas: vec![],
    })
    .unwrap();
    assert_eq!(view["heldOut"], 2);
    assert_eq!(view["thinBelow"], 150);
    let status = serde_json::to_value(ReviewStatus {
        built: true,
        areas: vec![],
        tests: TestCounts {
            waiting: 0,
            in_use: 0,
            retired: 0,
        },
        by_area: vec![],
        change: None,
    })
    .unwrap();
    assert_eq!(status["byArea"], json!([]));
    let change = serde_json::to_value(RefreshChange {
        id: "prop-a".into(),
        drafted: "2026-10-24".into(),
        summary: "A smaller step.".into(),
        points: vec![],
        learned_from: 3,
        approved: false,
    })
    .unwrap();
    assert_eq!(change["learnedFrom"], 3);
    assert!(serde_json::from_value::<SlugRequest>(json!({"slug":"wren","extra":true})).is_err());
}

#[test]
fn missing_decisions_means_no_waiting_change_for_answer_and_apply() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    let id = h.prepared();
    fs::remove_file(h.dir().join("decisions.md")).unwrap();
    safe(&h, h.approve(&id, true), GONE);
    assert!(h.store().approvals().unwrap().is_empty());
}
#[test]
fn missing_decisions_means_no_waiting_change_for_apply() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    let id = h.prepared();
    h.approve(&id, true).unwrap();
    fs::remove_file(h.dir().join("decisions.md")).unwrap();
    let calls = h.calls();
    safe(&h, h.apply(&id, &mut |_| {}), GONE);
    assert_eq!(h.calls(), calls);
}

#[test]
fn apply_refuses_forgotten_state_between_check_and_open_without_calls() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    let id = h.prepared();
    h.approve(&id, true).unwrap();
    let state = h.state("");
    h.stub(true,|s|s.replace("print(\"2.1.292 (Claude Code)\")",&format!("import shutil\n        shutil.rmtree({:?})\n        print(\"2.1.292 (Claude Code)\")",state.to_str().unwrap())));
    let before = fs::read(h.dir().join("decisions.md")).unwrap();
    let calls = h.calls();
    safe(&h, h.apply(&id, &mut |_| {}), PERMISSION);
    assert_eq!(h.calls(), calls);
    assert_eq!(fs::read(h.dir().join("decisions.md")).unwrap(), before);
    assert!(!h.path.join(".claude/state/wren").exists());
}

#[test]
fn draft_refuses_forgotten_state_between_check_and_open_without_calls() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.built();
    h.keep();
    h.stub(false,|s|s.replace("print(\"2.1.292 (Claude Code)\")",&format!("import shutil\n        shutil.rmtree({:?})\n        print(\"2.1.292 (Claude Code)\")",h.state("").to_str().unwrap())));
    safe(&h, h.draft(), PERMISSION);
    assert_eq!(h.calls(), 0);
    assert!(!h.path.join(".claude/state/wren").exists());
}

const FOLDER_KEPT_HOME: &str = "Nothing was sent. This step uses your assistant's own folder, which you keep on your own machines, and the provider for this step, Claude, through your own Claude Code, sends what it's given to Anthropic. To let it go there, run: voice ceilings set <assistant folder> crew-folder anthropic To run it without the data leaving your machines, set up a model server with `voice self-hosted set`.";

fn keep_folder_local(member: &std::path::Path) {
    let path = member.join("member.json");
    let mut settings: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    settings["ceilings"] = json!({"crew-folder": "local-only"});
    fs::write(path, serde_json::to_vec(&settings).unwrap()).unwrap();
}

#[test]
fn draft_refresh_honors_the_members_local_folder_ceiling() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.built();
    h.keep();
    h.stub(false, |s| s);
    keep_folder_local(&h.dir());
    safe(&h, h.draft(), FOLDER_KEPT_HOME);
    assert_eq!(h.calls(), 0);
    assert!(!h.state("runs.jsonl").exists());
}

#[test]
fn apply_refresh_honors_the_members_local_folder_ceiling() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    let id = h.prepared();
    h.approve(&id, true).unwrap();
    h.stub(true, |s| s);
    keep_folder_local(&h.dir());
    let calls = h.calls();
    let ledger = fs::read(h.state("runs.jsonl")).unwrap();
    safe(&h, h.apply(&id, &mut |_| {}), FOLDER_KEPT_HOME);
    assert_eq!(h.calls(), calls);
    assert_eq!(fs::read(h.state("runs.jsonl")).unwrap(), ledger);
}

#[cfg(feature = "claude-subscription")]
#[test]
fn subscription_refresh_reports_usage_in_both_flows() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.built();
    h.keep();
    h.stub(false, |s| s.replace("api_key", "claude.ai"));
    let drafted = h.draft().unwrap();
    assert_eq!(
        drafted.spend.usage.as_deref(),
        Some("Today, 1 call to Claude and about 1 thousand tokens, on your Claude subscription.")
    );
    let id = drafted.change.unwrap().id;
    h.approve(&id, true).unwrap();
    h.stub(true, |s| s.replace("api_key", "claude.ai"));
    let mut progress = vec![];
    let applied = h.apply(&id, &mut |p| progress.push(p)).unwrap();
    assert_eq!(
        applied.spend.usage.as_deref(),
        Some("Today, 4 calls to Claude and about 4 thousand tokens, on your Claude subscription.")
    );
    assert_eq!(progress[0].spend.usage, drafted.spend.usage);
    assert_eq!(
        progress.last().unwrap().spend.usage.as_deref(),
        Some("Today, 3 calls to Claude and about 3 thousand tokens, on your Claude subscription.")
    );
}

#[cfg(feature = "claude-subscription")]
#[test]
fn subscription_refresh_ignores_daily_limit() {
    let _case = CASES.lock().unwrap_or_else(|p| p.into_inner());
    for method in ["claude.ai", "api_key"] {
        let h = Home::new(true);
        h.built();
        h.keep();
        h.stub(false, |s| s.replace("api_key", method));
        voice_ingest::private::write_private(
            &h.path,
            "wren",
            "limit.json",
            br#"{"daily_usd":1,"call_usd":0.5}"#,
        )
        .unwrap();
        voice_ingest::private::write_private(&h.path, "wren", "runs.jsonl", format!("{}\n", serde_json::json!({"day":voice_agent::ledger::local_day(std::time::SystemTime::now()),"cost_usd":2})).as_bytes()).unwrap();
        let result = h.draft();
        if method == "claude.ai" {
            result.unwrap();
            assert_eq!(h.calls(), 1);
        } else {
            assert_eq!(
                result.unwrap_err().message,
                "Today's spending limit for this assistant is reached: about $2.00 of $1.00, as Claude Code estimates it. Run the build again tomorrow to carry on."
            );
            assert_eq!(h.calls(), 0);
        }
    }
}

#[cfg(feature = "claude-subscription")]
#[test]
fn subscription_refresh_apply_ignores_daily_limit() {
    let _case = CASES.lock().unwrap_or_else(|p| p.into_inner());
    for method in ["claude.ai", "api_key"] {
        let h = Home::new(true);
        let id = h.prepared();
        h.approve(&id, true).unwrap();
        h.stub(true, |s| s.replace("api_key", method));
        voice_ingest::private::write_private(
            &h.path,
            "wren",
            "limit.json",
            br#"{"daily_usd":1,"call_usd":0.5}"#,
        )
        .unwrap();
        voice_ingest::private::write_private(&h.path, "wren", "runs.jsonl", format!("{}\n", json!({"day":voice_agent::ledger::local_day(std::time::SystemTime::now()),"cost_usd":2})).as_bytes()).unwrap();
        let before = h.calls();
        let result = h.apply(&id, &mut |_| {});
        if method == "claude.ai" {
            result.unwrap();
            assert!(h.calls() > before);
        } else {
            assert_eq!(
                result.unwrap_err().message,
                "Today's spending limit for this assistant is reached: about $2.00 of $1.00, as Claude Code estimates it. Run the build again tomorrow to carry on."
            );
            assert_eq!(h.calls(), before);
        }
    }
}

impl Home {
    fn practice_stub(&self) {
        self.stub(false, |_| {
            include_str!("../../grow/tests/fixtures/practice_stub.py").into()
        });
    }
    fn practice(&self) -> Result<Option<String>, Failure> {
        voice_api::review::practice_draft_in(&self.path, Some(self.bin.as_os_str()), &[], slug())
    }
    fn practice_tables(&self) {
        self.built();
        fs::write(self.dir().join("decisions.md"), "# Decisions\n\n| Category | High | Medium | Low | Live |\n| --- | --- | --- | --- | --- |\n| scope | 8/10 | — | — | no |\n| sequencing | 8/10 | — | — | no |\n| unknown-kind | 8/10 | — | — | no |\n").unwrap();
    }
}
#[test]
fn practice_requires_consent_and_valid_slug_without_calling_or_writing() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(false);
    h.practice_stub();
    for (name, expected) in [("wren", PERMISSION), ("../x", FIND)] {
        safe(
            &h,
            voice_api::review::practice_draft_in(
                &h.path,
                Some(h.bin.as_os_str()),
                &[],
                SlugRequest { slug: name.into() },
            ),
            expected,
        );
        assert_eq!(h.calls(), 0);
        assert!(!h.state("growth/practice-round.json").exists());
    }
}
#[test]
fn practice_refuses_waiting_round_without_calling_or_writing() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.practice_tables();
    h.practice_stub();
    let drafted = json!({"questions":[{"n":1,"header":"scope","question":"Which task comes first?","options":[{"label":"Read"},{"label":"Discuss"}]}]});
    voice_grow::practice::open(
        &h.store(),
        drafted.as_object().unwrap(),
        &["scope".into()],
        "2026-03-02T09:30:00Z",
    )
    .unwrap();
    let path = h.state("growth/practice-round.json");
    let before = fs::read(&path).unwrap();
    safe(
        &h,
        h.practice(),
        "A practice round is already waiting for answers, so Voice didn't draft another.",
    );
    assert_eq!(h.calls(), 0);
    assert_eq!(fs::read(path).unwrap(), before);
}
#[test]
fn practice_empty_kinds_returns_without_a_model_call() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.built();
    h.practice_stub();
    assert_eq!(h.practice().unwrap(), None);
    assert_eq!(h.calls(), 0);
    assert!(!h.state("growth/practice-round.json").exists());
}
#[test]
fn practice_opens_questions_in_the_order_the_model_drafted() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.practice_tables();
    h.practice_stub();
    let result = h.practice().unwrap();
    assert_eq!(h.calls(), 1);
    let id = result.unwrap();
    let round = voice_grow::practice::read(&h.store()).unwrap().unwrap();
    assert_eq!(round.round, id);
    assert_eq!(
        round
            .questions
            .iter()
            .map(|q| q.kind.as_str())
            .collect::<Vec<_>>(),
        vec!["sequencing", "scope"]
    );
    assert_eq!(round.questions.len(), 2);
    assert!(round.answer.is_none());
    assert!(round.closed.is_none());
    assert_eq!(
        fs::metadata(h.state("growth/practice-round.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
}
#[test]
fn practice_rejects_two_bad_drafts_without_saving_a_round() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.practice_tables();
    h.practice_stub();
    fs::write(h.bin.join("bad"), b"bad").unwrap();
    safe(
        &h,
        h.practice(),
        "Claude's practice questions didn't fit, twice, so no round was saved.",
    );
    assert_eq!(h.calls(), 2);
    assert!(!h.state("growth/practice-round.json").exists());
}
#[test]
fn practice_missing_decisions_asks_to_build_without_a_model_call() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.practice_stub();
    safe(
        &h,
        h.practice(),
        "Build the assistant first: there's nothing to practise yet.",
    );
    assert_eq!(h.calls(), 0);
    assert!(!h.state("growth/practice-round.json").exists());
}
#[test]
fn practice_maps_round_errors_after_the_model_call() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    for (mode, expected) in [
        (
            "waiting",
            "A practice round is already waiting for answers, so Voice didn't draft another.",
        ),
        (
            "damaged",
            "Voice couldn't save the new practice round, so none is waiting.",
        ),
        (
            "save",
            "Voice couldn't save the new practice round, so none is waiting.",
        ),
    ] {
        let h = Home::new(true);
        h.practice_tables();
        let round_path = h.state("growth/practice-round.json");
        let after = if mode == "waiting" {
            let drafted = json!({"questions":[{"n":1,"header":"scope","question":"Which task comes first?","options":[{"label":"Read"},{"label":"Discuss"}]}]});
            voice_grow::practice::open(
                &h.store(),
                drafted.as_object().unwrap(),
                &["scope".into()],
                "2026-03-02T09:30:00Z",
            )
            .unwrap();
            let bytes = fs::read(&round_path).unwrap();
            fs::remove_file(&round_path).unwrap();
            Some(bytes)
        } else if mode == "damaged" {
            Some(b"damaged".to_vec())
        } else {
            None
        };
        if let Some(bytes) = &after {
            fs::write(h.bin.join("after-round"), bytes).unwrap();
        }
        h.stub(false, |_| {
            let action = if mode == "save" {
                "    os.chmod(os.path.join(HERE, '../.claude/state/wren/growth'), 0o500)\n"
            } else {
                "    with open(os.path.join(HERE, 'after-round'), 'rb') as source:\n        data = source.read()\n    target = os.path.join(HERE, '../.claude/state/wren/growth/practice-round.json')\n    with open(target, 'wb') as dest:\n        dest.write(data)\n    os.chmod(target, 0o600)\n"
            };
            include_str!("../../grow/tests/fixtures/practice_stub.py").replace("    questions =", &format!("{action}    questions ="))
        });
        fs::create_dir_all(h.state("growth")).unwrap();
        fs::set_permissions(h.state("growth"), fs::Permissions::from_mode(0o700)).unwrap();
        let result = h.practice();
        fs::set_permissions(h.state("growth"), fs::Permissions::from_mode(0o700)).unwrap();
        safe(&h, result, expected);
        assert_eq!(h.calls(), 1);
        if let Some(bytes) = after {
            assert_eq!(fs::read(round_path).unwrap(), bytes);
        } else {
            assert!(!round_path.exists());
        }
    }
}

const NO_SERVER: &str = "This assistant is set to use a model server, but none is set up for it. Set one up with `voice self-hosted set`, then try again.";

struct FakeServer {
    dir: PathBuf,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}
impl FakeServer {
    fn new(h: &Home, fixture: &str) -> Self {
        let dir = h.path.join("server");
        fs::create_dir(&dir).unwrap();
        let stub = dir.join(fixture);
        fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../grow/tests/fixtures")
                .join(fixture),
            &stub,
        )
        .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        voice_agent::self_hosted::Server::new(
            &format!("http://{}", listener.local_addr().unwrap()),
            "qwen3:8b",
            false,
        )
        .unwrap()
        .save(&h.path, "wren")
        .unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let worker = thread::spawn(move || {
            while !stopping.load(Ordering::Relaxed) {
                let mut socket = match listener.accept() {
                    Ok((socket, _)) => socket,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    Err(e) => panic!("{e}"),
                };
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut bytes = vec![];
                loop {
                    let mut b = [0];
                    socket.read_exact(&mut b).unwrap();
                    bytes.push(b[0]);
                    if bytes.ends_with(b"\r\n\r\n") {
                        break;
                    }
                }
                let headers = String::from_utf8(bytes).unwrap().to_ascii_lowercase();
                assert!(headers.starts_with("post /v1/chat/completions "));
                let length: usize = headers
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length:"))
                    .unwrap()
                    .trim()
                    .parse()
                    .unwrap();
                let mut body = vec![0; length];
                socket.read_exact(&mut body).unwrap();
                let request: serde_json::Value = serde_json::from_slice(&body).unwrap();
                let prompt = request["messages"][1]["content"].as_str().unwrap();
                let mut child = Command::new("python3")
                    .arg("-I")
                    .arg(&stub)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .spawn()
                    .unwrap();
                child
                    .stdin
                    .take()
                    .unwrap()
                    .write_all(prompt.as_bytes())
                    .unwrap();
                let output = child.wait_with_output().unwrap();
                assert!(output.status.success());
                let reply: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
                let body = json!({"choices":[{"message":{"content":reply["structured_output"].to_string()},"finish_reason":"stop"}]}).to_string();
                write!(
                    socket,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        Self {
            dir,
            stop,
            worker: Some(worker),
        }
    }
    fn calls(&self) -> usize {
        (0..)
            .take_while(|n| self.dir.join(format!("stdin{n}")).exists())
            .count()
    }
}
impl Drop for FakeServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let result = self.worker.take().unwrap().join();
        if !thread::panicking() {
            result.unwrap();
        }
    }
}
impl Home {
    fn set_provider(&self, provider: Option<&str>) {
        let path = self.dir().join("member.json");
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        match provider {
            Some(provider) => {
                value["provider"] = json!(provider);
            }
            None => {
                value.as_object_mut().unwrap().remove("provider");
            }
        }
        fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
    }
    fn marker_stub(&self) {
        self.stub(false, |s| {
            s.replace(
                "def main():\n",
                "def main():\n    open(os.path.join(HERE, 'ran'), 'w').close()\n",
            )
        });
    }
    fn backtest(&self) -> Result<RefreshDrafted, Failure> {
        voice_api::review::backtest_refresh_in(&self.path, Some(self.bin.as_os_str()), &[], slug())
    }
}

#[test]
fn model_server_runs_the_whole_loop_without_claude() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    for provider in [Some("self-hosted"), None] {
        let h = Home::new(true);
        h.set_provider(provider);
        h.built();
        h.keep();
        let server = FakeServer::new(&h, "refresh_stub.py");
        let drafted = h.draft();
        assert!(drafted.is_ok(), "{drafted:?}");
        let drafted = drafted.unwrap();
        assert_eq!(drafted.spend.usage, None);
        let id = drafted.change.unwrap().id;
        assert!(server.calls() >= 1);
        drop(server);
        fs::remove_dir_all(h.path.join("server")).unwrap();
        h.approve(&id, true).unwrap();
        let before = fs::read(h.dir().join("decisions.md")).unwrap();
        let server = FakeServer::new(&h, "apply_stub.py");
        let applied = h.apply(&id, &mut |_| {});
        assert!(applied.is_ok(), "{applied:?}");
        let applied = applied.unwrap();
        assert!(applied.kept);
        assert_eq!(applied.reason, text::KEEP_REASON);
        assert_ne!(fs::read(h.dir().join("decisions.md")).unwrap(), before);
        assert!(server.calls() >= 1);
    }
}

#[test]
fn model_server_practices_without_claude() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.set_provider(None);
    h.practice_tables();
    let server = FakeServer::new(&h, "practice_stub.py");
    let result = h.practice();
    assert!(result.is_ok(), "{result:?}");
    assert!(result.unwrap().is_some());
    assert_eq!(server.calls(), 1);
}

#[test]
fn model_server_backtests_without_claude() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.set_provider(Some("self-hosted"));
    h.built();
    let member = voice_core::member::read_member(&h.dir().join("member.json")).unwrap();
    fs::write(
        h.dir().join("decisions.md"),
        voice_build::draft::filled_template(&member),
    )
    .unwrap();
    let filters = voice_ingest::filters::Filters::compile(&member.filters).unwrap();
    for i in 0..voice_build::build::MIN_HELD {
        let input = json!({"kind":"correction", "area":"scope",
            "situation":format!("Test {i}: a student asks to move a quiz."),
            "wanted":format!("EXPECTED-{i} offer a smaller make-up slot in the same week."),
            "source":"review-report"});
        voice_grow::keep::keep(
            &h.store(),
            &member,
            &filters,
            input.to_string().as_bytes(),
            &format!("2026-03-04T10:{i:02}:00Z"),
        )
        .unwrap();
    }
    let server = FakeServer::new(&h, "backtest_stub.py");
    let result = h.backtest();
    assert!(result.is_ok(), "{result:?}");
    assert!(server.calls() >= 1);
}

#[test]
fn chosen_model_server_never_checks_or_runs_claude() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.set_provider(Some("self-hosted"));
    h.built();
    h.keep();
    h.marker_stub();
    let server = FakeServer::new(&h, "refresh_stub.py");
    let result = h.draft();
    assert!(result.is_ok(), "{result:?}");
    assert!(server.calls() >= 1);
    assert!(!h.bin.join("ran").exists());
    assert_eq!(h.calls(), 0);
}

#[test]
fn chosen_model_server_without_a_server_refuses_every_step_without_claude() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.built();
    h.keep();
    h.marker_stub();
    h.set_provider(Some("self-hosted"));
    safe(&h, h.draft(), NO_SERVER);
    safe(&h, h.backtest(), NO_SERVER);
    safe(&h, h.practice(), NO_SERVER);
    assert_eq!(h.calls(), 0);
    assert!(!h.bin.join("ran").exists());
    h.set_provider(Some("claude-code"));
    let id = h.draft().unwrap().change.unwrap().id;
    h.approve(&id, true).unwrap();
    fs::remove_file(h.bin.join("ran")).unwrap();
    let calls = h.calls();
    h.set_provider(Some("self-hosted"));
    safe(&h, h.apply(&id, &mut |_| {}), NO_SERVER);
    assert_eq!(h.calls(), calls);
    assert!(!h.bin.join("ran").exists());
}

#[test]
fn chosen_claude_is_not_replaced_by_a_server() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.set_provider(Some("claude-code"));
    h.built();
    h.keep();
    let server = FakeServer::new(&h, "refresh_stub.py");
    safe(&h, h.draft(), voice_agent::text::NOT_INSTALLED);
    assert_eq!(server.calls(), 0);
}

#[test]
fn absent_provider_with_claude_found_still_drafts_on_claude() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.set_provider(None);
    h.built();
    h.keep();
    h.stub(false, |s| s);
    let server = FakeServer::new(&h, "refresh_stub.py");
    let result = h.draft();
    assert!(result.is_ok(), "{result:?}");
    assert!(h.calls() >= 1);
    assert_eq!(server.calls(), 0);
}

#[test]
fn unknown_provider_is_refused_before_any_call() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.set_provider(Some("openai"));
    h.built();
    h.marker_stub();
    let server = FakeServer::new(&h, "refresh_stub.py");
    safe(&h, h.draft(), FIND);
    assert_eq!(server.calls(), 0);
    assert!(!h.bin.join("ran").exists());
}

#[test]
fn no_provider_no_claude_no_server_says_claude_code_was_not_found() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.set_provider(None);
    h.built();
    h.keep();
    safe(&h, h.draft(), voice_agent::text::NOT_INSTALLED);
}

#[test]
fn chosen_claude_with_no_claude_and_no_server_says_not_found() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.set_provider(Some("claude-code"));
    h.built();
    h.keep();
    safe(&h, h.draft(), voice_agent::text::NOT_INSTALLED);
}

#[test]
fn no_provider_signed_out_claude_never_falls_back_to_the_server() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.set_provider(None);
    h.built();
    h.keep();
    h.stub(false, |s| {
        let signed_out = s.replace("\"loggedIn\": True", "\"loggedIn\": False");
        assert_ne!(signed_out, s);
        signed_out
    });
    let server = FakeServer::new(&h, "refresh_stub.py");
    safe(&h, h.draft(), voice_agent::text::SIGNED_OUT);
    assert_eq!(server.calls(), 0);
}

#[test]
fn no_provider_found_claude_whose_profile_fails_never_falls_back_to_the_server() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.set_provider(None);
    h.built();
    h.keep();
    h.stub(false, |s| s);
    let server = FakeServer::new(&h, "refresh_stub.py");
    let profile = voice_agent::claude::profile_folder(&h.path);
    fs::create_dir_all(profile.parent().unwrap()).unwrap();
    fs::write(&profile, b"").unwrap();
    let message = h.draft().unwrap_err().message;
    assert_ne!(message, NO_SERVER);
    assert_eq!(message, voice_agent::text::PROFILE_FAILED);
    assert_eq!(server.calls(), 0);
    assert_eq!(h.calls(), 0);
}

#[test]
fn model_server_refresh_failure_names_the_model_server() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.set_provider(Some("self-hosted"));
    h.built();
    h.keep();
    let server = FakeServer::new(&h, "refresh_stub.py");
    fs::write(server.dir.join("plan.json"), br#"{"0":"bad","1":"bad"}"#).unwrap();
    let error = h.draft().unwrap_err();
    assert_eq!(
        error.message,
        "Your model server's draft didn't fit, twice, so nothing was saved. Try again."
    );
    assert_eq!(server.calls(), 2);
}

#[test]
fn mixed_refresh_failure_names_the_routed_model_server() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.set_provider(Some("claude-code"));
    h.built();
    h.keep();
    h.stub(false, |s| s);
    keep_folder_local(&h.dir());
    let server = FakeServer::new(&h, "refresh_stub.py");
    fs::write(server.dir.join("plan.json"), br#"{"0":"bad","1":"bad"}"#).unwrap();
    let error = h.draft().unwrap_err();
    assert_eq!(
        error.message,
        "Your model server's draft didn't fit, twice, so nothing was saved. Try again."
    );
    assert!(!error.message.contains("Claude"));
    assert_eq!(server.calls(), 2);
    assert_eq!(h.calls(), 0);
}

#[test]
fn local_only_refresh_with_no_new_cases_needs_no_route() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.set_provider(Some("claude-code"));
    h.built();
    h.stub(false, |s| s);
    keep_folder_local(&h.dir());
    let result = h.draft();
    assert!(result.is_ok(), "{result:?}");
    assert!(result.unwrap().change.is_none());
    assert_eq!(h.calls(), 0);
}

#[test]
fn mixed_practice_failure_names_the_routed_model_server() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.set_provider(Some("claude-code"));
    h.practice_tables();
    h.stub(false, |s| s);
    keep_folder_local(&h.dir());
    let server = FakeServer::new(&h, "practice_stub.py");
    fs::write(server.dir.join("bad"), b"").unwrap();
    let error = h.practice().unwrap_err();
    assert!(error.message.starts_with("Your model server"), "{error:?}");
    assert!(!error.message.contains("Claude"));
    assert_eq!(server.calls(), 2);
    assert_eq!(h.calls(), 0);
}

#[test]
fn mixed_backtest_failure_names_the_routed_model_server() {
    let _serial = CASES.lock().unwrap_or_else(|p| p.into_inner());
    let h = Home::new(true);
    h.set_provider(Some("claude-code"));
    h.built();
    h.stub(false, |s| s);
    keep_folder_local(&h.dir());
    let member = voice_core::member::read_member(&h.dir().join("member.json")).unwrap();
    fs::write(
        h.dir().join("decisions.md"),
        voice_build::draft::filled_template(&member),
    )
    .unwrap();
    let filters = voice_ingest::filters::Filters::compile(&member.filters).unwrap();
    for i in 0..voice_build::build::MIN_HELD {
        let input = json!({"kind":"correction", "area":"scope",
            "situation":format!("Test {i}: a student asks to move a quiz."),
            "wanted":format!("EXPECTED-{i} offer a smaller make-up slot in the same week."),
            "source":"review-report"});
        voice_grow::keep::keep(
            &h.store(),
            &member,
            &filters,
            input.to_string().as_bytes(),
            &format!("2026-03-04T10:{i:02}:00Z"),
        )
        .unwrap();
    }
    let server = FakeServer::new(&h, "backtest_stub.py");
    fs::write(
        server.dir.join("plan.json"),
        br#"{"0":"bad_confidence","1":"bad_confidence"}"#,
    )
    .unwrap();
    let error = h.backtest().unwrap_err();
    assert!(error.message.starts_with("Your model server"), "{error:?}");
    assert!(!error.message.contains("Claude"));
    assert_eq!(server.calls(), 2);
    assert_eq!(h.calls(), 0);
}
