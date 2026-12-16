//! Provider settings use invented assistants, without signing in or making a model call.
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};
use voice_agent::self_hosted::Server;
use voice_api::{dto::*, *};
use voice_ingest::private;

static NEXT: AtomicUsize = AtomicUsize::new(0);
const PERMISSION: &str =
    "Voice needs your permission before it reads anything. Give it in the first step.";
const BUSY: &str =
    "Voice is already working on this assistant. Wait for it to finish, then try again.";
const SET_UP: &str = "Set up a model server for this assistant first. For now that is done in the terminal, with voice self-hosted set.";
struct Home(PathBuf);
impl Home {
    fn new(agree: bool) -> Self {
        let path = std::env::temp_dir().join(format!(
            "voice-provider-api-{}-{}",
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
        let bin = path.join(".local/bin");
        fs::create_dir_all(&bin).unwrap();
        let program = bin.join("claude");
        fs::write(&program, "#!/bin/sh\ntouch \"$0-called\"\nexit 1\n").unwrap();
        fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
        Self(path)
    }
    fn file(&self) -> PathBuf {
        self.0.join(".claude/crew/wren/member.json")
    }
    fn state(&self, file: &str) -> PathBuf {
        self.0.join(".claude/state/wren").join(file)
    }
    fn server(&self) {
        Server::new("http://127.0.0.1:1", "qwen3:8b", false)
            .unwrap()
            .save(&self.0, "wren")
            .unwrap();
    }
    fn choose(&self, provider: &str) {
        let mut raw: Value = serde_json::from_slice(&fs::read(self.file()).unwrap()).unwrap();
        raw["provider"] = json!(provider);
        fs::write(self.file(), serde_json::to_vec(&raw).unwrap()).unwrap();
    }
    fn show(&self) -> ProviderSetting {
        assistant_provider_in(&self.0, slug()).unwrap()
    }
    fn set(&self, provider: ProviderKind) -> Result<ProviderSetting, Failure> {
        set_assistant_provider_in(
            &self.0,
            ProviderRequest {
                slug: "wren".into(),
                provider,
            },
        )
    }
}
impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn slug() -> SlugRequest {
    SlugRequest {
        slug: "wren".into(),
    }
}
#[test]
fn show_without_a_choice_finds_claude_without_running_it() {
    let h = Home::new(true);
    assert_eq!(
        h.show(),
        ProviderSetting {
            chosen: None,
            in_use: Some(ProviderKind::ClaudeCode),
            server: None,
            command: None,
        }
    );
    assert!(!h.0.join(".local/bin/claude-called").exists());
    assert!(!h.state("runs.jsonl").exists());
}
#[test]
fn show_reads_each_choice_and_the_server_summary_without_a_call() {
    let h = Home::new(true);
    h.server();
    for provider in [ProviderKind::ClaudeCode, ProviderKind::SelfHosted] {
        h.choose(match provider {
            ProviderKind::ClaudeCode => "claude-code",
            ProviderKind::SelfHosted => "self-hosted",
            ProviderKind::Command => "command",
            ProviderKind::Hosted => "hosted",
        });
        assert_eq!(
            h.show(),
            ProviderSetting {
                chosen: Some(provider.clone()),
                in_use: Some(provider),
                server: Some(ServerSummary {
                    address: "http://127.0.0.1:1".into(),
                    model: "qwen3:8b".into(),
                    network: false
                }),
                command: None,
            }
        );
    }
    assert!(!h.0.join(".local/bin/claude-called").exists());
    assert!(!h.state("runs.jsonl").exists());
}
#[test]
fn show_damaged_server_settings_is_a_setting_with_nothing_in_use() {
    let h = Home::new(true);
    h.server();
    private::write_private(&h.0, "wren", "self-hosted.json", b"damaged").unwrap();
    for provider in ["claude-code", "self-hosted"] {
        h.choose(provider);
        let setting = h.show();
        assert!(setting.chosen.is_some());
        assert_eq!(setting.server, None);
        assert_eq!(setting.in_use, None);
    }
}
#[test]
fn choosing_server_without_settings_refuses_without_writing() {
    let h = Home::new(true);
    let before = fs::read(h.file()).unwrap();
    assert_eq!(h.set(ProviderKind::SelfHosted).unwrap_err().message, SET_UP);
    assert_eq!(fs::read(h.file()).unwrap(), before);
}
#[test]
fn each_choice_round_trips_through_show() {
    let h = Home::new(true);
    h.server();
    for provider in [ProviderKind::SelfHosted, ProviderKind::ClaudeCode] {
        let saved = h.set(provider.clone()).unwrap();
        assert_eq!(saved.chosen, Some(provider.clone()));
        assert_eq!(saved.in_use, Some(provider));
        assert_eq!(h.show(), saved);
    }
}
#[test]
fn held_state_lock_refuses_without_writing() {
    let h = Home::new(true);
    let before = fs::read(h.file()).unwrap();
    let _lock = private::lock_existing_state(&h.0, "wren").unwrap();
    assert_eq!(h.set(ProviderKind::ClaudeCode).unwrap_err().message, BUSY);
    assert_eq!(fs::read(h.file()).unwrap(), before);
}
#[test]
fn choosing_without_consent_refuses_without_writing() {
    let h = Home::new(false);
    let before = fs::read(h.file()).unwrap();
    assert_eq!(
        h.set(ProviderKind::ClaudeCode).unwrap_err().message,
        PERMISSION
    );
    assert_eq!(fs::read(h.file()).unwrap(), before);
    assert!(!h.state("self-hosted.json").exists());
}
#[test]
fn provider_dtos_use_the_strict_camel_case_contract() {
    assert_eq!(
        serde_json::to_value(ProviderRequest {
            slug: "wren".into(),
            provider: ProviderKind::SelfHosted
        })
        .unwrap(),
        json!({"slug":"wren","provider":"self-hosted"})
    );
    assert!(
        serde_json::from_value::<ProviderRequest>(
            json!({"slug":"wren","provider":"self-hosted","extra":true})
        )
        .is_err()
    );
    assert!(
        serde_json::from_value::<ProviderRequest>(json!({"slug":"wren","provider":"other"}))
            .is_err()
    );
    assert_eq!(
        serde_json::to_value(ProviderSetting {
            chosen: None,
            in_use: Some(ProviderKind::ClaudeCode),
            server: None,
            command: None,
        })
        .unwrap(),
        json!({"chosen":null,"inUse":"claude-code","server":null,"command":null})
    );
}
