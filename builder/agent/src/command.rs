//! A person's command, with its declared reach and dated third-party consent.
use crate::{
    guard::Sealed,
    ledger::{Line, Session},
    provider::{Provider, Reach, Reply, Usage, check_brief, valid_server_model},
    text,
};
use serde_json::Value;
use std::{
    collections::VecDeque,
    fs::{self, DirBuilder},
    io::Read,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use voice_core::error::{Error, Result};
use voice_ingest::private::{read_private_optional, remove_private, write_private};

pub const AGENT_ID: &str = "command";
pub const AGENT_NAME: &str = "Your own command";
pub const SHORT_NAME: &str = "your command";
pub const FILE: &str = "command.json";
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(15 * 60);
pub const RESULT_MAX: u64 = 16 * 1024 * 1024;
pub const MAX_SUMMARY: usize = 16384;
const BASE_ENV: [&str; 5] = ["HOME", "PATH", "USER", "LOGNAME", "LANG"];

/// Saved arguments and variable names, never environment values.
#[derive(Clone, PartialEq, Eq)]
pub struct OwnCommand {
    argv: Vec<String>,
    env: Vec<String>,
    model: String,
    reach: Reach,
    consented_on: Option<String>,
}
impl std::fmt::Debug for OwnCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OwnCommand")
            .field("program", &self.argv[0])
            .field("argument_count", &(self.argv.len() - 1))
            .field("env", &self.env)
            .field("model", &self.model)
            .field("reach", &self.reach)
            .field("consented_on", &self.consented_on)
            .finish()
    }
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    argv: Vec<String>,
    env: Vec<String>,
    model: String,
    reach: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    consented_on: Option<String>,
}
fn invalid(message: &str) -> Error {
    Error::Invalid(message.into())
}

impl OwnCommand {
    pub fn new(
        argv: Vec<String>,
        env: Vec<String>,
        model: &str,
        reach: &str,
        consented_on: Option<&str>,
    ) -> Result<Self> {
        if argv.is_empty() || argv.len() > 64 {
            return Err(invalid(text::COMMAND_ARGV_COUNT));
        }
        let program = &argv[0];
        if program.len() > 4096
            || !program.starts_with('/')
            || program.chars().any(char::is_control)
            || program[1..]
                .split('/')
                .any(|part| matches!(part, "" | "." | ".."))
        {
            return Err(invalid(text::COMMAND_PROGRAM_PATH));
        }
        if argv
            .iter()
            .skip(1)
            .any(|arg| arg.len() > 4096 || arg.contains('\0'))
        {
            return Err(invalid(text::COMMAND_ARGUMENT));
        }
        if argv.iter().map(String::len).sum::<usize>() > 65536 {
            return Err(invalid(text::COMMAND_ARGV_SIZE));
        }
        if env.len() > 32 {
            return Err(invalid(text::COMMAND_ENV_COUNT));
        }
        let mut seen = std::collections::HashSet::new();
        for name in &env {
            let mut bytes = name.bytes();
            if name.len() > 128
                || !bytes
                    .next()
                    .is_some_and(|b| b.is_ascii_uppercase() || b == b'_')
                || !bytes.all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
            {
                return Err(invalid(text::COMMAND_ENV_NAME));
            }
            if !seen.insert(name) {
                return Err(invalid(text::COMMAND_ENV_DUPLICATE));
            }
            if BASE_ENV.contains(&name.as_str()) || name == "TMPDIR" {
                return Err(invalid(text::COMMAND_ENV_BASE));
            }
        }
        if !valid_server_model(model) {
            return Err(invalid(text::COMMAND_MODEL));
        }
        let reach = match reach {
            "own-machines" => {
                if consented_on.is_some() {
                    return Err(invalid(text::COMMAND_CONSENT_OWN_MACHINES));
                }
                Reach::OwnMachines
            }
            "third-party" => {
                let date =
                    consented_on.ok_or_else(|| invalid(text::COMMAND_THIRD_PARTY_CONSENT))?;
                if !crate::provider::valid_date(date) {
                    return Err(invalid(text::COMMAND_CONSENT_DATE));
                }
                Reach::ThirdParty
            }
            _ => return Err(invalid(text::COMMAND_REACH)),
        };
        Ok(Self {
            argv,
            env,
            model: model.into(),
            reach,
            consented_on: consented_on.map(str::to_owned),
        })
    }
    pub fn reach(&self) -> Reach {
        self.reach
    }
    pub fn consented_on(&self) -> Option<&str> {
        self.consented_on.as_deref()
    }
    pub fn argv(&self) -> &[String] {
        &self.argv
    }
    pub fn env(&self) -> &[String] {
        &self.env
    }
    pub fn model(&self) -> &str {
        &self.model
    }
    /// The program checks a call runs before its ledger line, so a setting can be refused early.
    pub fn check(&self) -> Result<()> {
        let program = resolve_program(Path::new(&self.argv[0]))?;
        let meta = fs::metadata(&program).map_err(|_| invalid(text::COMMAND_NOT_FOUND))?;
        check_program(&meta)
    }
    /// Read without creating state; damaged settings name their file.
    pub fn load(home: &Path, slug: &str) -> Result<Option<Self>> {
        let path = home.join(".claude/state").join(slug).join(FILE);
        let damaged = || Error::Invalid(text::command_damaged(&path));
        let Some(bytes) = read_private_optional(home, slug, FILE).map_err(|_| damaged())? else {
            return Ok(None);
        };
        let saved: Saved = serde_json::from_slice(&bytes).map_err(|_| damaged())?;
        Self::new(
            saved.argv,
            saved.env,
            &saved.model,
            &saved.reach,
            saved.consented_on.as_deref(),
        )
        .map(Some)
        .map_err(|_| damaged())
    }
    /// Atomically save as 0600; the caller holds the state lock.
    pub fn save(&self, home: &Path, slug: &str) -> Result<()> {
        let reach = match self.reach {
            Reach::OwnMachines => "own-machines",
            Reach::ThirdParty => "third-party",
            Reach::Anthropic => unreachable!("commands cannot have Anthropic reach"),
        };
        let checked = Self::new(
            self.argv.clone(),
            self.env.clone(),
            &self.model,
            reach,
            self.consented_on.as_deref(),
        )?;
        let bytes = serde_json::to_vec(&Saved {
            argv: checked.argv,
            env: checked.env,
            model: checked.model,
            reach: reach.into(),
            consented_on: checked.consented_on,
        })
        .expect("strings serialize");
        write_private(home, slug, FILE, &bytes)?;
        Ok(())
    }
    /// Remove saved settings; the caller holds the state lock.
    pub fn remove(home: &Path, slug: &str) -> Result<bool> {
        remove_private(home, slug, FILE)
    }
}

/// A new private working folder, removed even when a call returns early.
struct WorkingFolder(PathBuf);
impl WorkingFolder {
    fn new() -> Result<Self> {
        for _ in 0..16 {
            let mut bytes = [0u8; 16];
            // /dev/urandom provides secure random bytes on both macOS and Linux.
            fs::File::open("/dev/urandom")
                .and_then(|mut file| file.read_exact(&mut bytes))
                .map_err(|_| invalid(text::COMMAND_FAILED))?;
            let name: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
            let path = std::env::temp_dir().join(format!("voice-command-{name}"));
            match DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(_) => return Err(invalid(text::COMMAND_FAILED)),
            }
        }
        Err(invalid(text::COMMAND_FAILED))
    }
}
impl Drop for WorkingFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(serde::Serialize)]
struct Task<'a> {
    version: u8,
    step: &'a str,
    model: &'a str,
    system: &'a str,
    prompt: &'a str,
    schema: &'a Value,
    limits: Limits,
}
#[derive(serde::Serialize)]
struct Limits {
    minutes: u64,
    result_max_bytes: u64,
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Done,
    Refused,
    Failed,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CommandResult {
    version: u64,
    status: Status,
    summary: String,
    // Preserve a present null so refused/failed cannot smuggle an output field.
    #[serde(default, deserialize_with = "present_output")]
    output: Option<Value>,
    usage: Option<CommandUsage>,
}
fn present_output<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Value>, D::Error> {
    <Value as serde::Deserialize>::deserialize(deserializer).map(Some)
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CommandUsage {
    input_tokens: u64,
    output_tokens: u64,
}

type Judged = std::result::Result<Reply, (&'static str, &'static str)>;
fn judge(bytes: &[u8]) -> Judged {
    let bad = || ("error", text::COMMAND_BAD_REPLY);
    let result: CommandResult = serde_json::from_slice(bytes).map_err(|_| bad())?;
    if result.version != 1 || result.summary.len() > MAX_SUMMARY {
        return Err(bad());
    }
    match result.status {
        Status::Done => {
            let output = result.output.filter(Value::is_object).ok_or_else(bad)?;
            let usage = result.usage.map_or(Usage::default(), |usage| Usage {
                input_tokens: usage.input_tokens,
                output_tokens: usage.output_tokens,
                ..Usage::default()
            });
            Ok(Reply {
                output,
                usage,
                cost_usd: 0.0,
            })
        }
        Status::Refused | Status::Failed if result.output.is_some() => Err(bad()),
        Status::Refused => Err(("refused", text::COMMAND_REFUSED)),
        Status::Failed => Err(("error", text::COMMAND_FAILED)),
    }
}

fn check_program(meta: &fs::Metadata) -> Result<()> {
    if !meta.is_file() || meta.mode() & 0o111 == 0 {
        return Err(invalid(text::COMMAND_NOT_FOUND));
    }
    if (meta.uid() != unsafe { libc::getuid() } && meta.uid() != 0) || meta.mode() & 0o002 != 0 {
        return Err(invalid(text::COMMAND_PROGRAM_UNSAFE));
    }
    Ok(())
}

fn safe_program_folder(uid: u32, mode: u32) -> bool {
    // Sticky folders prevent other accounts from swapping entries they don't own.
    (uid == unsafe { libc::getuid() } || uid == 0) && (mode & 0o002 == 0 || mode & 0o1000 != 0)
}

fn resolve_program(configured: &Path) -> Result<PathBuf> {
    let check_folder = |path: &Path| -> Result<()> {
        let meta = fs::metadata(path).map_err(|_| invalid(text::COMMAND_PROGRAM_UNSAFE))?;
        if !safe_program_folder(meta.uid(), meta.mode()) {
            return Err(invalid(text::COMMAND_PROGRAM_UNSAFE));
        }
        Ok(())
    };
    let mut prefix = PathBuf::from("/");
    check_folder(&prefix)?;
    let mut parts: VecDeque<_> = configured
        .components()
        .map(|part| part.as_os_str().to_os_string())
        .collect();
    let mut links = 0;
    while let Some(part) = parts.pop_front() {
        match Path::new(&part).components().next() {
            Some(Component::RootDir) => {
                prefix = PathBuf::from("/");
                check_folder(&prefix)?;
                continue;
            }
            Some(Component::ParentDir) => {
                prefix.pop();
                continue;
            }
            Some(Component::Normal(_)) => {}
            _ => continue,
        }
        let path = prefix.join(part);
        let meta = fs::symlink_metadata(&path).map_err(|_| invalid(text::COMMAND_NOT_FOUND))?;
        if meta.is_symlink() {
            links += 1;
            if links > 40 {
                return Err(invalid(text::COMMAND_NOT_FOUND));
            }
            let target = fs::read_link(&path).map_err(|_| invalid(text::COMMAND_NOT_FOUND))?;
            for part in target.components().rev() {
                parts.push_front(part.as_os_str().to_os_string());
            }
        } else {
            if meta.is_dir() {
                check_folder(&path)?;
            } else if !parts.is_empty() {
                return Err(invalid(text::COMMAND_NOT_FOUND));
            }
            prefix = path;
        }
    }
    Ok(prefix)
}

pub struct CommandProvider {
    command: OwnCommand,
    timeout: Duration,
    stop: Option<Arc<AtomicBool>>,
}
impl CommandProvider {
    pub fn new(command: OwnCommand) -> Self {
        Self {
            command,
            timeout: DEFAULT_TIMEOUT,
            stop: None,
        }
    }
    pub fn load(home: &Path, slug: &str) -> Result<Option<Self>> {
        Ok(OwnCommand::load(home, slug)?.map(Self::new))
    }
    pub fn with_timeout(self, timeout: Duration) -> Self {
        Self { timeout, ..self }
    }
    pub fn with_stop(self, stop: Arc<AtomicBool>) -> Self {
        Self {
            stop: Some(stop),
            ..self
        }
    }
}
impl Provider for CommandProvider {
    fn id(&self) -> &'static str {
        AGENT_ID
    }
    fn name(&self) -> &'static str {
        AGENT_NAME
    }
    fn short_name(&self) -> &'static str {
        SHORT_NAME
    }
    fn reach(&self) -> Reach {
        self.command.reach()
    }
    fn consented(&self) -> bool {
        self.command.consented_on().is_some()
    }
    fn default_model(&self) -> &str {
        &self.command.model
    }
    fn model<'b>(&'b self, _asked: &'b str) -> &'b str {
        &self.command.model
    }
    fn call(&self, session: &Session, sealed: &Sealed) -> Result<Reply> {
        sealed.check(AGENT_ID, self.reach(), self.consented())?;
        let brief = sealed.brief();
        check_brief(brief)?;
        if self
            .stop
            .as_ref()
            .is_some_and(|stop| stop.load(Ordering::SeqCst))
        {
            return Err(invalid(text::COMMAND_STOPPED));
        }
        self.command.check()?;
        let model = &self.command.model;
        let task = serde_json::to_vec(&Task {
            version: 1,
            step: brief.step,
            model,
            system: brief.system,
            prompt: brief.prompt,
            schema: brief.schema,
            limits: Limits {
                minutes: self
                    .timeout
                    .as_secs()
                    .saturating_add(u64::from(self.timeout.subsec_nanos() != 0))
                    .div_ceil(60)
                    .max(1),
                result_max_bytes: RESULT_MAX,
            },
        })
        .expect("a task serializes");
        let folder = WorkingFolder::new()?;
        let started = session.start(self.command.reach(), AGENT_ID, brief.step, model)?;
        let begun = Instant::now();
        let env = BASE_ENV
            .iter()
            .copied()
            .chain(self.command.env.iter().map(String::as_str))
            .filter_map(|name| {
                std::env::var_os(name)
                    .and_then(|value| value.into_string().ok())
                    .map(|value| (name, value))
            });
        let launch = awna_run::Launch::new(&self.command.argv[0])
            .args(&self.command.argv[1..])
            .cwd(&folder.0)
            .envs(env)
            .env("TMPDIR", folder.0.as_os_str());
        let ran = crate::claude::run(
            &launch,
            Some(&task),
            self.timeout,
            RESULT_MAX + 1,
            self.stop.as_deref(),
        );
        let judged = match ran {
            awna_run::Ran::NotStarted(_) => {
                session.discard(started)?;
                return Err(invalid(text::COMMAND_DOES_NOT_RUN));
            }
            awna_run::Ran::TimedOut => Err(("timeout", text::COMMAND_TIMEOUT)),
            awna_run::Ran::Stopped => Err(("stopped", text::COMMAND_STOPPED)),
            awna_run::Ran::Unfinished => Err(("error", text::COMMAND_FAILED)),
            awna_run::Ran::Finished {
                status,
                stdout,
                stdout_truncated,
                ..
            } => {
                if stdout.len() as u64 > RESULT_MAX || stdout_truncated {
                    Err(("error", text::COMMAND_TOO_LONG))
                } else {
                    match status.code() {
                        Some(2) => Err(("refused", text::COMMAND_REFUSED)),
                        Some(0) => judge(&stdout),
                        _ => Err(("error", text::COMMAND_FAILED)),
                    }
                }
            }
        };
        let (outcome, usage) = match &judged {
            Ok(reply) => ("ok", reply.usage),
            Err((outcome, _)) => (*outcome, Usage::default()),
        };
        session.finish(
            started,
            &Line {
                agent: AGENT_ID,
                step: brief.step,
                model,
                outcome,
                plan: None,
                seconds: begun.elapsed().as_secs_f64(),
                usage,
                cost_usd: 0.0,
                cost_from: "command",
            },
        )?;
        judged.map_err(|(_, message)| invalid(message))
    }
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
    use voice_core::ceilings::{Ceiling, Ceilings, Source};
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
            DirBuilder::new().mode(0o700).create(&path).unwrap();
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
                    None,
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
        fn seed(&self) {
            let _session = Session::open(&self.0, "wren", Cap::default()).unwrap();
            let day = crate::ledger::local_day(std::time::SystemTime::now());
            let line = json!({"day": day, "cost_usd": Cap::DEFAULT_DAILY_USD});
            write_private(
                &self.0,
                "wren",
                "runs.jsonl",
                format!("{line}\n").as_bytes(),
            )
            .unwrap();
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
    fn third_party_rechecks_each_ceiling_before_running_the_command() {
        for ceiling in [Ceiling::LocalOnly, Ceiling::Anthropic] {
            let folder = Folder::new();
            let mut provider = folder.script(&printed(DONE, 0));
            provider.command.reach = Reach::ThirdParty;
            provider.command.consented_on = Some("2026-12-01".into());
            let session = Session::open(&folder.0, "wren", Cap::default()).unwrap();
            let schema = json!({"type":"object"});
            let brief = Brief {
                sources: &[Source::Mail, Source::CrewFolder],
                step: "label",
                system: "Label records.",
                prompt: "Invented records.",
                model: "ignored",
                schema: &schema,
            };
            let sealed = Sealed::for_test(
                &brief,
                provider.id(),
                provider.name(),
                vec![
                    (Source::Mail, Ceiling::AnyConsented),
                    (Source::CrewFolder, ceiling),
                ],
            );
            let result = provider.call(&session, &sealed);
            assert!(!folder.0.join("task").exists(), "the command must not run");
            assert_eq!(
                result.unwrap_err().to_string(),
                text::kept_home(
                    Source::CrewFolder,
                    ceiling,
                    provider.name(),
                    Reach::ThirdParty
                )
            );
            assert!(folder.lines().is_empty());
        }
    }

    #[test]
    fn third_party_consent_roundtrips_and_the_provider_reports_it() {
        let folder = Folder::new();
        for date in ["2000-02-29", "2026-12-01", "2024-02-29"] {
            let command = OwnCommand::new(
                vec!["/invented/command".into()],
                vec![],
                "model",
                "third-party",
                Some(date),
            )
            .unwrap();
            assert_eq!(command.reach(), Reach::ThirdParty);
            assert_eq!(command.consented_on(), Some(date));
            command.save(&folder.0, "wren").unwrap();
            assert_eq!(OwnCommand::load(&folder.0, "wren").unwrap(), Some(command));
            let provider = CommandProvider::load(&folder.0, "wren").unwrap().unwrap();
            assert_eq!(provider.reach(), Reach::ThirdParty);
            assert!(provider.consented());
            let saved: Value = serde_json::from_slice(
                &read_private_optional(&folder.0, "wren", FILE)
                    .unwrap()
                    .unwrap(),
            )
            .unwrap();
            assert_eq!(saved["reach"], "third-party");
            assert_eq!(saved["consented_on"], date);
        }
        let own = folder.script(&printed(DONE, 0));
        assert_eq!(own.command.reach(), Reach::OwnMachines);
        assert_eq!(own.command.consented_on(), None);
        assert!(!own.consented());
        own.command.save(&folder.0, "wren").unwrap();
        let saved: Value = serde_json::from_slice(
            &read_private_optional(&folder.0, "wren", FILE)
                .unwrap()
                .unwrap(),
        )
        .unwrap();
        assert!(saved.get("consented_on").is_none());
    }

    #[test]
    fn command_consent_refusals_name_the_problem_and_damaged_file() {
        let folder = Folder::new();
        let path = folder.0.join(".claude/state/wren").join(FILE);
        let mut cases = vec![
            ("third-party", None, text::COMMAND_THIRD_PARTY_CONSENT),
            (
                "own-machines",
                Some("2026-12-01"),
                text::COMMAND_CONSENT_OWN_MACHINES,
            ),
        ];
        for date in [
            "2026-02-30",
            "2026-1-05",
            "not a date",
            "1999-12-31",
            "2100-02-29",
            "2026-00-01",
            "2026-13-01",
            "2026-12-00",
            "2026-04-31",
            "2026-12-01 ",
            "２０２６-12-01",
        ] {
            cases.push(("third-party", Some(date), text::COMMAND_CONSENT_DATE));
        }
        for (reach, consented_on, message) in cases {
            assert_eq!(
                OwnCommand::new(
                    vec!["/invented/command".into()],
                    vec![],
                    "model",
                    reach,
                    consented_on
                )
                .unwrap_err()
                .to_string(),
                message
            );
            write_private(&folder.0, "wren", FILE, &serde_json::to_vec(&json!({"argv":["/invented/command"],"env":[],"model":"model","reach":reach,"consented_on":consented_on})).unwrap()).unwrap();
            assert_eq!(
                OwnCommand::load(&folder.0, "wren").unwrap_err().to_string(),
                text::command_damaged(&path)
            );
        }
    }

    #[test]
    fn program_folder_owner_and_modes_are_checked() {
        let uid = unsafe { libc::getuid() };
        let other = if uid == 1 { 2 } else { 1 };
        for owner in [0, uid] {
            for mode in [0o700, 0o775, 0o1777] {
                assert!(safe_program_folder(owner, mode));
            }
            assert!(!safe_program_folder(owner, 0o777));
        }
        for mode in [0o700, 0o775, 0o1777] {
            assert!(!safe_program_folder(other, mode), "mode {mode:o}");
        }
    }
    #[test]
    fn configured_program_link_is_preserved() {
        let folder = Folder::new();
        let mut provider = folder.script(&format!(
            "/usr/bin/printf '%s' \"$0\" > \"$1.program\"\n{}",
            printed(DONE, 0)
        ));
        let link = folder.0.join("link");
        std::os::unix::fs::symlink(&provider.command.argv[0], &link).unwrap();
        provider.command.argv[0] = link.to_str().unwrap().into();
        assert_eq!(folder.call(&provider).unwrap().output, json!({"answer":7}));
        assert_eq!(
            fs::read_to_string(folder.0.join("task.program")).unwrap(),
            link.to_str().unwrap()
        );
    }
    #[test]
    fn unsafe_configured_program_link_folder_is_refused_without_ledger() {
        let folder = Folder::new();
        let links = Folder::new();
        let mut provider = folder.script(&printed(DONE, 0));
        let link = links.0.join("link");
        std::os::unix::fs::symlink(&provider.command.argv[0], &link).unwrap();
        provider.command.argv[0] = link.to_str().unwrap().into();
        fs::set_permissions(&links.0, fs::Permissions::from_mode(0o777)).unwrap();
        let result = folder.call(&provider);
        fs::set_permissions(&links.0, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(
            result.unwrap_err().to_string(),
            text::COMMAND_PROGRAM_UNSAFE
        );
        assert!(!folder.0.join("task").exists());
        assert!(folder.lines().is_empty());
    }
    #[test]
    fn middle_link_folder_is_checked() {
        let folder = Folder::new();
        let links = Folder::new();
        let mut provider = folder.script(&printed(DONE, 0));
        let middle = links.0.join("middle");
        let link = folder.0.join("link");
        std::os::unix::fs::symlink(&provider.command.argv[0], &middle).unwrap();
        std::os::unix::fs::symlink(&middle, &link).unwrap();
        provider.command.argv[0] = link.to_str().unwrap().into();
        fs::set_permissions(&links.0, fs::Permissions::from_mode(0o777)).unwrap();
        let result = folder.call(&provider);
        fs::set_permissions(&links.0, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(
            result.unwrap_err().to_string(),
            text::COMMAND_PROGRAM_UNSAFE
        );
        assert!(!folder.0.join("task").exists());
        assert!(folder.lines().is_empty());
    }
    #[test]
    fn link_into_an_unsafe_folder_is_refused() {
        let folder = Folder::new();
        let links = Folder::new();
        let mut provider = folder.script(&printed(DONE, 0));
        let link = links.0.join("link");
        std::os::unix::fs::symlink(&provider.command.argv[0], &link).unwrap();
        provider.command.argv[0] = link.to_str().unwrap().into();
        fs::set_permissions(&folder.0, fs::Permissions::from_mode(0o777)).unwrap();
        let result = folder.call(&provider);
        fs::set_permissions(&folder.0, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(
            result.unwrap_err().to_string(),
            text::COMMAND_PROGRAM_UNSAFE
        );
        assert!(!folder.0.join("task").exists());
        assert!(folder.lines().is_empty());
    }
    #[test]
    fn relative_and_dotdot_links_resolve() {
        let folder = Folder::new();
        let mut provider = folder.script(&format!(
            "/usr/bin/printf '%s' \"$0\" > \"$1.program\"\n{}",
            printed(DONE, 0)
        ));
        let links = folder.0.join("links");
        DirBuilder::new().mode(0o700).create(&links).unwrap();
        let link = links.join("link");
        std::os::unix::fs::symlink(".././fake-command", &link).unwrap();
        provider.command.argv[0] = link.to_str().unwrap().into();
        assert_eq!(folder.call(&provider).unwrap().output, json!({"answer":7}));
        assert_eq!(
            fs::read_to_string(folder.0.join("task.program")).unwrap(),
            link.to_str().unwrap()
        );
    }
    #[test]
    fn link_loop_is_not_found() {
        let folder = Folder::new();
        let mut provider = folder.script(&printed(DONE, 0));
        let link = folder.0.join("link");
        let other = folder.0.join("other");
        std::os::unix::fs::symlink(&other, &link).unwrap();
        std::os::unix::fs::symlink(&link, &other).unwrap();
        provider.command.argv[0] = link.to_str().unwrap().into();
        assert_eq!(
            folder.call(&provider).unwrap_err().to_string(),
            text::COMMAND_NOT_FOUND
        );
        assert!(!folder.0.join("task").exists());
        assert!(folder.lines().is_empty());
    }
    #[test]
    fn root_owned_program_runs_and_returns_reply() {
        let folder = Folder::new();
        let mut provider = folder.script(&printed(DONE, 0));
        assert_eq!(fs::metadata("/bin/sh").unwrap().uid(), 0);
        provider.command.argv.insert(0, "/bin/sh".into());
        assert_eq!(folder.call(&provider).unwrap().output, json!({"answer":7}));
        assert!(folder.0.join("task").is_file());
    }
    #[test]
    fn test_folder_is_private() {
        let folder = Folder::new();
        assert_eq!(fs::metadata(&folder.0).unwrap().mode() & 0o777, 0o700);
    }
    #[test]
    fn own_machines_command_runs_past_claude_codes_daily_limit() {
        let folder = Folder::new();
        let provider = folder.script(&printed(DONE, 0));
        folder.seed();
        let result = folder.call(&provider);
        assert!(result.is_ok(), "{result:?}");
        let lines = folder.lines();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1]["agent"], "command");
        assert_eq!(lines[1]["outcome"], "ok");
        assert_eq!(lines[1]["cost_usd"], 0.0);
    }
    #[test]
    fn third_party_command_is_refused_past_claude_codes_daily_limit() {
        let folder = Folder::new();
        let own = folder.script(&printed(DONE, 0));
        let provider = third_party(own.command.argv.clone());
        folder.seed();
        assert_eq!(
            sealed_call(&folder, &provider).unwrap_err().to_string(),
            text::cap_reached(Cap::DEFAULT_DAILY_USD, Cap::DEFAULT_DAILY_USD)
        );
        assert_eq!(folder.lines().len(), 1);
        assert!(!folder.0.join("task").exists());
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
    fn tmpdir_is_the_working_folder() {
        let folder = Folder::new();
        let provider = folder.script(&format!(
            "printf '%s' \"$TMPDIR\" > \"$1.tmpdir\"\nprintf '%s' \"$PWD\" > \"$1.cwd\"\nwhile [ ! -e \"$1.release\" ]; do /bin/sleep 0.01; done\n{}",
            printed(DONE, 0)
        )).with_timeout(Duration::from_secs(5));
        std::thread::scope(|scope| {
            let call = scope.spawn(|| folder.call(&provider));
            let deadline = Instant::now() + Duration::from_secs(5);
            let cwd = loop {
                if let Ok(cwd) = fs::read_to_string(folder.0.join("task.cwd"))
                    && !cwd.is_empty()
                {
                    break cwd;
                }
                assert!(
                    Instant::now() < deadline,
                    "the command must record its folder"
                );
                std::thread::sleep(Duration::from_millis(10));
            };
            let tmpdir = fs::read_to_string(folder.0.join("task.tmpdir")).unwrap();
            assert!(!tmpdir.is_empty());
            let tmpdir = fs::canonicalize(tmpdir).unwrap();
            let cwd = fs::canonicalize(cwd).unwrap();
            fs::write(folder.0.join("task.release"), "").unwrap();
            call.join().unwrap().unwrap();
            assert_eq!(tmpdir, cwd);
        });
    }
    #[test]
    fn working_folder_is_private_fresh_and_removed_on_success_and_failure() {
        let folder = Folder::new();
        let mut previous = None;
        for code in [0, 3] {
            let provider = folder
                .script(&format!(
                    "echo \"$PWD\" > \"$1.cwd\"\nwhile [ ! -e \"$1.release\" ]; do /bin/sleep 0.01; done\n{}",
                    printed(DONE, code)
                ))
                .with_timeout(Duration::from_secs(5));
            let (result, cwd, mode) = std::thread::scope(|scope| {
                let call = scope.spawn(|| folder.call(&provider));
                let deadline = Instant::now() + Duration::from_secs(5);
                let cwd = loop {
                    if let Ok(cwd) = fs::read_to_string(folder.0.join("task.cwd"))
                        && !cwd.trim().is_empty()
                    {
                        break cwd;
                    }
                    assert!(
                        Instant::now() < deadline,
                        "the command must record its folder"
                    );
                    std::thread::sleep(Duration::from_millis(10));
                };
                let mode = fs::metadata(cwd.trim()).map(|meta| meta.permissions().mode() & 0o777);
                fs::write(folder.0.join("task.release"), "").unwrap();
                (call.join().unwrap(), cwd, mode.unwrap())
            });
            fs::remove_file(folder.0.join("task.release")).unwrap();
            fs::remove_file(folder.0.join("task.cwd")).unwrap();
            assert_eq!(result.is_ok(), code == 0);
            assert_eq!(mode, 0o700);
            assert!(!Path::new(cwd.trim()).exists());
            assert_ne!(previous.as_ref(), Some(&cwd));
            previous = Some(cwd);
        }
    }
    #[test]
    fn sticky_world_writable_program_folder_is_allowed() {
        let folder = Folder::new();
        let provider = folder.script(&printed(DONE, 0));
        fs::set_permissions(&folder.0, fs::Permissions::from_mode(0o1777)).unwrap();
        let result = folder.call(&provider);
        fs::set_permissions(&folder.0, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(result.unwrap().output, json!({"answer":7}));
    }
    #[test]
    fn world_writable_program_folder_is_refused_without_ledger() {
        let folder = Folder::new();
        let provider = folder.script(&printed(DONE, 0));
        fs::set_permissions(&folder.0, fs::Permissions::from_mode(0o777)).unwrap();
        let result = folder.call(&provider);
        fs::set_permissions(&folder.0, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(result.is_err(), "a world-writable folder must be refused");
        assert_eq!(
            result.unwrap_err().to_string(),
            "Voice won't run your command from a place other people on this computer can change; move it somewhere only you can write to."
        );
        assert!(!folder.0.join("task").exists());
        assert!(folder.lines().is_empty());
    }
    #[test]
    fn world_writable_program_file_is_refused_without_ledger() {
        let folder = Folder::new();
        let provider = folder.script(&printed(DONE, 0));
        fs::set_permissions(&provider.command.argv[0], fs::Permissions::from_mode(0o777)).unwrap();
        let result = folder.call(&provider);
        assert!(result.is_err(), "a world-writable program must be refused");
        assert_eq!(
            result.unwrap_err().to_string(),
            "Voice won't run your command from a place other people on this computer can change; move it somewhere only you can write to."
        );
        assert!(!folder.0.join("task").exists());
        assert!(folder.lines().is_empty());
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
    fn debug_omits_argument_text() {
        let argument = "invented-argument-key-pg2a";
        let command = OwnCommand::new(
            vec!["/invented/command".into(), argument.into()],
            vec!["INVENTED_VARIABLE".into()],
            "invented:small",
            "own-machines",
            None,
        )
        .unwrap();
        let debug = format!("{command:?}");
        assert!(!debug.contains(argument));
        assert!(debug.contains("/invented/command"));
        assert!(debug.contains("argument_count: 1"));
        assert!(debug.contains("INVENTED_VARIABLE"));
        assert!(debug.contains("invented:small"));
    }
    #[test]
    fn settings_rules_have_distinct_messages() {
        let valid = || vec!["/invented/command".to_string()];
        let bad = |argv: Vec<String>, env: Vec<String>, model: &str, reach: &str, message: &str| {
            assert_eq!(
                OwnCommand::new(argv, env, model, reach, None)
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
            text::COMMAND_THIRD_PARTY_CONSENT,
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
                Reach::OwnMachines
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

    // PG2c: the CLI's check, the words, the guard's hint and the worked Codex example.
    fn third_party(argv: Vec<String>) -> CommandProvider {
        CommandProvider::new(
            OwnCommand::new(
                argv,
                vec![],
                "test-model",
                "third-party",
                Some("2026-12-01"),
            )
            .unwrap(),
        )
    }
    fn sealed_call(folder: &Folder, provider: &CommandProvider) -> Result<Reply> {
        let session = Session::open(&folder.0, "wren", Cap::default()).unwrap();
        let schema = json!({"type":"object","properties":{"answer":{"type":"string"}}});
        let brief = Brief {
            sources: &[Source::Mail],
            step: "label",
            system: "Invented system words.",
            prompt: "Invented prompt words.",
            model: "ignored",
            schema: &schema,
        };
        let sealed = Sealed::for_test(
            &brief,
            provider.id(),
            provider.name(),
            vec![(Source::Mail, Ceiling::AnyConsented)],
        );
        provider.call(&session, &sealed)
    }
    fn codex_example(folder: &Folder, answer: &str) -> CommandProvider {
        let example = folder.0.join("codex-command");
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/examples/codex-command"),
            &example,
        )
        .unwrap();
        fs::set_permissions(&example, fs::Permissions::from_mode(0o755)).unwrap();
        let fake = folder.0.join("codex");
        let dir = folder.0.display();
        fs::write(
            &fake,
            format!(
                "#!/bin/sh\n/usr/bin/printf '%s\\n' \"$@\" > \"{dir}/argv\"\n/bin/cat > \"{dir}/stdin\"\n/bin/cat \"{dir}/stdin\"\n/bin/cat \"{dir}/stdin\" >&2\nout=''\nprev=''\nfor a in \"$@\"; do if [ \"$prev\" = -o ]; then out=$a; fi; prev=$a; done\n{answer}\n"
            ),
        )
        .unwrap();
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
        third_party(vec![
            example.to_str().unwrap().into(),
            fake.to_str().unwrap().into(),
        ])
    }

    #[test]
    fn check_refuses_what_a_call_refuses() {
        let folder = Folder::new();
        let good = folder.script(&printed(DONE, 0));
        good.command.check().unwrap();
        let missing = OwnCommand::new(
            vec![folder.0.join("missing").to_str().unwrap().into()],
            vec![],
            "model",
            "own-machines",
            None,
        )
        .unwrap();
        assert_eq!(
            missing.check().unwrap_err().to_string(),
            text::COMMAND_NOT_FOUND
        );
        let program = folder.0.join("fake-command");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o757)).unwrap();
        assert_eq!(
            good.command.check().unwrap_err().to_string(),
            text::COMMAND_PROGRAM_UNSAFE
        );
        assert!(folder.lines().is_empty());
    }

    #[test]
    fn command_words_name_the_argv_reach_and_variables_never_values() {
        let own = OwnCommand::new(
            vec!["/invented/answer".into(), "b c".into()],
            vec![],
            "local-model",
            "own-machines",
            None,
        )
        .unwrap();
        assert_eq!(own.argv(), ["/invented/answer", "b c"]);
        assert_eq!(own.model(), "local-model");
        assert_eq!(
            text::command(&own),
            format!(
                "Your command: [\"/invented/answer\",\"b c\"], model local-model.\nYou said it stays on your own machines, so steps with data you keep on your own machines can go to it. Voice can't check where it sends things: if it reaches any company's service, set it again with --reach third-party.\n{}",
                text::COMMAND_NOT_TOOL_LESS
            )
        );
        let far = OwnCommand::new(
            vec!["/invented/answer".into()],
            vec!["ANSWER_KEY".into(), "ANSWER_URL".into()],
            "m1",
            "third-party",
            Some("2026-12-01"),
        )
        .unwrap();
        assert_eq!(far.env(), ["ANSWER_KEY", "ANSWER_URL"]);
        assert_eq!(
            text::command(&far),
            format!(
                "Your command: [\"/invented/answer\"], model m1.\nYou said it sends records to another company, and you agreed on 2026-12-01, so only steps with data you allow to go to other companies go to it.\nVoice passes it these environment variables when they're set: ANSWER_KEY, ANSWER_URL. Keep secrets there, never in its arguments, which other programs on this computer can see while it runs.\n{}",
                text::COMMAND_NOT_TOOL_LESS
            )
        );
    }

    #[test]
    fn a_chosen_third_party_command_hints_at_choosing_another_ai() {
        let provider = third_party(vec!["/invented/answer".into()]);
        let error = Guard::new(vec![&provider as &dyn Provider], Ceilings::defaults())
            .route(&[Source::Mail])
            .err()
            .unwrap()
            .to_string();
        assert!(error.starts_with("Nothing was sent."), "{error}");
        assert!(error.ends_with(text::COMMAND_HINT), "{error}");
        assert!(!error.contains(text::SELF_HOSTED_HINT));
    }

    #[test]
    fn codex_example_runs_codex_read_only_and_returns_its_answer() {
        let folder = Folder::new();
        let provider = codex_example(
            &folder,
            "/usr/bin/printf '%s' '{\"answer\":\"yes\"}' > \"$out\"",
        );
        let reply = sealed_call(&folder, &provider).unwrap();
        assert_eq!(reply.output, json!({"answer": "yes"}));
        let argv = fs::read_to_string(folder.0.join("argv")).unwrap();
        let argv: Vec<&str> = argv.lines().collect();
        assert_eq!(argv[0], "exec");
        assert!(
            argv.windows(2)
                .any(|pair| pair == ["--sandbox", "read-only"])
        );
        assert!(argv.contains(&"--ephemeral"));
        assert!(
            argv.windows(2)
                .any(|pair| pair == ["--model", "test-model"])
        );
        assert_eq!(argv.last(), Some(&"-"));
        let stdin = fs::read_to_string(folder.0.join("stdin")).unwrap();
        assert!(stdin.starts_with("Invented system words.\n\nInvented prompt words.\n\n"));
        assert!(stdin.contains(
            "Reply with one JSON object, and nothing else, that matches this JSON schema:"
        ));
        assert!(stdin.contains("\"answer\""));
    }

    #[test]
    fn codex_example_needs_an_absolute_codex_path() {
        let folder = Folder::new();
        let good = codex_example(&folder, "/usr/bin/printf '{}' > \"$out\"");
        // The fake codex is first on PATH, so a bare name would find it if the example looked.
        let _lock = ENV_LOCK.lock().unwrap();
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut first = folder.0.clone().into_os_string();
        first.push(":");
        first.push(&path);
        unsafe { std::env::set_var("PATH", &first) };
        let results: Vec<_> = [
            vec![good.command.argv[0].clone()],
            vec![good.command.argv[0].clone(), "codex".into()],
        ]
        .into_iter()
        .map(|argv| sealed_call(&folder, &third_party(argv)))
        .collect();
        unsafe { std::env::set_var("PATH", &path) };
        for result in results {
            assert_eq!(result.unwrap_err().to_string(), text::COMMAND_FAILED);
        }
        assert!(!folder.0.join("argv").exists(), "codex must not run");
    }

    #[test]
    fn codex_example_reads_a_fenced_answer() {
        let folder = Folder::new();
        let provider = codex_example(
            &folder,
            "/usr/bin/printf '```json\\n{\"answer\":\"yes\"}\\n```\\n' > \"$out\"",
        );
        assert_eq!(
            sealed_call(&folder, &provider).unwrap().output,
            json!({"answer": "yes"})
        );
    }

    #[test]
    fn codex_example_fails_plainly_when_codex_does() {
        for answer in [
            "exit 1",
            "/usr/bin/printf '%s' '{\"answer\":\"yes\"}' > \"$out\"; exit 1",
            "/usr/bin/printf 'not json' > \"$out\"",
            "/usr/bin/printf '[1]' > \"$out\"",
            "exit 0",
        ] {
            let folder = Folder::new();
            let provider = codex_example(&folder, answer);
            assert_eq!(
                sealed_call(&folder, &provider).unwrap_err().to_string(),
                text::COMMAND_FAILED,
                "{answer}"
            );
        }
    }
}
