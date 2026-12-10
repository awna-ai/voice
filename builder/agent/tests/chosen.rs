mod common;
use common::Scratch;
use std::fs;
use voice_agent::{
    chosen::{self, Problem},
    self_hosted::Server,
    text,
};
use voice_core::{error::Error, member::Member};

#[test]
fn problems_preserve_errors_and_the_missing_server_sentence() {
    assert!(
        matches!(Error::from(Problem::Settings(Error::Exists("settings".into()))), Error::Exists(value) if value == "settings")
    );
    assert!(
        matches!(Error::from(Problem::Claude(Error::Exists("claude".into()))), Error::Exists(value) if value == "claude")
    );
    assert!(
        matches!(Error::from(Problem::NoServer), Error::Invalid(value) if value == "This assistant is set to use a model server, but none is set up for it. Set one up with `voice self-hosted set`, then try again.")
    );
    assert_eq!(
        Error::from(Problem::NoServer).to_string(),
        text::CHOSEN_NO_SERVER
    );
}

#[test]
fn server_only_check_does_not_run_claude() {
    use std::os::unix::fs::PermissionsExt;
    let home = Scratch::new("chosen-server");
    let bin = home.0.join("bin");
    fs::create_dir(&bin).unwrap();
    let program = bin.join("claude");
    fs::write(&program, "#!/bin/sh\ntouch \"$HOME/ran\"\nexit 1\n").unwrap();
    fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
    let mut member: Member =
        serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
    member.slug = "pebble".into();
    member
        .extra
        .insert("provider".into(), serde_json::json!("self-hosted"));
    Server::new("http://127.0.0.1:1", "qwen3:8b", false)
        .unwrap()
        .save(&home.0, &member.slug)
        .unwrap();
    let found = chosen::choose(&home.0, Some(bin.as_os_str()), &[], &member).unwrap();
    assert!(!found.uses_claude());
    assert!(!found.check(&home.0).unwrap());
    assert_eq!(found.providers().len(), 1);
    assert_eq!(found.providers()[0].id(), "self-hosted");
    assert!(!home.0.join("ran").exists());
}

#[test]
fn chosen_server_supplies_its_model_default_and_short_name() {
    let home = Scratch::new("chosen-server-defaults");
    let mut member: Member =
        serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
    member.slug = "pebble".into();
    member
        .extra
        .insert("provider".into(), serde_json::json!("self-hosted"));
    Server::new("http://127.0.0.1:1", "qwen3:8b", false)
        .unwrap()
        .save(&home.0, &member.slug)
        .unwrap();
    let found = chosen::choose_with(&home.0, &member, &mut || {
        panic!("a server-only assistant must never look for Claude Code")
    })
    .unwrap();
    assert_eq!(
        (found.short_name(), found.default_model()),
        ("your model server", "qwen3:8b")
    );
}

#[test]
fn chosen_claude_supplies_its_model_default_and_short_name_before_the_server() {
    let home = Scratch::new("chosen-claude-defaults");
    let mut member: Member =
        serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
    member.slug = "pebble".into();
    member
        .extra
        .insert("provider".into(), serde_json::json!("claude-code"));
    Server::new("http://127.0.0.1:1", "qwen3:8b", false)
        .unwrap()
        .save(&home.0, &member.slug)
        .unwrap();
    let found = chosen::choose_with(&home.0, &member, &mut || {
        Ok(voice_agent::claude::Claude::at(
            home.0.join("claude"),
            home.0.join("profile"),
        ))
    })
    .unwrap();
    assert_eq!(found.default_model(), "sonnet");
    assert_eq!(found.short_name(), "Claude");
    assert_eq!(found.providers().len(), 2);
}
