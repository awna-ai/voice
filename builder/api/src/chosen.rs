//! The model provider an assistant's steps run on: Claude Code, or the person's own model server.
use crate::{assistants::claude_message, dto::Failure, history::failure};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};
use voice_agent::{
    claude::{self, Claude},
    provider::Provider,
    self_hosted::SelfHosted,
    text,
};
use voice_core::{
    error::Error,
    member::{Member, ProviderChoice, provider_choice},
};

pub(crate) const NO_SERVER: &str = "This assistant is set to use a model server, but none is set up for it. Set one up with `voice self-hosted set`, then try again.";

pub(crate) struct Chosen {
    claude: Option<Claude>,
    server: Option<SelfHosted>,
    pub(crate) subscription: bool,
}
impl Chosen {
    /// In the guard's order: Claude Code when it is chosen, then the model server when one is set up.
    pub(crate) fn providers(&self) -> Vec<&dyn Provider> {
        let mut providers: Vec<&dyn Provider> = vec![];
        if let Some(claude) = &self.claude {
            providers.push(claude);
        }
        if let Some(server) = &self.server {
            providers.push(server);
        }
        providers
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
    let choice = provider_choice(member);
    if choice == Some(ProviderChoice::SelfHosted) {
        let server = SelfHosted::load(home, &member.slug)
            .map_err(|_| failure(settings))?
            .ok_or_else(|| failure(NO_SERVER))?;
        return Ok(Chosen {
            claude: None,
            server: Some(server),
            subscription: false,
        });
    }
    let claude = match claude::find_in(home, path, fallbacks) {
        Err(Error::Invalid(message)) if choice.is_none() && message == text::NOT_INSTALLED => {
            let server = SelfHosted::load(home, &member.slug)
                .map_err(|_| failure(settings))?
                .ok_or_else(|| failure(&claude_message(Error::Invalid(message))))?;
            return Ok(Chosen {
                claude: None,
                server: Some(server),
                subscription: false,
            });
        }
        found => found.map_err(|e| failure(&claude_message(e)))?,
    };
    let ready = claude
        .check(home)
        .map_err(|e| failure(&claude_message(e)))?;
    let server = SelfHosted::load(home, &member.slug).map_err(|_| failure(settings))?;
    Ok(Chosen {
        claude: Some(claude),
        server,
        subscription: ready.subscription,
    })
}
