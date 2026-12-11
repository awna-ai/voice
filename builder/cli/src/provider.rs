use clap::{Subcommand, ValueEnum};
use std::path::PathBuf;
use voice_agent::{chosen, claude, self_hosted::Server, text};
use voice_core::{
    error::{Error, Result},
    member::{ProviderChoice, provider_choice},
    provider_setting::set_provider,
};

#[derive(Subcommand)]
pub enum ProviderCommand {
    /// Show which AI this assistant uses
    Show { member_dir: PathBuf },
    /// Choose which AI this assistant uses
    Set {
        member_dir: PathBuf,
        #[arg(value_enum)]
        provider: ProviderKind,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum ProviderKind {
    ClaudeCode,
    SelfHosted,
}

impl From<ProviderKind> for ProviderChoice {
    fn from(kind: ProviderKind) -> Self {
        match kind {
            ProviderKind::ClaudeCode => Self::ClaudeCode,
            ProviderKind::SelfHosted => Self::SelfHosted,
        }
    }
}

pub fn run(command: ProviderCommand) -> Result<()> {
    let member_dir = match &command {
        ProviderCommand::Show { member_dir } | ProviderCommand::Set { member_dir, .. } => {
            member_dir
        }
    };
    let (member, home) = super::member_and_home(member_dir)?;
    match command {
        ProviderCommand::Show { .. } => {
            let path = std::env::var_os("PATH");
            let in_use = chosen::choose(&home, path.as_deref(), &claude::fallbacks(&home), &member)
                .ok()
                .map(|found| {
                    if found.uses_claude() {
                        ProviderChoice::ClaudeCode
                    } else {
                        ProviderChoice::SelfHosted
                    }
                });
            println!("{}", text::provider_shown(provider_choice(&member), in_use));
            if let Ok(Some(server)) = Server::load(&home, &member.slug) {
                println!("{}", text::server(&server));
            }
        }
        ProviderCommand::Set {
            member_dir,
            provider,
        } => {
            let _lock = voice_ingest::private::lock_existing_state(&home, &member.slug).map_err(
                |error| match error {
                    Error::Io { ref source, .. }
                        if source.kind() == std::io::ErrorKind::NotFound =>
                    {
                        Error::Invalid(text::NO_STATE_FOR_SERVER.into())
                    }
                    error => error,
                },
            )?;
            let choice = ProviderChoice::from(provider);
            let server = if choice == ProviderChoice::SelfHosted {
                Some(
                    Server::load(&home, &member.slug)?
                        .ok_or_else(|| Error::Invalid(text::SET_UP_SERVER_FIRST.into()))?,
                )
            } else {
                None
            };
            set_provider(&member_dir, choice)?;
            println!("{}", text::provider_saved(choice));
            if let Some(server) = server {
                println!("{}", text::server(&server));
            }
        }
    }
    Ok(())
}
