use clap::{Subcommand, ValueEnum};
use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};
use voice_agent::{
    chosen, claude,
    command::OwnCommand,
    hosted::{self, Hosted},
    self_hosted::Server,
    text,
};
use voice_core::{
    error::{Error, Result},
    member::{ProviderChoice, provider_choice},
    provider_setting::set_provider,
};
use voice_ingest::private::StateLock;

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
    /// Set up your own command as an AI for this assistant
    Command {
        #[command(subcommand)]
        command: CommandSettings,
    },
}

#[derive(Subcommand)]
pub enum CommandSettings {
    /// Show the command set up for this assistant
    Show { member_dir: PathBuf },
    /// Set up the command this assistant may use; it replaces any saved one
    Set {
        member_dir: PathBuf,
        #[arg(long)]
        model: String,
        /// Where the command sends what it's given: own-machines, or third-party for any company's service
        #[arg(long, value_enum)]
        reach: Reach,
        /// An environment variable to pass to the command when it's set (repeat for more)
        #[arg(long = "env", value_name = "NAME")]
        env: Vec<String>,
        /// Agree that a third-party command may get records you allow to go to other companies; Voice saves today's date
        #[arg(long)]
        agree: bool,
        /// The program's absolute path, then its arguments, after `--`
        #[arg(last = true, required = true, num_args = 1..)]
        argv: Vec<String>,
    },
    /// Remove the command set up for this assistant
    Remove { member_dir: PathBuf },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum ProviderKind {
    ClaudeCode,
    SelfHosted,
    Command,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Reach {
    OwnMachines,
    ThirdParty,
}

impl From<ProviderKind> for ProviderChoice {
    fn from(kind: ProviderKind) -> Self {
        match kind {
            ProviderKind::ClaudeCode => Self::ClaudeCode,
            ProviderKind::SelfHosted => Self::SelfHosted,
            ProviderKind::Command => Self::Command,
        }
    }
}

pub fn run(command: ProviderCommand) -> Result<()> {
    match command {
        ProviderCommand::Show { member_dir } => show(&member_dir),
        ProviderCommand::Set {
            member_dir,
            provider,
        } => set(&member_dir, ProviderChoice::from(provider)),
        ProviderCommand::Command { command } => command_settings(command),
    }
}

/// Take the assistant's state lock; a missing state folder gets `missing`'s words.
fn lock(home: &Path, slug: &str, missing: &str) -> Result<StateLock> {
    voice_ingest::private::lock_existing_state(home, slug).map_err(|error| match error {
        Error::Io { ref source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
            Error::Invalid(missing.into())
        }
        error => error,
    })
}

fn show(member_dir: &Path) -> Result<()> {
    let (member, home) = super::member_and_home(member_dir)?;
    let path = std::env::var_os("PATH");
    let in_use = chosen::choose(&home, path.as_deref(), &claude::fallbacks(&home), &member)
        .ok()
        .map(|found| found.choice());
    println!("{}", text::provider_shown(provider_choice(&member), in_use));
    if let Ok(Some(server)) = Server::load(&home, &member.slug) {
        println!("{}", text::server(&server));
    }
    if let Ok(Some(command)) = OwnCommand::load(&home, &member.slug) {
        println!("{}", text::command(&command));
    }
    Ok(())
}

fn set(member_dir: &Path, choice: ProviderChoice) -> Result<()> {
    let (member, home) = super::member_and_home(member_dir)?;
    let missing = if choice == ProviderChoice::Command {
        text::NO_STATE_FOR_COMMAND
    } else {
        text::NO_STATE_FOR_SERVER
    };
    let _lock = lock(&home, &member.slug, missing)?;
    // Choosing a server or a command needs one set up; its words follow the saved line.
    let details = match choice {
        ProviderChoice::ClaudeCode => None,
        ProviderChoice::SelfHosted => {
            let server = Server::load(&home, &member.slug)?
                .ok_or_else(|| Error::Invalid(text::SET_UP_SERVER_FIRST.into()))?;
            Some(text::server(&server))
        }
        ProviderChoice::Command => {
            let command = OwnCommand::load(&home, &member.slug)?
                .ok_or_else(|| Error::Invalid(text::SET_UP_COMMAND_FIRST.into()))?;
            Some(text::command(&command))
        }
        ProviderChoice::Hosted => {
            Hosted::load(&home, &member.slug)?
                .ok_or_else(|| Error::Invalid(text::SET_UP_HOSTED_FIRST.into()))?;
            if !hosted::has_key(&home, &member.slug)? {
                return Err(Error::Invalid(text::HOSTED_NO_KEY.into()));
            }
            None
        }
    };
    set_provider(member_dir, choice)?;
    println!("{}", text::provider_saved(choice));
    if let Some(details) = details {
        println!("{details}");
    }
    Ok(())
}

fn command_settings(command: CommandSettings) -> Result<()> {
    let member_dir = match &command {
        CommandSettings::Show { member_dir }
        | CommandSettings::Set { member_dir, .. }
        | CommandSettings::Remove { member_dir } => member_dir,
    };
    let (member, home) = super::member_and_home(member_dir)?;
    let chosen = provider_choice(&member) == Some(ProviderChoice::Command);
    match command {
        CommandSettings::Show { .. } => match OwnCommand::load(&home, &member.slug)? {
            Some(command) => println!("{}", text::command(&command)),
            None => println!("{}", text::NO_COMMAND),
        },
        CommandSettings::Set {
            model,
            reach,
            env,
            agree,
            argv,
            ..
        } => {
            let reach = match reach {
                Reach::OwnMachines => "own-machines",
                Reach::ThirdParty if !agree => {
                    return Err(Error::Invalid(text::COMMAND_AGREE_NEEDED.into()));
                }
                Reach::ThirdParty => "third-party",
            };
            // An own-machines command given --agree is refused by `OwnCommand::new`.
            let today = agree.then(|| voice_agent::ledger::local_day(SystemTime::now()));
            let command = OwnCommand::new(argv, env, &model, reach, today.as_deref())?;
            command.check()?;
            let _lock = lock(&home, &member.slug, text::NO_STATE_FOR_COMMAND)?;
            // Saving replaces the whole file, so a consent never carries over to a new command.
            command.save(&home, &member.slug)?;
            println!("{}", text::command(&command));
            if !chosen {
                println!("{}", text::COMMAND_CHOOSE_IT);
            }
        }
        CommandSettings::Remove { .. } => {
            let _lock = lock(&home, &member.slug, text::NO_STATE_FOR_COMMAND)?;
            if OwnCommand::remove(&home, &member.slug)? {
                println!("{}", text::COMMAND_REMOVED);
            } else {
                println!("{}", text::NO_COMMAND);
            }
            if chosen {
                println!("{}", text::COMMAND_REMOVED_STILL_CHOSEN);
            }
        }
    }
    Ok(())
}
