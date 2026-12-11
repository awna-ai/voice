//! Deterministic PATH and consent-race checks for the provider boundary.
use super::*;
use std::fs;

fn fixture(name: &str) -> std::path::PathBuf {
    let home = std::env::temp_dir().join(format!("voice-provider-{name}-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    crate::new_assistant_in(
        &home,
        &home.join(".claude"),
        crate::dto::NewAssistantRequest {
            name: "Wren".into(),
            pronouns: "she/her".into(),
            principal: "Robin".into(),
            principal_pronouns: "they/them".into(),
        },
    )
    .unwrap();
    crate::agree_consent_in(
        &home,
        SlugRequest {
            slug: "wren".into(),
        },
    )
    .unwrap();
    home
}
#[test]
fn no_claude_and_no_server_means_nothing_in_use() {
    let home = fixture("neither");
    let setting = show_in(
        &home,
        None,
        &[],
        SlugRequest {
            slug: "wren".into(),
        },
    )
    .unwrap();
    assert_eq!(
        setting,
        ProviderSetting {
            chosen: None,
            in_use: None,
            server: None
        }
    );
    fs::remove_dir_all(home).unwrap();
}
#[test]
fn no_claude_uses_the_server_without_making_a_call() {
    let home = fixture("server");
    Server::new("http://127.0.0.1:1", "qwen3:8b", false)
        .unwrap()
        .save(&home, "wren")
        .unwrap();
    let setting = show_in(
        &home,
        None,
        &[],
        SlugRequest {
            slug: "wren".into(),
        },
    )
    .unwrap();
    assert_eq!(setting.chosen, None);
    assert_eq!(setting.in_use, Some(ProviderKind::SelfHosted));
    assert_eq!(
        setting.server,
        Some(ServerSummary {
            address: "http://127.0.0.1:1".into(),
            model: "qwen3:8b".into(),
            network: false
        })
    );
    assert!(!home.join(".claude/state/wren/runs.jsonl").exists());
    fs::remove_dir_all(home).unwrap();
}
#[test]
fn consent_withdrawn_before_lock_refuses_without_writing() {
    let home = fixture("consent-race");
    let file = home.join(".claude/crew/wren/member.json");
    let before = fs::read(&file).unwrap();
    let result = set_after(
        &home,
        ProviderRequest {
            slug: "wren".into(),
            provider: ProviderKind::ClaudeCode,
        },
        &mut || {
            fs::remove_file(home.join(".claude/state/wren/consent.json")).unwrap();
        },
    );
    assert_eq!(result.unwrap_err().message, PERMISSION);
    assert_eq!(fs::read(file).unwrap(), before);
    fs::remove_dir_all(home).unwrap();
}
#[test]
fn missing_state_after_read_refuses_without_recreating_it() {
    let home = fixture("missing-state");
    let file = home.join(".claude/crew/wren/member.json");
    let before = fs::read(&file).unwrap();
    let state = home.join(".claude/state/wren");
    let result = set_after(
        &home,
        ProviderRequest {
            slug: "wren".into(),
            provider: ProviderKind::ClaudeCode,
        },
        &mut || {
            fs::remove_dir_all(&state).unwrap();
        },
    );
    assert_eq!(result.unwrap_err().message, PERMISSION);
    assert_eq!(fs::read(file).unwrap(), before);
    assert!(!state.exists());
    fs::remove_dir_all(home).unwrap();
}
