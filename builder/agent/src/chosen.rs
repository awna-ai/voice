//! The providers one assistant's model steps run on: Claude Code, a model server, or their own command.
use crate::{
    claude::{self, Claude},
    command::CommandProvider,
    provider::Provider,
    self_hosted::SelfHosted,
    text,
};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};
use voice_core::{
    error::Error,
    member::{Member, ProviderChoice, provider_choice},
};

#[derive(Debug)]
pub enum Problem {
    /// The model server's or command's settings could not be read.
    Settings(Error),
    /// The assistant is set to its model server and none is set up.
    NoServer,
    /// The assistant is set to its own command and none is set up.
    NoCommand,
    /// Claude Code could not be found or checked; the error is `find_in`'s or `check`'s own.
    Claude(Error),
}
impl From<Problem> for Error {
    fn from(problem: Problem) -> Self {
        match problem {
            Problem::Settings(error) | Problem::Claude(error) => error,
            Problem::NoServer => Error::Invalid(text::CHOSEN_NO_SERVER.into()),
            Problem::NoCommand => Error::Invalid(text::CHOSEN_NO_COMMAND.into()),
        }
    }
}

/// Claude Code, a model server, or the person's own command, in routing order.
/// Found, never checked: `check` says whether a chosen Claude Code is ready.
/// Always holds at least one provider: `choose_with` never constructs an empty choice.
pub struct Chosen {
    claude: Option<Claude>,
    server: Option<SelfHosted>,
    command: Option<CommandProvider>,
}

pub fn choose(
    home: &Path,
    path: Option<&OsStr>,
    fallbacks: &[PathBuf],
    member: &Member,
) -> Result<Chosen, Problem> {
    choose_with(home, member, &mut || claude::find_in(home, path, fallbacks))
}

pub fn choose_with(
    home: &Path,
    member: &Member,
    find: &mut dyn FnMut() -> Result<Claude, Error>,
) -> Result<Chosen, Problem> {
    let choice = provider_choice(member);
    if choice == Some(ProviderChoice::Command) {
        let command = CommandProvider::load(home, &member.slug)
            .map_err(Problem::Settings)?
            .ok_or(Problem::NoCommand)?;
        return Ok(Chosen {
            claude: None,
            server: None,
            command: Some(command),
        });
    }
    if choice == Some(ProviderChoice::SelfHosted) {
        let server = SelfHosted::load(home, &member.slug)
            .map_err(Problem::Settings)?
            .ok_or(Problem::NoServer)?;
        return Ok(Chosen {
            claude: None,
            server: Some(server),
            command: None,
        });
    }
    let claude = match find() {
        Err(Error::Invalid(message)) if choice.is_none() && message == text::NOT_INSTALLED => {
            let server = SelfHosted::load(home, &member.slug)
                .map_err(Problem::Settings)?
                .ok_or(Problem::Claude(Error::Invalid(message)))?;
            return Ok(Chosen {
                claude: None,
                server: Some(server),
                command: None,
            });
        }
        found => found.map_err(Problem::Claude)?,
    };
    let server = SelfHosted::load(home, &member.slug).map_err(Problem::Settings)?;
    Ok(Chosen {
        claude: Some(claude),
        server,
        command: None,
    })
}
impl Chosen {
    /// The first provider's kind, in `providers()` order; this choice is never empty.
    pub fn choice(&self) -> ProviderChoice {
        if self.claude.is_some() {
            ProviderChoice::ClaudeCode
        } else if self.server.is_some() {
            ProviderChoice::SelfHosted
        } else {
            ProviderChoice::Command
        }
    }
    /// The first provider's default, in `providers()` order; this choice is never empty.
    pub fn default_model(&self) -> &str {
        self.providers()[0].default_model()
    }
    /// The first provider's short name, in `providers()` order; this choice is never empty.
    pub fn short_name(&self) -> &'static str {
        self.providers()[0].short_name()
    }
    /// In the guard's order: Claude Code, then the model server, then the person's own command.
    pub fn providers(&self) -> Vec<&dyn Provider> {
        let mut providers: Vec<&dyn Provider> = vec![];
        if let Some(claude) = &self.claude {
            providers.push(claude);
        }
        if let Some(server) = &self.server {
            providers.push(server);
        }
        if let Some(command) = &self.command {
            providers.push(command);
        }
        providers
    }
    /// Checks Claude Code when chosen and returns its subscription flag; otherwise `false`.
    pub fn check(&self, home: &Path) -> Result<bool, Problem> {
        match &self.claude {
            Some(claude) => claude
                .check(home)
                .map(|ready| ready.subscription)
                .map_err(Problem::Claude),
            None => Ok(false),
        }
    }
    pub fn uses_claude(&self) -> bool {
        self.claude.is_some()
    }
    pub fn with_stop(mut self, stop: Arc<AtomicBool>) -> Self {
        self.claude = self
            .claude
            .map(|claude| claude.with_stop(Arc::clone(&stop)));
        self.server = self
            .server
            .map(|server| server.with_stop(Arc::clone(&stop)));
        self.command = self.command.map(|command| command.with_stop(stop));
        self
    }
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.claude = self.claude.map(|claude| claude.with_timeout(timeout));
        self.server = self.server.map(|server| server.with_timeout(timeout));
        self.command = self.command.map(|command| command.with_timeout(timeout));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{command, self_hosted::Server};
    use serde_json::json;
    use std::{
        fs,
        sync::atomic::{AtomicUsize, Ordering},
    };
    use voice_ingest::private::write_private;

    static NEXT: AtomicUsize = AtomicUsize::new(0);
    struct Home(PathBuf);
    impl Home {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "voice-chosen-pg2b-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn command(&self, bytes: &[u8]) {
            write_private(&self.0, "pebble", command::FILE, bytes).unwrap();
        }
    }
    impl Drop for Home {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    fn member(choice: Option<&str>) -> Member {
        let mut member: Member =
            serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
        member.slug = "pebble".into();
        if let Some(choice) = choice {
            member.extra.insert("provider".into(), json!(choice));
        }
        member
    }
    const COMMAND: &[u8] = br#"{"argv":["/invented/command"],"env":[],"model":"invented:small","reach":"own-machines"}"#;

    #[test]
    fn command_is_the_only_provider_even_with_a_saved_server() {
        let home = Home::new();
        home.command(COMMAND);
        Server::new("http://127.0.0.1:1", "invented:server", false)
            .unwrap()
            .save(&home.0, "pebble")
            .unwrap();
        let found = choose_with(&home.0, &member(Some("command")), &mut || {
            panic!("a command must never look for Claude Code")
        })
        .unwrap();
        assert_eq!(found.providers().len(), 1);
        assert_eq!(found.providers()[0].id(), "command");
        assert_eq!(found.choice(), ProviderChoice::Command);
        assert_eq!(found.default_model(), "invented:small");
        assert!(!found.check(&home.0).unwrap());
    }
    #[test]
    fn command_never_loads_the_model_server() {
        let home = Home::new();
        home.command(COMMAND);
        write_private(&home.0, "pebble", "self-hosted.json", b"damaged").unwrap();
        assert!(
            choose_with(&home.0, &member(Some("command")), &mut || panic!(
                "do not look for Claude Code"
            ))
            .is_ok()
        );
    }
    #[test]
    fn command_requires_saved_settings_and_preserves_its_problem() {
        let home = Home::new();
        let problem = choose_with(&home.0, &member(Some("command")), &mut || {
            panic!("do not look for Claude Code")
        })
        .err()
        .unwrap();
        assert!(matches!(problem, Problem::NoCommand));
        assert_eq!(
            Error::from(problem).to_string(),
            "This assistant is set to use your own command, and none is set up for it yet."
        );
    }
    #[test]
    fn command_reports_damaged_settings() {
        let home = Home::new();
        home.command(b"damaged");
        assert!(matches!(
            choose_with(&home.0, &member(Some("command")), &mut || panic!(
                "do not look for Claude Code"
            )),
            Err(Problem::Settings(_))
        ));
    }
    #[test]
    fn other_choices_never_read_command_settings() {
        let home = Home::new();
        home.command(b"damaged");
        for choice in [None, Some("claude-code")] {
            let found = choose_with(&home.0, &member(choice), &mut || {
                Ok(Claude::at(home.0.join("claude"), home.0.join("profile")))
            })
            .unwrap();
            assert!(found.uses_claude());
            assert_eq!(found.choice(), ProviderChoice::ClaudeCode);
        }
    }
}
