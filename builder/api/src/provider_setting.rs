//! Finding and saving the provider an assistant uses, without running a model.
use crate::{
    assistants::{home, listed},
    chosen,
    dto::{
        CommandReach, CommandSummary, Failure, ProviderKind, ProviderRequest, ProviderSetting,
        ServerSummary, SlugRequest,
    },
    history::{BUSY, FIND, PERMISSION, failure, readable},
};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};
use voice_agent::{
    claude,
    command::OwnCommand,
    hosted::{self, Hosted},
    provider::Reach,
    self_hosted::Server,
};
use voice_core::{
    error::Error,
    member::{ProviderChoice, provider_choice},
    provider_setting::set_provider,
};
use voice_ingest::private;

const READ: &str = "Voice couldn't read which AI this assistant uses. Close it and open it again.";
const SAVE: &str = "Voice couldn't save the choice. Try again.";
const SET_UP_COMMAND: &str = "Set up your own command for this assistant first.";
const SET_UP_HOSTED: &str = "Set up a hosted AI service for this assistant first.";
const SET_UP: &str = "Set up a model server for this assistant first. For now that is done in the terminal, with voice self-hosted set.";
type Result<T> = std::result::Result<T, Failure>;

fn kind(choice: ProviderChoice) -> ProviderKind {
    match choice {
        ProviderChoice::ClaudeCode => ProviderKind::ClaudeCode,
        ProviderChoice::SelfHosted => ProviderKind::SelfHosted,
        ProviderChoice::Command => ProviderKind::Command,
        ProviderChoice::Hosted => ProviderKind::Hosted,
    }
}

fn show_in(
    home: &Path,
    path: Option<&OsStr>,
    fallbacks: &[PathBuf],
    request: SlugRequest,
) -> Result<ProviderSetting> {
    let member = readable(home, &request.slug)?;
    let server = Server::load(home, &request.slug).ok().flatten();
    let command = OwnCommand::load(home, &request.slug).ok().flatten();
    let in_use = chosen::find(home, path, fallbacks, &member, READ)
        .ok()
        .map(|found| kind(found.choice()));
    Ok(ProviderSetting {
        chosen: provider_choice(&member).map(kind),
        in_use,
        server: server.map(|server| ServerSummary {
            address: server.url().to_owned(),
            model: server.model().to_owned(),
            network: server.network(),
        }),
        command: command.map(|command| CommandSummary {
            program: command.argv()[0].to_owned(),
            model: command.model().to_owned(),
            reach: match command.reach() {
                Reach::OwnMachines => CommandReach::OwnMachines,
                _ => CommandReach::ThirdParty,
            },
            consented_on: command.consented_on().map(str::to_owned),
        }),
    })
}

pub fn assistant_provider_in(home: &Path, request: SlugRequest) -> Result<ProviderSetting> {
    show_in(
        home,
        std::env::var_os("PATH").as_deref(),
        &claude::fallbacks(home),
        request,
    )
}

pub fn set_assistant_provider_in(home: &Path, request: ProviderRequest) -> Result<ProviderSetting> {
    set_after(home, request, &mut || {})
}

// The callback pins consent withdrawal and a removed state folder before the lock.
fn set_after(
    home: &Path,
    request: ProviderRequest,
    between: &mut dyn FnMut(),
) -> Result<ProviderSetting> {
    readable(home, &request.slug)?;
    between();
    let _lock = private::lock_existing_state(home, &request.slug).map_err(|error| match error {
        Error::Invalid(message) if message == private::BUSY => failure(BUSY),
        Error::Io { source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
            failure(PERMISSION)
        }
        _ => failure(SAVE),
    })?;
    if !crate::read_consent(home, &request.slug).agreed {
        return Err(failure(PERMISSION));
    }
    let choice = match request.provider {
        ProviderKind::ClaudeCode => ProviderChoice::ClaudeCode,
        ProviderKind::Command => {
            if OwnCommand::load(home, &request.slug)
                .map_err(|_| failure(SAVE))?
                .is_none()
            {
                return Err(failure(SET_UP_COMMAND));
            }
            ProviderChoice::Command
        }
        ProviderKind::Hosted => {
            if Hosted::load(home, &request.slug)
                .map_err(|_| failure(SAVE))?
                .is_none()
                || !hosted::has_key(home, &request.slug).map_err(|_| failure(SAVE))?
            {
                return Err(failure(SET_UP_HOSTED));
            }
            ProviderChoice::Hosted
        }
        ProviderKind::SelfHosted => {
            if Server::load(home, &request.slug)
                .map_err(|_| failure(SAVE))?
                .is_none()
            {
                return Err(failure(SET_UP));
            }
            ProviderChoice::SelfHosted
        }
    };
    let assistant = listed(home, &request.slug)?;
    set_provider(&assistant.dir, choice).map_err(|_| failure(SAVE))?;
    assistant_provider_in(home, SlugRequest { slug: request.slug })
}

pub fn assistant_provider(request: SlugRequest) -> Result<ProviderSetting> {
    assistant_provider_in(&home(FIND)?, request)
}

pub fn set_assistant_provider(request: ProviderRequest) -> Result<ProviderSetting> {
    set_assistant_provider_in(&home(FIND)?, request)
}

#[cfg(test)]
#[path = "provider_setting_tests.rs"]
mod tests;
