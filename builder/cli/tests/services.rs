#[path = "../../grow/tests/common/waiting_fixture.rs"]
mod fixture;
use fixture::Fixture;
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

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
fn voice() -> PathBuf {
    fs::canonicalize(env!("CARGO_BIN_EXE_voice")).unwrap()
}
#[test]
fn json_lists_host_and_weekly_learning_and_reads_pause() {
    let f = Fixture::new();
    let out = run(&f, &["services", "--json"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout).lines().count(), 1);
    let value: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        value,
        json!({"services":[
            {"id":"voice.host", "name":"Assistant host", "group":"Voice", "state":"off", "logs":[], "on":[voice(), "service", "start"], "off":[voice(), "service", "stop"]},
            {"id":"voice.weekly-learning", "name":"Weekly learning", "group":"Voice", "state":"on", "logs":[], "on":[voice(), "growth", "resume"], "off":[voice(), "growth", "pause"]}
        ]})
    );
    let paused = run(&f, &["growth", "pause"]);
    assert_eq!(paused.status.code(), Some(0), "{}", text(&paused.stderr));
    let out = run(&f, &["services", "--json"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let value: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(value["services"][1]["state"], "paused");
}
#[test]
fn plain_listing_prints_two_sentences() {
    let f = Fixture::new();
    let out = run(&f, &["services"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(
        text(&out.stdout),
        "Assistant host: off\nWeekly learning: on\n"
    );
}
#[test]
fn install_and_uninstall_services_file() {
    let f = Fixture::new();
    let path = f.home.join(".config/awna/services.d/voice.toml");
    let out = run(&f, &["services", "install"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(
        text(&out.stdout),
        "Other apps can now list Voice's background services: ~/.config/awna/services.d/voice.toml\n"
    );
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        voice_api::services::manifest_text(&voice()).unwrap()
    );
    let out = run(&f, &["services", "uninstall"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), "Removed Voice's services file.\n");
    assert!(!path.exists());
    let out = run(&f, &["services", "uninstall"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), "Voice's services file wasn't there.\n");
}
#[test]
fn json_conflicts_with_install() {
    let f = Fixture::new();
    let out = run(&f, &["services", "--json", "install"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        text(&out.stderr).contains("cannot be used"),
        "{}",
        text(&out.stderr)
    );
    assert!(!f.home.join(".config").exists());
}
#[test]
fn service_start_and_stop_refuse_binary_outside_app() {
    let f = Fixture::new();
    for action in ["start", "stop"] {
        let out = run(&f, &["service", action]);
        assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
        assert!(out.stdout.is_empty());
        assert_eq!(
            text(&out.stderr),
            "This voice isn't inside Voice's app, so it can't start or stop Voice. Use the one in Voice.app/Contents/MacOS.\n"
        );
    }
}
#[test]
fn services_refuse_missing_or_empty_home() {
    for home in [None, Some("")] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_voice"));
        command.args(["services", "--json"]).env_remove("HOME");
        if let Some(home) = home {
            command.env("HOME", home);
        }
        let out = command.output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
        assert_eq!(text(&out.stderr), "Voice couldn't find your home folder.\n");
        assert!(out.stdout.is_empty());
    }
}
