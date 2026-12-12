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

// PG2c: `voice provider command show|set|remove` and choosing a command.
impl Fixture {
    fn command(&self, verb: &str, args: &[&str]) -> Output {
        self.command_env(verb, args, &[])
    }
    fn command_env(&self, verb: &str, args: &[&str], env: &[(&str, &str)]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_voice"))
            .env("HOME", &self.home)
            .env("CLAUDE_CONFIG_DIR", self.home.join(".claude"))
            .env("PATH", &self.bin)
            .envs(env.iter().copied())
            .args(["provider", "command", verb])
            .arg(&self.dir)
            .args(args)
            .output()
            .unwrap()
    }
    fn program(&self) -> String {
        let path = self.bin.join("answer");
        fs::write(&path, "#!/bin/sh\nexit 1\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.to_str().unwrap().to_owned()
    }
    fn saved(&self) -> Option<voice_agent::command::OwnCommand> {
        voice_agent::command::OwnCommand::load(&self.home, "ari").unwrap()
    }
    fn command_file(&self) -> PathBuf {
        self.home.join(".claude/state/ari/command.json")
    }
}
fn failure(output: Output) -> String {
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn command_set_saves_the_argv_and_prints_its_words() {
    let f = Fixture::new();
    let program = f.program();
    let out = stdout(f.command(
        "set",
        &[
            "--model",
            "local-model",
            "--reach",
            "own-machines",
            "--env",
            "ANSWER_KEY",
            "--",
            &program,
            "a",
            "b c",
        ],
    ));
    let saved = f.saved().expect("saved");
    assert_eq!(saved.argv(), [program.as_str(), "a", "b c"]);
    assert_eq!(saved.env(), ["ANSWER_KEY"]);
    assert_eq!(saved.model(), "local-model");
    assert_eq!(saved.consented_on(), None);
    assert_eq!(
        fs::metadata(f.command_file()).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        out,
        format!("{}\n{}\n", text::command(&saved), text::COMMAND_CHOOSE_IT)
    );
    assert_eq!(
        stdout(f.command("show", &[])),
        format!("{}\n", text::command(&saved))
    );
}

#[test]
fn command_show_without_one_says_so() {
    let f = Fixture::new();
    assert_eq!(
        stdout(f.command("show", &[])),
        format!("{}\n", text::NO_COMMAND)
    );
}

#[test]
fn command_third_party_needs_agree_and_saves_today() {
    let f = Fixture::new();
    let program = f.program();
    let base = ["--model", "m1", "--reach", "third-party"];
    let refused = f.command("set", &[&base[..], &["--", program.as_str()]].concat());
    assert_eq!(
        failure(refused),
        format!("voice: {}\n", text::COMMAND_AGREE_NEEDED)
    );
    assert!(!f.command_file().exists());
    let before = voice_agent::ledger::local_day(std::time::SystemTime::now());
    stdout(f.command(
        "set",
        &[&base[..], &["--agree", "--", program.as_str()]].concat(),
    ));
    let after = voice_agent::ledger::local_day(std::time::SystemTime::now());
    let saved = f.saved().unwrap();
    let saved = saved.consented_on().unwrap();
    // Today's date, read on either side of the run in case it crossed local midnight.
    assert!(saved == before || saved == after, "{saved}");
    // A new set replaces the whole file: the consent never carries over.
    stdout(f.command(
        "set",
        &["--model", "m1", "--reach", "own-machines", "--", &program],
    ));
    assert_eq!(f.saved().unwrap().consented_on(), None);
}

#[test]
fn command_own_machines_refuses_agree() {
    let f = Fixture::new();
    let program = f.program();
    let output = f.command(
        "set",
        &[
            "--model",
            "m1",
            "--reach",
            "own-machines",
            "--agree",
            "--",
            &program,
        ],
    );
    assert_eq!(
        failure(output),
        format!("voice: {}\n", text::COMMAND_CONSENT_OWN_MACHINES)
    );
    assert!(!f.command_file().exists());
}

#[test]
fn command_set_checks_the_program_and_keeps_the_old_file() {
    let f = Fixture::new();
    let program = f.program();
    stdout(f.command(
        "set",
        &["--model", "m1", "--reach", "own-machines", "--", &program],
    ));
    let before = fs::read(f.command_file()).unwrap();
    let missing = f.bin.join("missing");
    let output = f.command(
        "set",
        &[
            "--model",
            "m1",
            "--reach",
            "own-machines",
            "--",
            missing.to_str().unwrap(),
        ],
    );
    assert_eq!(
        failure(output),
        format!("voice: {}\n", text::COMMAND_NOT_FOUND)
    );
    let open = f.home.join("open");
    fs::create_dir(&open).unwrap();
    fs::set_permissions(&open, fs::Permissions::from_mode(0o777)).unwrap();
    let unsafe_program = open.join("answer");
    fs::copy(&program, &unsafe_program).unwrap();
    fs::set_permissions(&unsafe_program, fs::Permissions::from_mode(0o755)).unwrap();
    let output = f.command(
        "set",
        &[
            "--model",
            "m1",
            "--reach",
            "own-machines",
            "--",
            unsafe_program.to_str().unwrap(),
        ],
    );
    assert_eq!(
        failure(output),
        format!("voice: {}\n", text::COMMAND_PROGRAM_UNSAFE)
    );
    assert_eq!(fs::read(f.command_file()).unwrap(), before);
}

#[test]
fn command_env_values_are_never_shown_or_saved() {
    let f = Fixture::new();
    let program = f.program();
    let secret = "sentinel-value-7f3a";
    let output = f.command_env(
        "set",
        &[
            "--model",
            "m1",
            "--reach",
            "own-machines",
            "--env",
            "VOICE_TEST_SECRET",
            "--",
            &program,
        ],
        &[("VOICE_TEST_SECRET", secret)],
    );
    let shown = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{shown}");
    assert!(shown.contains("VOICE_TEST_SECRET"));
    assert!(!shown.contains(secret));
    assert!(
        !String::from_utf8(fs::read(f.command_file()).unwrap())
            .unwrap()
            .contains(secret)
    );
    let show = f.command_env("show", &[], &[("VOICE_TEST_SECRET", secret)]);
    assert!(!String::from_utf8_lossy(&show.stdout).contains(secret));
}

#[test]
fn command_remove_with_nothing_saved_says_so() {
    let f = Fixture::new();
    assert_eq!(
        stdout(f.command("remove", &[])),
        format!("{}\n", text::NO_COMMAND)
    );
}

#[test]
fn choosing_a_command_without_a_state_folder_names_the_command() {
    let f = Fixture::new();
    fs::remove_dir_all(f.home.join(".claude/state/ari")).unwrap();
    assert_eq!(
        failure(f.run("set", &["command"])),
        format!("voice: {}\n", text::NO_STATE_FOR_COMMAND)
    );
}

#[test]
fn command_set_without_a_state_folder_says_so() {
    let f = Fixture::new();
    let program = f.program();
    fs::remove_dir_all(f.home.join(".claude/state/ari")).unwrap();
    let output = f.command(
        "set",
        &["--model", "m1", "--reach", "own-machines", "--", &program],
    );
    assert_eq!(
        failure(output),
        format!("voice: {}\n", text::NO_STATE_FOR_COMMAND)
    );
}

#[test]
fn command_remove_says_when_the_command_is_still_chosen() {
    let f = Fixture::new();
    let program = f.program();
    let set = [
        "--model",
        "m1",
        "--reach",
        "own-machines",
        "--",
        program.as_str(),
    ];
    stdout(f.command("set", &set));
    assert_eq!(
        stdout(f.command("remove", &[])),
        format!("{}\n", text::COMMAND_REMOVED)
    );
    assert!(!f.command_file().exists());
    stdout(f.command("set", &set));
    f.choice("command");
    assert_eq!(
        stdout(f.command("remove", &[])),
        format!(
            "{}\n{}\n",
            text::COMMAND_REMOVED,
            text::COMMAND_REMOVED_STILL_CHOSEN
        )
    );
}

#[test]
fn choosing_a_command_needs_one_set_up() {
    let f = Fixture::new();
    let before = fs::read(f.dir.join("member.json")).unwrap();
    assert_eq!(
        failure(f.run("set", &["command"])),
        format!("voice: {}\n", text::SET_UP_COMMAND_FIRST)
    );
    assert_eq!(fs::read(f.dir.join("member.json")).unwrap(), before);
    let program = f.program();
    stdout(f.command(
        "set",
        &["--model", "m1", "--reach", "own-machines", "--", &program],
    ));
    let saved = f.saved().unwrap();
    assert_eq!(
        stdout(f.run("set", &["command"])),
        format!(
            "Saved. This assistant now uses your own command.\n{}\n",
            text::command(&saved)
        )
    );
    let member = voice_core::member::read_member(&f.dir.join("member.json")).unwrap();
    assert_eq!(
        voice_core::member::provider_choice(&member),
        Some(voice_core::member::ProviderChoice::Command)
    );
    assert_eq!(
        stdout(f.run("show", &[])),
        format!(
            "This assistant uses your own command, as you chose.\n{}\n",
            text::command(&saved)
        )
    );
    // Once chosen, setting it again doesn't ask to choose it.
    assert_eq!(
        stdout(f.command(
            "set",
            &["--model", "m1", "--reach", "own-machines", "--", &program],
        )),
        format!("{}\n", text::command(&saved))
    );
}
