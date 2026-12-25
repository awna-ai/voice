use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};
use voice_api::dto::SlugRequest;
use voice_core::crew::{Decisions, NewMember, new_member_embedded};
use voice_ingest::private::write_private;

static NEXT: AtomicUsize = AtomicUsize::new(0);
const OFF: &str = "Answer in other apps' panels: off.\n0 of 20 turns used today.\n";
const ON: &str = "Answer in other apps' panels: on.\n0 of 20 turns used today.\n";
const PROBLEM: &str =
    "Voice can't read this setting, so it answers nowhere. Choose again to replace it.";

struct Fixture {
    home: PathBuf,
    dir: PathBuf,
}
impl Fixture {
    fn new(permission: bool) -> Self {
        let home = std::env::temp_dir().join(format!(
            "cli-other-panels-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&home).unwrap();
        let home = home.canonicalize().unwrap();
        let dir = home.join(".claude/crew/ari");
        new_member_embedded(
            &dir,
            &NewMember {
                decisions: Decisions::Python,
                name: "Ari",
                pronouns: "they/them",
                principal: "Robin",
                principal_pronouns: "they/them",
                repo_shown: "~/.claude",
                date: "2026-12-23",
            },
        )
        .unwrap();
        if permission {
            voice_api::agree_consent_in(&home, SlugRequest { slug: "ari".into() }).unwrap();
        }
        Self { home, dir }
    }
    fn run(&self, action: &str, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_voice"))
            .env("HOME", &self.home)
            .env("CLAUDE_CONFIG_DIR", self.home.join(".claude"))
            .args(["other-panels", action])
            .arg(&self.dir)
            .args(args)
            .output()
            .unwrap()
    }
    fn setting(&self) -> PathBuf {
        self.home.join(".claude/state/ari/other-panels.json")
    }
    fn saved(&self) -> serde_json::Value {
        serde_json::from_slice(&fs::read(self.setting()).unwrap()).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.home);
    }
}
fn stdout(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    String::from_utf8(output.stdout).unwrap()
}
fn failure(output: Output) -> String {
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn show_without_a_choice_is_off_at_twenty() {
    let f = Fixture::new(true);
    assert_eq!(stdout(f.run("show", &[])), OFF);
    assert!(!f.setting().exists());
}

#[test]
fn set_on_saves_the_default_number() {
    let f = Fixture::new(true);
    assert_eq!(stdout(f.run("set", &["on"])), ON);
    assert_eq!(
        f.saved(),
        serde_json::json!({"on": true, "daily_turns": 20})
    );
    assert_eq!(stdout(f.run("show", &[])), ON);
}

#[test]
fn set_daily_turns_saves_the_number() {
    let f = Fixture::new(true);
    assert_eq!(
        stdout(f.run("set", &["on", "--daily-turns", "37"])),
        "Answer in other apps' panels: on.\n0 of 37 turns used today.\n"
    );
    assert_eq!(
        f.saved(),
        serde_json::json!({"on": true, "daily_turns": 37})
    );
}

#[test]
fn set_off_keeps_the_saved_number() {
    let f = Fixture::new(true);
    write_private(
        &f.home,
        "ari",
        "other-panels.json",
        br#"{"on":true,"daily_turns":37}"#,
    )
    .unwrap();
    assert_eq!(
        stdout(f.run("set", &["off"])),
        "Answer in other apps' panels: off.\n0 of 37 turns used today.\n"
    );
    assert_eq!(
        f.saved(),
        serde_json::json!({"on": false, "daily_turns": 37})
    );
}

#[test]
fn zero_is_refused_without_changing_the_file() {
    refused_number("0");
}

#[test]
fn thousand_and_one_is_refused_without_changing_the_file() {
    refused_number("1001");
}

fn refused_number(number: &str) {
    let f = Fixture::new(true);
    write_private(
        &f.home,
        "ari",
        "other-panels.json",
        br#"{"on":true,"daily_turns":37}"#,
    )
    .unwrap();
    let before = fs::read(f.setting()).unwrap();
    assert_eq!(
        failure(f.run("set", &["on", "--daily-turns", number])),
        "voice: Choose a whole number from 1 to 1,000.\n"
    );
    assert_eq!(fs::read(f.setting()).unwrap(), before);
}

#[test]
fn damaged_setting_is_shown_with_a_problem_and_replaced_at_twenty() {
    let f = Fixture::new(true);
    let line = b"{\"day\":\"2001-01-02\",\"step\":\"guest-panel-turn\",\"cost_usd\":0}\n";
    write_private(&f.home, "ari", "runs.jsonl", line).unwrap();
    write_private(&f.home, "ari", "other-panels.json", b"{").unwrap();
    let shown = f.run("show", &[]);
    assert!(
        shown.status.success(),
        "{}",
        String::from_utf8_lossy(&shown.stderr)
    );
    assert_eq!(
        String::from_utf8(shown.stdout).unwrap(),
        "Answer in other apps' panels: off.\n"
    );
    assert_eq!(
        String::from_utf8(shown.stderr).unwrap(),
        format!("{PROBLEM}\n")
    );
    assert_eq!(
        stdout(f.run("set", &["on"])),
        format!("{ON}Last turn: 2001-01-02.\n")
    );
    assert_eq!(
        f.saved(),
        serde_json::json!({"on": true, "daily_turns": 20})
    );
}

#[test]
fn damaged_setting_is_replaced_with_an_explicit_number() {
    let f = Fixture::new(true);
    write_private(&f.home, "ari", "other-panels.json", b"{").unwrap();
    assert_eq!(
        stdout(f.run("set", &["off", "--daily-turns", "9"])),
        "Answer in other apps' panels: off.\n0 of 9 turns used today.\n"
    );
    assert_eq!(
        f.saved(),
        serde_json::json!({"on": false, "daily_turns": 9})
    );
}

#[test]
fn without_permission_show_and_set_are_refused_without_creating_state() {
    let f = Fixture::new(false);
    for (action, args) in [("show", &[][..]), ("set", &["on"][..])] {
        assert_eq!(
            failure(f.run(action, args)),
            "voice: Voice needs your permission before it reads anything. Give it in the first step.\n"
        );
        assert!(!f.home.join(".claude/state/ari").exists());
    }
}

#[test]
fn last_turn_comes_from_an_earlier_ledger_line() {
    let f = Fixture::new(true);
    write_private(&f.home, "ari", "runs.jsonl", b"{\"day\":\"2001-01-02\",\"step\":\"guest-panel-turn\",\"cost_usd\":0}\n{\"day\":\"2001-01-01\",\"step\":\"guest-panel-turn\",\"cost_usd\":0}\n").unwrap();
    assert_eq!(
        stdout(f.run("show", &[])),
        format!("{OFF}Last turn: 2001-01-02.\n")
    );
}
