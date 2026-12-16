//! Deterministic PATH and consent-race checks for the provider boundary.
use super::*;
use std::fs;

fn command_kind() -> ProviderKind {
    serde_json::from_str(r#""command""#).unwrap()
}

fn save_command(home: &Path) {
    private::write_private(
        home,
        "wren",
        "command.json",
        br#"{"argv":["/invented/command","--secret-looking-arg"],"env":["INVENTED_COMMAND_TOKEN"],"model":"invented:small","reach":"own-machines"}"#,
    )
    .unwrap();
}

#[test]
fn command_choice_is_shown_without_running_it() {
    let home = fixture("command-show");
    save_command(&home);
    let file = home.join(".claude/crew/wren/member.json");
    let mut member: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    member["provider"] = "command".into();
    fs::write(file, serde_json::to_vec(&member).unwrap()).unwrap();
    let setting = show_in(
        &home,
        None,
        &[],
        SlugRequest {
            slug: "wren".into(),
        },
    )
    .unwrap();
    assert_eq!(setting.chosen, Some(command_kind()));
    assert_eq!(setting.in_use, Some(command_kind()));
    assert!(!home.join(".claude/state/wren/runs.jsonl").exists());
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn setting_command_requires_saved_settings() {
    let home = fixture("command-missing");
    let file = home.join(".claude/crew/wren/member.json");
    let before = fs::read(&file).unwrap();
    let result = set_assistant_provider_in(
        &home,
        ProviderRequest {
            slug: "wren".into(),
            provider: command_kind(),
        },
    );
    assert_eq!(
        result.unwrap_err().message,
        "Set up your own command for this assistant first."
    );
    assert_eq!(fs::read(file).unwrap(), before);
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn setting_saved_command_preserves_the_choice() {
    let home = fixture("command-set");
    save_command(&home);
    let setting = set_assistant_provider_in(
        &home,
        ProviderRequest {
            slug: "wren".into(),
            provider: command_kind(),
        },
    )
    .unwrap();
    assert_eq!(setting.chosen, Some(command_kind()));
    assert_eq!(setting.in_use, Some(command_kind()));
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn setting_damaged_command_fails_without_changing_choice() {
    let home = fixture("command-damaged");
    private::write_private(&home, "wren", "command.json", b"not json").unwrap();
    let file = home.join(".claude/crew/wren/member.json");
    let before = fs::read(&file).unwrap();
    let result = set_assistant_provider_in(
        &home,
        ProviderRequest {
            slug: "wren".into(),
            provider: command_kind(),
        },
    );
    assert_eq!(result.unwrap_err().message, SAVE);
    assert_eq!(fs::read(file).unwrap(), before);
    fs::remove_dir_all(home).unwrap();
}

fn hosted_kind() -> ProviderKind {
    serde_json::from_str(r#""hosted""#).unwrap()
}

fn save_hosted_settings(home: &Path) {
    voice_agent::hosted::Hosted::new("http://127.0.0.1:1", "invented:hosted", "2026-12-01")
        .unwrap()
        .save(home, "wren")
        .unwrap();
}

fn save_hosted_key(home: &Path) {
    voice_agent::hosted::save_key(
        home,
        "wren",
        &voice_save::secret::Secret::new("invented-key-0123456789".into()),
    )
    .unwrap();
}

#[test]
fn hosted_choice_is_shown_without_calling_it() {
    let home = fixture("hosted-show");
    save_hosted_settings(&home);
    save_hosted_key(&home);
    let file = home.join(".claude/crew/wren/member.json");
    let mut member: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    member["provider"] = "hosted".into();
    fs::write(file, serde_json::to_vec(&member).unwrap()).unwrap();
    let setting = show_in(
        &home,
        None,
        &[],
        SlugRequest {
            slug: "wren".into(),
        },
    )
    .unwrap();
    assert_eq!(setting.chosen, Some(hosted_kind()));
    assert_eq!(setting.in_use, Some(hosted_kind()));
    assert!(!home.join(".claude/state/wren/runs.jsonl").exists());
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn setting_hosted_requires_saved_settings_and_a_key() {
    for (name, settings, key) in [
        ("hosted-none", false, false),
        ("hosted-no-key", true, false),
        ("hosted-no-settings", false, true),
    ] {
        let home = fixture(name);
        if settings {
            save_hosted_settings(&home);
        }
        if key {
            save_hosted_key(&home);
        }
        let file = home.join(".claude/crew/wren/member.json");
        let before = fs::read(&file).unwrap();
        let result = set_assistant_provider_in(
            &home,
            ProviderRequest {
                slug: "wren".into(),
                provider: hosted_kind(),
            },
        );
        assert_eq!(
            result.unwrap_err().message,
            "Set up a hosted AI service for this assistant first.",
            "{name}"
        );
        assert_eq!(fs::read(file).unwrap(), before);
        fs::remove_dir_all(home).unwrap();
    }
}

#[test]
fn setting_saved_hosted_preserves_the_choice() {
    let home = fixture("hosted-set");
    save_hosted_settings(&home);
    save_hosted_key(&home);
    let setting = set_assistant_provider_in(
        &home,
        ProviderRequest {
            slug: "wren".into(),
            provider: hosted_kind(),
        },
    )
    .unwrap();
    assert_eq!(setting.chosen, Some(hosted_kind()));
    assert_eq!(setting.in_use, Some(hosted_kind()));
    let member: serde_json::Value =
        serde_json::from_slice(&fs::read(home.join(".claude/crew/wren/member.json")).unwrap())
            .unwrap();
    assert_eq!(member["provider"], "hosted");
    fs::remove_dir_all(home).unwrap();
}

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
            server: None,
            command: None,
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

#[test]
fn own_machines_command_summary_excludes_arguments_and_environment_names() {
    let home = fixture("command-summary-own");
    save_command(&home);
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
        setting.command,
        Some(crate::dto::CommandSummary {
            program: "/invented/command".into(),
            model: "invented:small".into(),
            reach: crate::dto::CommandReach::OwnMachines,
            consented_on: None,
        })
    );
    let json = serde_json::to_string(&setting).unwrap();
    assert!(!json.contains("--secret-looking-arg"));
    assert!(!json.contains("INVENTED_COMMAND_TOKEN"));
    assert_eq!(
        serde_json::to_value(&setting).unwrap()["command"],
        serde_json::json!({
            "program": "/invented/command", "model": "invented:small", "reach": "own-machines", "consentedOn": null
        })
    );
    assert!(!home.join(".claude/state/wren/runs.jsonl").exists());
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn third_party_command_summary_shows_its_consent_date() {
    let home = fixture("command-summary-third-party");
    private::write_private(&home, "wren", "command.json", br#"{"argv":["/invented/command"],"env":[],"model":"invented:small","reach":"third-party","consented_on":"2026-01-02"}"#).unwrap();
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
        setting.command,
        Some(crate::dto::CommandSummary {
            program: "/invented/command".into(),
            model: "invented:small".into(),
            reach: crate::dto::CommandReach::ThirdParty,
            consented_on: Some("2026-01-02".into()),
        })
    );
    assert_eq!(
        serde_json::to_value(&setting).unwrap()["command"]["reach"],
        "third-party"
    );
    assert!(!home.join(".claude/state/wren/runs.jsonl").exists());
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn missing_command_has_no_summary_or_run() {
    let home = fixture("command-summary-missing");
    let setting = show_in(
        &home,
        None,
        &[],
        SlugRequest {
            slug: "wren".into(),
        },
    )
    .unwrap();
    assert_eq!(setting.command, None);
    assert!(!home.join(".claude/state/wren/runs.jsonl").exists());
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn damaged_command_has_no_summary_or_run() {
    let damaged: [&[u8]; 3] = [
        b"not json",
        br#"{"argv":[],"env":[],"model":"invented:small","reach":"own-machines"}"#,
        br#"{"argv":["/invented/command"],"env":[],"model":"invented:small","reach":"third-party"}"#,
    ];
    for (n, bytes) in damaged.into_iter().enumerate() {
        let home = fixture(&format!("command-summary-damaged-{n}"));
        private::write_private(&home, "wren", "command.json", bytes).unwrap();
        let setting = show_in(
            &home,
            None,
            &[],
            SlugRequest {
                slug: "wren".into(),
            },
        )
        .unwrap();
        assert_eq!(setting.command, None, "case {n}");
        assert!(!home.join(".claude/state/wren/runs.jsonl").exists());
        fs::remove_dir_all(home).unwrap();
    }
}

#[test]
fn the_card_shows_the_cli_tool_less_warning_word_for_word() {
    let card = include_str!("../../ui/src/screens/connect/ProviderChoice.vue")
        .replace("<strong>", "")
        .replace("</strong>", "");
    assert!(card.contains(voice_agent::text::COMMAND_NOT_TOOL_LESS));
}
