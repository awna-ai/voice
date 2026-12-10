//! The provider one assistant's model steps run on: Claude Code, or the person's own model server.
use crate::{
    claude::{self, Claude},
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
    /// The model server's settings could not be read.
    Settings(Error),
    /// The assistant is set to its model server and none is set up.
    NoServer,
    /// Claude Code could not be found or checked; the error is `find_in`'s or `check`'s own.
    Claude(Error),
}
impl From<Problem> for Error {
    fn from(problem: Problem) -> Self {
        match problem {
            Problem::Settings(error) | Problem::Claude(error) => error,
            Problem::NoServer => Error::Invalid(text::CHOSEN_NO_SERVER.into()),
        }
    }
}

/// Found, never checked: `check` says whether a chosen Claude Code is ready.
/// Always holds at least one provider: `choose_with` never constructs an empty choice.
pub struct Chosen {
    claude: Option<Claude>,
    server: Option<SelfHosted>,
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
    if choice == Some(ProviderChoice::SelfHosted) {
        let server = SelfHosted::load(home, &member.slug)
            .map_err(Problem::Settings)?
            .ok_or(Problem::NoServer)?;
        return Ok(Chosen {
            claude: None,
            server: Some(server),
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
            });
        }
        found => found.map_err(Problem::Claude)?,
    };
    let server = SelfHosted::load(home, &member.slug).map_err(Problem::Settings)?;
    Ok(Chosen {
        claude: Some(claude),
        server,
    })
}
impl Chosen {
    /// The first provider's default, in `providers()` order; this choice is never empty.
    pub fn default_model(&self) -> &str {
        self.providers()[0].default_model()
    }
    /// The first provider's short name, in `providers()` order; this choice is never empty.
    pub fn short_name(&self) -> &'static str {
        self.providers()[0].short_name()
    }
    /// In the guard's order: Claude Code when it is chosen, then the model server when one is set up.
    pub fn providers(&self) -> Vec<&dyn Provider> {
        let mut providers: Vec<&dyn Provider> = vec![];
        if let Some(claude) = &self.claude {
            providers.push(claude);
        }
        if let Some(server) = &self.server {
            providers.push(server);
        }
        providers
    }
    /// Checks Claude Code when it is chosen, and returns its subscription flag; `false` when only the server is.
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
        self.server = self.server.map(|server| server.with_stop(stop));
        self
    }
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.claude = self.claude.map(|claude| claude.with_timeout(timeout));
        self.server = self.server.map(|server| server.with_timeout(timeout));
        self
    }
}
