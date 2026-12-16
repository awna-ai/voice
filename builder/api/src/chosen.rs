//! The app's error messages for an assistant's chosen provider.
use crate::{assistants::claude_message, dto::Failure, history::failure};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};
use voice_agent::{
    chosen::{self, Problem},
    provider::Provider,
};
use voice_core::member::Member;

pub(crate) const NO_SERVER: &str = voice_agent::text::CHOSEN_NO_SERVER;

pub(crate) struct Chosen {
    found: chosen::Chosen,
    pub(crate) subscription: bool,
}
impl Chosen {
    pub(crate) fn default_model(&self) -> &str {
        self.found.default_model()
    }
    pub(crate) fn providers(&self) -> Vec<&dyn Provider> {
        self.found.providers()
    }
}

/// `settings` is the caller's message for a server setting that can't be read.
pub(crate) fn choose(
    home: &Path,
    path: Option<&OsStr>,
    fallbacks: &[PathBuf],
    member: &Member,
    settings: &str,
) -> Result<Chosen, Failure> {
    let found = find(home, path, fallbacks, member, settings)?;
    let subscription = found
        .check(home)
        .map_err(|error| problem(error, settings))?;
    Ok(Chosen {
        found,
        subscription,
    })
}

pub(crate) fn find(
    home: &Path,
    path: Option<&OsStr>,
    fallbacks: &[PathBuf],
    member: &Member,
    settings: &str,
) -> Result<chosen::Chosen, Failure> {
    chosen::choose(home, path, fallbacks, member).map_err(|error| problem(error, settings))
}

pub(crate) fn problem(error: Problem, settings: &str) -> Failure {
    match error {
        Problem::Settings(_) => failure(settings),
        Problem::NoServer => failure(NO_SERVER),
        Problem::NoCommand => failure(voice_agent::text::CHOSEN_NO_COMMAND),
        Problem::NoHosted => failure(voice_agent::text::CHOSEN_NO_HOSTED),
        Problem::NoHostedKey => failure(voice_agent::text::HOSTED_NO_KEY),
        Problem::Claude(error) => failure(&claude_message(error)),
    }
}
