//! A person's command, running on their own machines.
use crate::{guard::Sealed, ledger::Session, provider::{Provider, Reach, Reply}, text};
use std::{path::Path, sync::{Arc, atomic::AtomicBool}, time::{Duration, Instant}};
use voice_core::error::{Error, Result};

pub const AGENT_ID: &str = "command";
pub const AGENT_NAME: &str = "Your own command";
pub const SHORT_NAME: &str = "your command";
pub const REACH: Reach = Reach::OwnMachines;
pub const FILE: &str = "command.json";
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(15 * 60);
pub const RESULT_MAX: u64 = 16 * 1024 * 1024;
pub const MAX_SUMMARY: usize = 16384;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnCommand { argv: Vec<String>, env: Vec<String>, model: String }
impl OwnCommand {
    pub fn new(argv: Vec<String>, env: Vec<String>, model: &str, _reach: &str) -> Result<Self> {
        Ok(Self { argv, env, model: model.into() })
    }
    pub fn load(_home: &Path, _slug: &str) -> Result<Option<Self>> { todo!() }
    pub fn save(&self, _home: &Path, _slug: &str) -> Result<()> { todo!() }
    pub fn remove(_home: &Path, _slug: &str) -> Result<bool> { todo!() }
}
pub struct CommandProvider { command: OwnCommand, timeout: Duration, stop: Option<Arc<AtomicBool>> }
impl CommandProvider {
    pub fn new(command: OwnCommand) -> Self { Self { command, timeout: DEFAULT_TIMEOUT, stop: None } }
    pub fn load(home: &Path, slug: &str) -> Result<Option<Self>> { Ok(OwnCommand::load(home, slug)?.map(Self::new)) }
    pub fn with_timeout(self, timeout: Duration) -> Self { Self { timeout, ..self } }
    pub fn with_stop(self, stop: Arc<AtomicBool>) -> Self { Self { stop: Some(stop), ..self } }
}
impl Provider for CommandProvider {
    fn id(&self) -> &'static str { AGENT_ID }
    fn name(&self) -> &'static str { AGENT_NAME }
    fn short_name(&self) -> &'static str { SHORT_NAME }
    fn reach(&self) -> Reach { REACH }
    fn default_model(&self) -> &str { &self.command.model }
    fn model<'b>(&'b self, _asked: &'b str) -> &'b str { &self.command.model }
    fn call(&self, _session: &Session, _sealed: &Sealed) -> Result<Reply> { Err(Error::Invalid("Not implemented.".into())) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        guard::Guard,
        ledger::Cap,
        provider::{Brief, Usage},
    };
    use serde_json::{Value, json};
    use std::{
        fs,
        os::unix::fs::PermissionsExt,
        path::PathBuf,
        sync::{
            Mutex,
            atomic::{AtomicU64, Ordering},
        },
    };
    use voice_core::ceilings::{Ceilings, Source};
    use voice_ingest::private::{read_private_optional, write_private};

    static NEXT: AtomicU64 = AtomicU64::new(0);
    static ENV_LOCK: Mutex<()> = Mutex::new(());
    const DONE: &str = r#"{"version":1,"status":"done","summary":"Finished.","output":{"answer":7},"usage":{"input_tokens":11,"output_tokens":13}}"#;
    struct Folder(PathBuf);
    impl Folder {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "voice-command-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn script(&self, body: &str) -> CommandProvider {
            let path = self.0.join("fake-command");
            fs::write(&path, format!("#!/bin/sh\n/bin/cat > \"$1\"\n{body}\n")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            CommandProvider::new(
                OwnCommand::new(
                    vec![
                        path.to_str().unwrap().into(),
                        self.0.join("task").to_str().unwrap().into(),
                    ],
                    vec![],
                    "invented:small",
                    "own-machines",
                )
                .unwrap(),
            )
        }
        fn call(&self, provider: &dyn Provider) -> Result<Reply> {
            let session = Session::open(&self.0, "wren", Cap::default()).unwrap();
            let schema = json!({"type":"object"});
            let brief = Brief {
                sources: &[Source::Mail],
                step: "label",
                system: "Label records.",
                prompt: "Invented records.",
                model: "ignored",
                schema: &schema,
            };
            Guard::new(vec![provider], Ceilings::defaults()).call(&session, &brief)
        }
        fn lines(&self) -> Vec<Value> {
            read_private_optional(&self.0, "wren", "runs.jsonl")
                .unwrap()
                .map(|bytes| {
                    String::from_utf8(bytes)
                        .unwrap()
                        .lines()
                        .map(|line| serde_json::from_str(line).unwrap())
                        .collect()
                })
                .unwrap_or_default()
        }
        fn error(&self, provider: &dyn Provider, message: &str, outcome: &str) {
            assert_eq!(self.call(provider).unwrap_err().to_string(), message);
            let lines = self.lines();
            assert_eq!(lines.len(), 1);
            assert_eq!(lines[0]["outcome"], outcome);
            assert_eq!(lines[0]["agent"], "command");
            assert_eq!(lines[0]["cost_usd"], 0.0);
            assert_eq!(lines[0]["cost_from"], "command");
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    fn printed(body: &str, code: u8) -> String {
        format!(
            "/usr/bin/printf '%s' '{}'\nexit {code}",
            body.replace('\'', "'\\''")
        )
    }

    #[test]
    fn done_has_exact_task_reply_and_one_free_ledger_line() {
        let folder = Folder::new();
        let provider = folder
            .script(&printed(DONE, 0))
            .with_timeout(Duration::from_millis(60001));
        let reply = folder.call(&provider).unwrap();
        assert_eq!(reply.output, json!({"answer":7}));
        assert_eq!(
            reply.usage,
            Usage {
                input_tokens: 11,
                output_tokens: 13,
                ..Usage::default()
            }
        );
        assert_eq!(reply.cost_usd, 0.0);
        let task: Value =
            serde_json::from_slice(&fs::read(folder.0.join("task")).unwrap()).unwrap();
        assert_eq!(
            task,
            json!({"version":1,"step":"label","model":"invented:small","system":"Label records.","prompt":"Invented records.","schema":{"type":"object"},"limits":{"minutes":2,"result_max_bytes":16777216}})
        );
        let lines = folder.lines();
        assert_eq!(lines.len(), 1);
        for (key, value) in [
            ("agent", json!("command")),
            ("outcome", json!("ok")),
            ("model", json!("invented:small")),
            ("step", json!("label")),
            ("cost_usd", json!(0.0)),
            ("cost_from", json!("command")),
        ] {
            assert_eq!(lines[0][key], value);
        }
    }
    macro_rules! outcome_test {
        ($name:ident, $body:expr, $code:expr, $message:ident, $outcome:literal) => {
            #[test]
            fn $name() {
                let folder = Folder::new();
                let provider = folder.script(&printed($body, $code));
                folder.error(&provider, text::$message, $outcome);
            }
        };
    }
    outcome_test!(exit_two_overrides_done, DONE, 2, COMMAND_REFUSED, "refused");
    outcome_test!(
        refused_status,
        r#"{"version":1,"status":"refused","summary":"No."}"#,
        0,
        COMMAND_REFUSED,
        "refused"
    );
    outcome_test!(
        failed_status,
        r#"{"version":1,"status":"failed","summary":"No."}"#,
        0,
        COMMAND_FAILED,
        "error"
    );
    outcome_test!(exit_three, DONE, 3, COMMAND_FAILED, "error");
    outcome_test!(exit_one, DONE, 1, COMMAND_FAILED, "error");
    outcome_test!(
        unknown_top_field,
        r#"{"version":1,"status":"done","summary":"Ok.","output":{},"extra":0}"#,
        0,
        COMMAND_BAD_REPLY,
        "error"
    );
    outcome_test!(
        unknown_usage_field,
        r#"{"version":1,"status":"done","summary":"Ok.","output":{},"usage":{"input_tokens":0,"output_tokens":0,"extra":0}}"#,
        0,
        COMMAND_BAD_REPLY,
        "error"
    );
    outcome_test!(
        wrong_version,
        r#"{"version":2,"status":"done","summary":"Ok.","output":{}}"#,
        0,
        COMMAND_BAD_REPLY,
        "error"
    );
    outcome_test!(
        missing_output,
        r#"{"version":1,"status":"done","summary":"Ok."}"#,
        0,
        COMMAND_BAD_REPLY,
        "error"
    );
    outcome_test!(
        failed_with_output,
        r#"{"version":1,"status":"failed","summary":"No.","output":{}}"#,
        0,
        COMMAND_BAD_REPLY,
        "error"
    );
    outcome_test!(
        failed_with_null_output,
        r#"{"version":1,"status":"failed","summary":"No.","output":null}"#,
        0,
        COMMAND_BAD_REPLY,
        "error"
    );
    outcome_test!(
        array_output,
        r#"{"version":1,"status":"done","summary":"Ok.","output":[]}"#,
        0,
        COMMAND_BAD_REPLY,
        "error"
    );
    outcome_test!(not_json, "not JSON", 0, COMMAND_BAD_REPLY, "error");
    outcome_test!(
        summary_too_long,
        &json!({"version":1,"status":"done","summary":"x".repeat(MAX_SUMMARY+1),"output":{}})
            .to_string(),
        0,
        COMMAND_BAD_REPLY,
        "error"
    );
    #[test]
    fn invalid_utf8() {
        let folder = Folder::new();
        folder.error(
            &folder.script("/usr/bin/printf '\\377'"),
            text::COMMAND_BAD_REPLY,
            "error",
        );
    }
    #[test]
    fn signal_is_failed() {
        let folder = Folder::new();
        folder.error(
            &folder.script("kill -TERM $$"),
            text::COMMAND_FAILED,
            "error",
        );
    }
    #[test]
    fn stdout_over_real_cap() {
        let folder = Folder::new();
        folder.error(
            &folder.script("/usr/bin/head -c 16777217 /dev/zero"),
            text::COMMAND_TOO_LONG,
            "error",
        );
    }
    #[test]
    fn timeout_kills_process() {
        let folder = Folder::new();
        let provider = folder
            .script("echo $$ > \"$1.pid\"\nexec /bin/sleep 30")
            .with_timeout(Duration::from_secs(1));
        folder.error(&provider, text::COMMAND_TIMEOUT, "timeout");
        let pid: i32 = fs::read_to_string(folder.0.join("task.pid"))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
    }
    #[test]
    fn environment_is_only_base_and_listed_utf8_names() {
        let _lock = ENV_LOCK.lock().unwrap();
        // Invented, unique names; no other test touches these variables.
        unsafe {
            std::env::set_var("VOICE_TEST_LISTED_PG2A", "invented-value");
            std::env::set_var("VOICE_TEST_HIDDEN_PG2A", "hidden-value");
            std::env::remove_var("VOICE_TEST_ABSENT_PG2A");
        }
        let folder = Folder::new();
        let mut provider =
            folder.script(&format!("/usr/bin/env > \"$1.env\"\n{}", printed(DONE, 0)));
        provider.command.env = vec![
            "VOICE_TEST_LISTED_PG2A".into(),
            "VOICE_TEST_ABSENT_PG2A".into(),
        ];
        assert!(!format!("{:?}", provider.command).contains("invented-value"));
        let result = folder.call(&provider);
        unsafe {
            std::env::remove_var("VOICE_TEST_LISTED_PG2A");
            std::env::remove_var("VOICE_TEST_HIDDEN_PG2A");
        }
        result.unwrap();
        let env = fs::read_to_string(folder.0.join("task.env")).unwrap();
        assert!(
            env.lines()
                .any(|line| line == "VOICE_TEST_LISTED_PG2A=invented-value")
        );
        assert!(!env.contains("VOICE_TEST_HIDDEN_PG2A="));
        assert!(!env.contains("VOICE_TEST_ABSENT_PG2A="));
    }
    #[test]
    fn working_folder_is_private_fresh_and_removed_on_success_and_failure() {
        let folder = Folder::new();
        let mut previous = None;
        for code in [0, 3] {
            let provider = folder.script(&format!(
                "echo \"$PWD\" > \"$1.cwd\"\n/usr/bin/stat -f '%Lp' . > \"$1.mode\"\n{}",
                printed(DONE, code)
            ));
            assert_eq!(folder.call(&provider).is_ok(), code == 0);
            let cwd = fs::read_to_string(folder.0.join("task.cwd")).unwrap();
            assert_eq!(
                fs::read_to_string(folder.0.join("task.mode"))
                    .unwrap()
                    .trim(),
                "700"
            );
            assert!(!Path::new(cwd.trim()).exists());
            assert_ne!(previous.as_ref(), Some(&cwd));
            previous = Some(cwd);
        }
    }
    #[test]
    fn missing_or_nonexecutable_has_no_ledger() {
        for mode in [None, Some(0o600)] {
            let folder = Folder::new();
            let provider = folder.script(&printed(DONE, 0));
            match mode {
                None => fs::remove_file(&provider.command.argv[0]).unwrap(),
                Some(mode) => {
                    fs::set_permissions(&provider.command.argv[0], fs::Permissions::from_mode(mode))
                        .unwrap()
                }
            }
            assert_eq!(
                folder.call(&provider).unwrap_err().to_string(),
                text::COMMAND_NOT_FOUND
            );
            assert!(folder.lines().is_empty());
        }
    }
    #[test]
    fn not_started_discards_ledger() {
        let folder = Folder::new();
        let provider = folder.script("");
        fs::write(
            &provider.command.argv[0],
            "#!/invented/missing/interpreter\n",
        )
        .unwrap();
        assert_eq!(
            folder.call(&provider).unwrap_err().to_string(),
            text::COMMAND_DOES_NOT_RUN
        );
        assert!(folder.lines().is_empty());
    }
    #[test]
    fn stopped_before_start_has_no_ledger() {
        let folder = Folder::new();
        let provider = folder
            .script(&printed(DONE, 0))
            .with_stop(Arc::new(AtomicBool::new(true)));
        assert_eq!(
            folder.call(&provider).unwrap_err().to_string(),
            text::COMMAND_STOPPED
        );
        assert!(folder.lines().is_empty());
        assert!(!folder.0.join("task").exists());
    }
    #[test]
    fn absent_usage_defaults_and_output_is_left_to_caller() {
        let folder = Folder::new();
        let provider = folder.script(&printed(
            r#"{"version":1,"status":"done","summary":"Ok.","output":{"outside_schema":true}}"#,
            0,
        ));
        let reply = folder.call(&provider).unwrap();
        assert_eq!(reply.usage, Usage::default());
        assert_eq!(reply.output, json!({"outside_schema":true}));
    }
    outcome_test!(
        unknown_status,
        r#"{"version":1,"status":"other","summary":"Ok."}"#,
        0,
        COMMAND_BAD_REPLY,
        "error"
    );
    outcome_test!(
        negative_tokens,
        r#"{"version":1,"status":"done","summary":"Ok.","output":{},"usage":{"input_tokens":-1,"output_tokens":0}}"#,
        0,
        COMMAND_BAD_REPLY,
        "error"
    );
    outcome_test!(
        refused_with_output,
        r#"{"version":1,"status":"refused","summary":"No.","output":{}}"#,
        0,
        COMMAND_BAD_REPLY,
        "error"
    );
    #[test]
    fn stop_during_call_kills_process_and_records_stopped() {
        let folder = Folder::new();
        let stop = Arc::new(AtomicBool::new(false));
        let provider = folder
            .script("echo $$ > \"$1.pid\"\nexec /bin/sleep 30")
            .with_stop(stop.clone());
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let deadline = Instant::now() + Duration::from_secs(5);
                while !folder.0.join("task.pid").exists() && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(10));
                }
                stop.store(true, Ordering::SeqCst);
            });
            folder.error(&provider, text::COMMAND_STOPPED, "stopped");
        });
        let pid: i32 = fs::read_to_string(folder.0.join("task.pid"))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
    }
    #[test]
    fn settings_rules_have_distinct_messages() {
        let valid = || vec!["/invented/command".to_string()];
        let bad = |argv: Vec<String>, env: Vec<String>, model: &str, reach: &str, message: &str| {
            assert_eq!(
                OwnCommand::new(argv, env, model, reach)
                    .unwrap_err()
                    .to_string(),
                message
            );
        };
        for argv in [vec![], vec!["/ok".into(); 65]] {
            bad(
                argv,
                vec![],
                "model",
                "own-machines",
                text::COMMAND_ARGV_COUNT,
            );
        }
        for path in [
            "", "relative", "/", "/a/", "/a//b", "/a/./b", "/a/../b", "/a\0b", "/a\nb",
        ] {
            bad(
                vec![path.into()],
                vec![],
                "model",
                "own-machines",
                text::COMMAND_PROGRAM_PATH,
            );
        }
        bad(
            vec![format!("/{}", "a".repeat(4096))],
            vec![],
            "model",
            "own-machines",
            text::COMMAND_PROGRAM_PATH,
        );
        for arg in ["a".repeat(4097), "a\0b".into()] {
            bad(
                vec!["/ok".into(), arg],
                vec![],
                "model",
                "own-machines",
                text::COMMAND_ARGUMENT,
            );
        }
        let mut argv = vec!["/ok".into()];
        argv.extend(vec!["a".repeat(4096); 16]);
        bad(
            argv,
            vec![],
            "model",
            "own-machines",
            text::COMMAND_ARGV_SIZE,
        );
        bad(
            valid(),
            vec!["A".into(); 33],
            "model",
            "own-machines",
            text::COMMAND_ENV_COUNT,
        );
        for name in ["", "a", "1A", "A=B", "A-B", &"A".repeat(129)] {
            bad(
                valid(),
                vec![name.into()],
                "model",
                "own-machines",
                text::COMMAND_ENV_NAME,
            );
        }
        bad(
            valid(),
            vec!["A".into(), "A".into()],
            "model",
            "own-machines",
            text::COMMAND_ENV_DUPLICATE,
        );
        for name in ["HOME", "PATH", "USER", "LOGNAME", "LANG", "TMPDIR"] {
            bad(
                valid(),
                vec![name.into()],
                "model",
                "own-machines",
                text::COMMAND_ENV_BASE,
            );
        }
        for model in ["", "-model", "a b", &"a".repeat(129)] {
            bad(valid(), vec![], model, "own-machines", text::COMMAND_MODEL);
        }
        bad(
            valid(),
            vec![],
            "model",
            "third-party",
            text::COMMAND_THIRD_PARTY_LATER,
        );
        bad(valid(), vec![], "model", "elsewhere", text::COMMAND_REACH);
    }
    #[test]
    fn settings_roundtrip_mode_damaged_path_and_remove() {
        let folder = Folder::new();
        assert!(OwnCommand::load(&folder.0, "wren").unwrap().is_none());
        let provider = folder.script(&printed(DONE, 0));
        provider.command.save(&folder.0, "wren").unwrap();
        assert_eq!(
            OwnCommand::load(&folder.0, "wren").unwrap(),
            Some(provider.command.clone())
        );
        assert!(CommandProvider::load(&folder.0, "wren").unwrap().is_some());
        let path = folder.0.join(".claude/state/wren").join(FILE);
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        for bytes in [
            b"not json".as_slice(),
            br#"{"argv":["/ok"],"env":[],"model":"model","reach":"third-party"}"#,
            br#"{"argv":["/ok"],"env":[],"model":"model","reach":"own-machines","extra":0}"#,
        ] {
            write_private(&folder.0, "wren", FILE, bytes).unwrap();
            assert_eq!(
                OwnCommand::load(&folder.0, "wren").unwrap_err().to_string(),
                text::command_damaged(&path)
            );
        }
        assert!(OwnCommand::remove(&folder.0, "wren").unwrap());
        assert!(!OwnCommand::remove(&folder.0, "wren").unwrap());
    }
    #[test]
    fn another_providers_seal_cannot_run_command() {
        struct Forward(CommandProvider);
        impl Provider for Forward {
            fn id(&self) -> &'static str {
                "invented-other"
            }
            fn name(&self) -> &'static str {
                "Invented other"
            }
            fn short_name(&self) -> &'static str {
                "other"
            }
            fn reach(&self) -> Reach {
                REACH
            }
            fn default_model(&self) -> &str {
                "model"
            }
            fn call(&self, session: &Session, sealed: &Sealed) -> Result<Reply> {
                self.0.call(session, sealed)
            }
        }
        // Every existing ceiling allows OwnMachines; an incompatible ceiling cannot be constructed.
        let folder = Folder::new();
        let provider = Forward(folder.script(&printed(DONE, 0)));
        assert!(
            folder
                .call(&provider)
                .unwrap_err()
                .to_string()
                .contains("wasn't sealed")
        );
        assert!(!folder.0.join("task").exists());
        assert!(folder.lines().is_empty());
    }
}
