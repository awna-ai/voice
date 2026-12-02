#[path = "../../grow/tests/common/waiting_fixture.rs"]
mod fixture;
use fixture::*;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    process::{Command, Output},
};
use voice_grow::record::{Decision, GivenBy};
fn run(f: &Fixture, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_voice"))
        .env("HOME", &f.home)
        .args(args)
        .output()
        .unwrap()
}
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}
#[test]
fn show_prints_the_waiting_change_and_answer_commands() {
    let f = Fixture::new();
    f.write(&f.value());
    let out = run(&f, &["growth", "show", f.dir.to_str().unwrap()]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let shown = text(&out.stdout);
    for expected in [
        &f.proposal.id,
        &f.proposal.summary,
        "voice growth answer",
        "approve",
        "decline",
    ] {
        assert!(shown.contains(expected), "{shown}");
    }
    assert_eq!(
        shown,
        format!(
            "This change is waiting for your answer; nothing has changed yet.\nChange drafted 2026-03-04 ({})\n{}\n{}\nvoice growth answer {} {} approve\nvoice growth answer {} {} decline\n",
            f.proposal.id,
            f.proposal.summary,
            f.path()
                .with_file_name(format!("{}.json", f.proposal.id))
                .display(),
            f.dir.display(),
            f.proposal.id,
            f.dir.display(),
            f.proposal.id
        )
    );
}
#[test]
fn answer_approves_as_subject_with_a_private_note() {
    let f = Fixture::new();
    f.write(&f.value());
    voice_ingest::private::write_private_at(
        &f.home,
        "wren",
        None,
        "note.json",
        br#"{"note":"  A good first step.  "}"#,
    )
    .unwrap();
    let out = run(
        &f,
        &[
            "growth",
            "answer",
            f.dir.to_str().unwrap(),
            &f.proposal.id,
            "approve",
            "--note-file",
            "note.json",
        ],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let approvals = f.store().approvals().unwrap();
    assert_eq!(approvals.len(), 1);
    assert_eq!(approvals[0].decision, Decision::Approved);
    assert_eq!(approvals[0].role, GivenBy::Subject);
    assert_eq!(approvals[0].note.as_deref(), Some("A good first step."));
    assert!(text(&out.stdout).contains("voice refresh apply"));
}
#[test]
fn stale_base_exits_three() {
    let f = Fixture::new();
    f.write(&f.value());
    f.move_base();
    let out = run(
        &f,
        &[
            "growth",
            "answer",
            f.dir.to_str().unwrap(),
            &f.proposal.id,
            "approve",
        ],
    );
    assert_eq!(out.status.code(), Some(3), "{}", text(&out.stderr));
    assert!(text(&out.stderr).contains("kept answers stay"));
    assert!(f.store().approvals().unwrap().is_empty());
}
#[test]
fn unsafe_mode_exits_one_and_explains_the_required_mode() {
    let f = Fixture::new();
    f.write(&f.value());
    fs::set_permissions(f.path(), fs::Permissions::from_mode(0o644)).unwrap();
    let before = fs::read(f.path()).unwrap();
    let out = run(
        &f,
        &[
            "growth",
            "answer",
            f.dir.to_str().unwrap(),
            &f.proposal.id,
            "approve",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
    assert!(text(&out.stderr).contains("only you may read or change it: mode 0600"));
    assert_eq!(fs::read(f.path()).unwrap(), before);
}

#[test]
fn refresh_note_validates_the_name_before_locking_state() {
    let f = Fixture::new();
    fs::remove_dir_all(f.home.join(".claude/state/wren")).unwrap();
    let out = run(
        &f,
        &[
            "refresh",
            "approve",
            f.dir.to_str().unwrap(),
            &f.proposal.id,
            "--note",
            "../note.json",
        ],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out.stderr).contains("a file here is NAME or FOLDER/NAME"),
        "{}",
        text(&out.stderr)
    );
}

#[test]
fn pause_then_resume_weekly_learning_on_this_computer() {
    let f = Fixture::new();
    let path = f.home.join(".claude/voice/weekly-learning-paused");
    let paused = run(&f, &["growth", "pause"]);
    assert_eq!(paused.status.code(), Some(0), "{}", text(&paused.stderr));
    assert_eq!(
        text(&paused.stdout),
        "Weekly learning is paused on this computer. Voice won't draft changes here until you run voice growth resume.\n"
    );
    assert!(path.is_file());
    let resumed = run(&f, &["growth", "resume"]);
    assert_eq!(resumed.status.code(), Some(0), "{}", text(&resumed.stderr));
    assert_eq!(
        text(&resumed.stdout),
        "Weekly learning is on again on this computer. Voice drafts at most one change a week for each assistant whose settings name this computer.\n"
    );
    assert!(!path.exists());
}

#[test]
fn resume_weekly_learning_removes_an_existing_pause() {
    let f = Fixture::new();
    let dir = f.home.join(".claude/voice");
    fs::create_dir(&dir).unwrap();
    let path = dir.join("weekly-learning-paused");
    fs::write(&path, b"").unwrap();
    let out = run(&f, &["growth", "resume"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(
        text(&out.stdout),
        "Weekly learning is on again on this computer. Voice drafts at most one change a week for each assistant whose settings name this computer.\n"
    );
    assert!(!path.exists());
}
