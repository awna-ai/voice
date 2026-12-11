use serde_json::Value;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};
use voice_agent::{self_hosted::Server, text};
use voice_core::crew::{Decisions, NewMember, new_member_embedded};

static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Fixture {
    home: PathBuf,
    dir: PathBuf,
    bin: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let home = std::env::temp_dir().join(format!(
            "cli-provider-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&home).unwrap();
        let home = home.canonicalize().unwrap();
        let dir = home.join("ari");
        new_member_embedded(
            &dir,
            &NewMember {
                decisions: Decisions::Python,
                name: "Ari",
                pronouns: "they/them",
                principal: "Robin",
                principal_pronouns: "they/them",
                repo_shown: "~/assistants",
                date: "2026-10-31",
            },
        )
        .unwrap();
        let bin = home.join("bin");
        fs::create_dir(&bin).unwrap();
        drop(voice_ingest::private::lock_state(&home, "ari").unwrap());
        Self { home, dir, bin }
    }
    fn run(&self, command: &str, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_voice"))
            .env("HOME", &self.home)
            .env("CLAUDE_CONFIG_DIR", self.home.join(".claude"))
            .env("PATH", &self.bin)
            .args(["provider", command])
            .arg(&self.dir)
            .args(args)
            .output()
            .unwrap()
    }
    fn choice(&self, choice: &str) {
        let path = self.dir.join("member.json");
        let mut value: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        value["provider"] = choice.into();
        fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
    }
    fn server(&self) -> Server {
        let server = Server::new("http://localhost:11434", "qwen3:8b", false).unwrap();
        server.save(&self.home, "ari").unwrap();
        server
    }
    fn claude(&self) {
        let path = self.bin.join("claude");
        fs::write(
            &path,
            "#!/bin/sh\n/usr/bin/touch \"$HOME/claude-ran\"\nexit 1\n",
        )
        .unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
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

// PATH is isolated, but the CLI also checks the documented system install locations.
fn system_claude() -> bool {
    ["/opt/homebrew/bin/claude", "/usr/local/bin/claude"]
        .iter()
        .any(|path| {
            fs::metadata(path).is_ok_and(|metadata| {
                metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
            })
        })
}

#[test]
fn show_without_a_choice_reports_the_available_provider() {
    let f = Fixture::new();
    let expected = if system_claude() {
        "You haven't chosen, so this assistant uses Claude Code: Claude Code when it's on this computer, else your model server.\n"
    } else {
        "You haven't chosen, and this assistant has neither Claude Code nor a model server to use.\n"
    };
    assert_eq!(stdout(f.run("show", &[])), expected);
}

#[test]
fn show_default_server_and_chosen_server_print_the_server_without_contacting_it() {
    let f = Fixture::new();
    let server = f.server();
    let default_name = if system_claude() {
        "Claude Code"
    } else {
        "your model server"
    };
    assert_eq!(
        stdout(f.run("show", &[])),
        format!(
            "You haven't chosen, so this assistant uses {default_name}: Claude Code when it's on this computer, else your model server.\n{}\n",
            text::server(&server)
        )
    );
    f.choice("self-hosted");
    assert_eq!(
        stdout(f.run("show", &[])),
        format!(
            "This assistant uses your model server, as you chose.\n{}\n",
            text::server(&server)
        )
    );
}

#[test]
fn show_finds_claude_without_running_or_signing_it_in() {
    let f = Fixture::new();
    f.claude();
    assert_eq!(
        stdout(f.run("show", &[])),
        "You haven't chosen, so this assistant uses Claude Code: Claude Code when it's on this computer, else your model server.\n"
    );
    f.choice("claude-code");
    assert_eq!(
        stdout(f.run("show", &[])),
        "This assistant uses Claude Code, as you chose.\n"
    );
    assert!(!f.home.join("claude-ran").exists());
}

#[test]
fn set_claude_is_allowed_when_it_is_not_installed() {
    let f = Fixture::new();
    assert_eq!(
        stdout(f.run("set", &["claude-code"])),
        "Saved. This assistant now uses Claude Code.\n"
    );
    let member = voice_core::member::read_member(&f.dir.join("member.json")).unwrap();
    assert_eq!(
        voice_core::member::provider_choice(&member),
        Some(voice_core::member::ProviderChoice::ClaudeCode)
    );
}

#[test]
fn set_server_prints_saved_and_server_and_round_trips() {
    let f = Fixture::new();
    let server = f.server();
    assert_eq!(
        stdout(f.run("set", &["self-hosted"])),
        format!(
            "Saved. This assistant now uses your model server.\n{}\n",
            text::server(&server)
        )
    );
    assert_eq!(
        stdout(f.run("show", &[])),
        format!(
            "This assistant uses your model server, as you chose.\n{}\n",
            text::server(&server)
        )
    );
}

#[test]
fn set_server_without_settings_refuses_and_leaves_member_unchanged() {
    let f = Fixture::new();
    let before = fs::read(f.dir.join("member.json")).unwrap();
    let output = f.run("set", &["self-hosted"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "voice: No model server is set up for this assistant yet. Set one up with `voice self-hosted set`, then choose it.\n"
    );
    assert_eq!(fs::read(f.dir.join("member.json")).unwrap(), before);
}

#[test]
fn set_takes_the_existing_state_lock_before_writing() {
    let f = Fixture::new();
    let before = fs::read(f.dir.join("member.json")).unwrap();
    let _lock = voice_ingest::private::lock_existing_state(&f.home, "ari").unwrap();
    let output = f.run("set", &["claude-code"]);
    assert!(!output.status.success());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        format!("voice: {}\n", voice_ingest::private::BUSY)
    );
    assert_eq!(fs::read(f.dir.join("member.json")).unwrap(), before);
}
