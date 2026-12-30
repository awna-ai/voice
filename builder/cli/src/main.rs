#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
use clap::{CommandFactory, Parser, Subcommand};
use std::path::{Path, PathBuf};
use voice_agent::{
    guard::Guard,
    self_hosted::{SelfHosted, Server},
};
use voice_core::ceilings::Ceilings;
use voice_core::{
    deny::DenyList,
    error::{Error, Result},
    install::{self, FileState, Places},
    json::to_python_json,
    member::{Member, ProviderChoice, provider_choice, read_member},
};
use voice_ingest::private::StateLock;
use voice_save::{
    flow::{self, Choice, GithubRemotes, MemberPaths, RemoteCheck, Saved, Saver},
    git::Git,
    github::{self, Endpoints, Github, UreqHttp},
    keychain::{Keychain, TokenStore},
    record::SaveRecord,
    text,
};
use voice_steps::input::RecordList as Records;

mod ask;
mod assistants;
mod calendar;
mod check_text;
mod growth;
mod other_panels;
mod panel;
mod provider;
mod radio;
mod record;
mod roles;
mod services;
mod skills;
mod stdin_json;

/// The `voice` command: a thin layer over the core library.
#[derive(Parser)]
#[command(
    name = "voice",
    version = voice_core::VERSION,
    about = "Build your AI assistant from your own Claude history"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum CeilingsCommand {
    /// Show where each source's data may go
    Show { member_dir: PathBuf },
    /// Set where one source's data may go
    Set {
        member_dir: PathBuf,
        source: String,
        ceiling: String,
    },
}

fn ceilings(command: CeilingsCommand) -> Result<()> {
    use voice_core::{ceilings::Source, member::Member};
    match command {
        CeilingsCommand::Show { member_dir } => {
            let member = read_member(&member_dir.join("member.json"))?;
            let ceilings = Ceilings::for_member(&member)?;
            for source in Source::ALL {
                println!(
                    "{}\t{}\t{}\t{}{}",
                    source.id(),
                    ceilings.get(source).id(),
                    if ceilings.is_set(source) {
                        "set"
                    } else {
                        "default"
                    },
                    source.name(),
                    if source.read_today() {
                        ""
                    } else {
                        " (Voice doesn't read this yet)"
                    }
                );
            }
            for agent in voice_agent::agents::AGENTS {
                println!(
                    "{}: sends what it's given to {}.",
                    agent.name,
                    voice_agent::text::reach_words(agent.reach)
                );
            }
        }
        CeilingsCommand::Set {
            member_dir,
            source,
            ceiling,
        } => {
            let home = home()?;
            let checked = checked_member(&member_dir, &home)?;
            // An assistant can have settings before it has private state. Once that folder
            // exists, use the same exclusive directory lock as builds and limit changes.
            let _lock = match voice_ingest::private::lock_existing_state(&home, &checked.slug) {
                Ok(lock) => Some(lock),
                Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
                    None
                }
                Err(error) => return Err(error),
            };
            let path = member_dir.join("member.json");
            // Re-read only public settings under the build's lock. read_text opens with
            // O_NOFOLLOW and checks the opened descriptor is a regular file.
            let text = voice_build::draft::read_text(&path, 1024 * 1024)?
                .ok_or_else(|| Error::Invalid(format!("{} is missing", path.display())))?;
            let value = serde_json::from_str(&text).map_err(|error| {
                Error::Invalid(format!(
                    "member config: {} is not JSON ({error})",
                    path.display()
                ))
            })?;
            let mut member = Member::from_value(value, &path.display().to_string())?;
            if member.slug != checked.slug {
                return Err(Error::Invalid(
                    "member.json changed while its settings were being read: try again".into(),
                ));
            }
            let value = member
                .extra
                .entry("ceilings")
                .or_insert_with(|| serde_json::json!({}));
            value
                .as_object_mut()
                .expect("validated ceilings")
                .insert(source.clone(), serde_json::Value::String(ceiling));
            // Use the member validator so command-line ids have the same errors as file settings.
            let member = Member::from_value(
                serde_json::to_value(member).expect("member serializes"),
                &path.display().to_string(),
            )?;
            let source = Source::from_id(&source).expect("validated source");
            let ceilings = Ceilings::for_member(&member)?;
            voice_build::draft::write_member(&member_dir, &member)?;
            println!(
                "{} now stays {}.",
                source.name(),
                ceilings.get(source).words()
            );
        }
    }
    Ok(())
}

#[derive(Subcommand)]
enum Command {
    /// Check a text for private details, and print only the kinds found
    #[command(
        long_about = "Check a text for private details, and print only the kinds found.\n\nThe text is only ever read from stdin as UTF-8, at most 64 KiB, and must not be given as an argument. An allowed phrase on the person's list is skipped by that list's own checks, and by the checks for keys, ticket ids and private addresses that run with them. The member's filters and Voice's other checks can still report it, and so can a simplified copy that changes the phrase. For a program calling this command, put -- before the folder, because --help also exits 0. A text near the size limit can take several seconds; a check that was stopped did not finish, so its text is not clean.\n\nExit 0 means none of the patterns Voice and the person listed was found in the text, or in the simplified copies of it that Voice also reads; stdout is empty. It is not a promise that nothing private is in it. The patterns allow for common formatting, and the copies undo it: extra spaces, tabs and line breaks; a hyphen at the end of a line; the marks > # * _ ~ | / \\ - and a backtick between words; curly apostrophes and hyphens; most hidden characters; JSON escapes. A listed phrase can still be missed when several of these are combined, when a mark is inside a word or beside a number, or when a slash or a bar stands where a pattern with a mark of its own has a space: x-ray/results is not found for the pattern x-ray results. A part of the personal or secret filter, or a pattern on the person's list, that Voice can't read loosely is read only as it is written, on the text and its copies. A word broken without a hyphen, a different spelling or HTML between the words is not found. Email addresses, keys and numbers are found only as they are normally written: (202)555-0147 and 202/555/0147 are not found.\nExit 3 means something was found; stdout holds the sorted kinds, one per line, with no repeats.\nExit 5 means Voice's own checks found nothing, but this assistant has no anonymizer list, so nothing from the person's own list was checked; stdout is empty.\nExit 4 means Voice's own checks found nothing, but the requested model check did not run; stdout is empty.\nEvery other exit means the text was not checked: 1 for an error, 2 for wrong usage, 101 for a crash; stdout is empty.\n\nFindings (3) take precedence over a missing list (5), then a model check that did not run (4). Every note that applies goes to stderr. Only exit 0 is clean."
    )]
    CheckText {
        member_dir: PathBuf,
        /// Also ask this assistant's own model server, if one is set up; it can add a finding, never clear one
        #[arg(long)]
        model_check: bool,
    },
    /// Ask your assistant one question
    Ask {
        member_dir: PathBuf,
        #[arg(long)]
        question_file: PathBuf,
        #[arg(long = "with", action = clap::ArgAction::Append)]
        capabilities: Vec<String>,
    },
    /// List, suggest and save roles, and read or show their taste files
    Roles {
        #[command(subcommand)]
        command: roles::RolesCommand,
    },
    /// Skills on this computer, and which ones your assistant may copy
    Skills {
        #[command(subcommand)]
        command: skills::SkillsCommand,
    },
    /// Copy the skills you agreed to, with private details taken out
    Anonymize {
        member_dir: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Show or change where your assistant's data may go
    Ceilings {
        #[command(subcommand)]
        command: CeilingsCommand,
    },
    /// Ask a panel of your assistants
    Panel {
        #[command(subcommand)]
        command: panel::PanelCommand,
    },
    /// Check or install the Radio that links your computers
    Radio {
        #[command(subcommand)]
        command: radio::RadioCommand,
    },
    /// Make a new assistant in your Claude folder
    New {
        name: String,
        #[arg(long)]
        principal: String,
        #[arg(long, default_value = "they/them")]
        pronouns: String,
        #[arg(long, default_value = "they/them")]
        principal_pronouns: String,
        #[arg(long)]
        bring_in: bool,
        #[arg(long = "leave", requires = "bring_in")]
        leave: Vec<String>,
        #[arg(long)]
        claude_home: Option<PathBuf>,
    },
    /// Look for an older assistant before making one
    Existing {
        name: String,
        #[arg(long)]
        claude_home: Option<PathBuf>,
    },
    /// List your assistants
    Assistants,
    /// Your permission for Voice to read your history
    Consent {
        #[command(subcommand)]
        command: ConsentCommand,
    },
    /// Delete a member's private history and build drafts.
    Forget {
        member_dir: PathBuf,
        #[arg(long)]
        yes: bool,
    },
    /// Make files for a claude.ai Project.
    Pack {
        member_dir: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Turn an assistant on in Claude Code.
    On {
        member_dir: PathBuf,
        #[arg(long)]
        replace_old: bool,
        #[arg(long)]
        claude_home: Option<PathBuf>,
    },
    /// Turn the assistant off in Claude Code.
    Off {
        #[arg(long)]
        claude_home: Option<PathBuf>,
    },
    /// Show the assistant turned on in Claude Code.
    Status {
        #[arg(long)]
        claude_home: Option<PathBuf>,
    },
    /// Check an assistant's folder for anything private before it is shared.
    PrivacyCheck { folder: PathBuf },
    /// Read your Claude Code history into your assistant's private folder.
    Mine {
        member_dir: PathBuf,
        #[arg(long)]
        projects: Option<PathBuf>,
        #[arg(long, default_value = "decisions-claude-code.jsonl")]
        out: String,
        #[arg(long, conflicts_with = "cutoff", allow_hyphen_values = true)]
        holdout: Option<String>,
        #[arg(long)]
        cutoff: Option<String>,
        #[arg(long)]
        dry_run: bool,
    },
    /// Combine your histories into one set of decisions, and set aside the newest to test with.
    Merge {
        member_dir: PathBuf,
        #[arg(long = "in", num_args = 1.., action = clap::ArgAction::Append)]
        inputs: Vec<String>,
        #[arg(long, num_args = 1.., action = clap::ArgAction::Append)]
        train: Vec<String>,
        #[arg(long, num_args = 1.., action = clap::ArgAction::Append)]
        rounds: Vec<String>,
        #[arg(long, default_value = "decisions.jsonl")]
        out: String,
        #[arg(long, conflicts_with = "cutoff", allow_hyphen_values = true)]
        holdout: Option<String>,
        #[arg(long)]
        cutoff: Option<String>,
        #[arg(long)]
        dry_run: bool,
    },
    /// Set aside the held-out questions and their answers for the test.
    Split {
        member_dir: PathBuf,
        #[arg(long, default_value = "decisions.jsonl")]
        corpus: String,
        #[arg(long, default_value = "heldout-questions.jsonl")]
        questions: String,
        #[arg(long, default_value = "heldout-answers.jsonl")]
        answers: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Cut your history into parts small enough to label.
    Chunk {
        member_dir: PathBuf,
        #[arg(long, default_value = "decisions.jsonl")]
        corpus: String,
        #[arg(long, default_value = "chunks")]
        out_dir: String,
        #[arg(long, default_value_t = 300, value_parser = clap::value_parser!(u64).range(1..))]
        size: u64,
    },
    /// Check one part's labels against the assistant's kinds of decision.
    CheckLabels {
        member_dir: PathBuf,
        #[arg(long)]
        chunk: String,
        #[arg(long)]
        labels: String,
        #[arg(long, value_parser = ["train", "heldout"])]
        mode: String,
    },
    /// Count how you decided, for each kind of decision.
    Tally {
        member_dir: PathBuf,
        #[arg(long, default_value = "decisions.jsonl")]
        corpus: String,
        #[arg(long)]
        labels: String,
        #[arg(long)]
        json: bool,
    },
    /// Group your labelled decisions, ready to be written up.
    DistilIn {
        member_dir: PathBuf,
        #[arg(long, default_value = "decisions.jsonl")]
        corpus: String,
        #[arg(long)]
        labels: String,
        #[arg(long, default_value = "distil")]
        out_dir: String,
    },
    /// Score the test's guesses against what you really chose.
    Score {
        member_dir: PathBuf,
        #[arg(long, default_value = "heldout-answers.jsonl")]
        answers: String,
        #[arg(long)]
        labels: String,
        #[arg(long)]
        predictions: String,
        #[arg(long)]
        json: bool,
    },
    /// Find the past decisions closest to a question.
    Similar {
        member_dir: PathBuf,
        #[arg(long, default_value = "decisions.jsonl")]
        corpus: String,
        #[arg(long, required_unless_present = "stdin", conflicts_with = "stdin")]
        query: Option<String>,
        #[arg(long)]
        stdin: bool,
        #[arg(long, default_value_t = 6)]
        k: usize,
        #[arg(long)]
        json: bool,
    },
    /// Keep one decision the assistant made, or your answer to one it handed back.
    #[command(disable_help_flag = true)]
    Record {
        #[arg(allow_hyphen_values = true)]
        member_dir: PathBuf,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Check that a draft repeats no run of words from your history.
    Shingle {
        member_dir: PathBuf,
        #[arg(long)]
        doc: PathBuf,
        #[arg(long = "corpus", num_args = 1.., required = true)]
        corpora: Vec<String>,
        #[arg(long, default_value_t = 6, value_parser = clap::value_parser!(u64).range(1..))]
        n: u64,
    },
    /// Add a round of questions you answered outside Claude.
    Round {
        member_dir: PathBuf,
        #[arg(long)]
        name: String,
        #[arg(long)]
        questions: String,
        #[arg(long)]
        answers: String,
        #[arg(long)]
        heldout: bool,
        #[arg(long)]
        out: Option<String>,
    },
    /// Read your claude.ai chats: check the export, list the chats, mark which are yours, and read them.
    Claudeai {
        #[command(subcommand)]
        command: ClaudeaiCommand,
    },
    /// List the Claude Code project folders and which are left out.
    Folders {
        member_dir: PathBuf,
        #[arg(long)]
        projects: Option<PathBuf>,
    },
    /// Choose where to keep an assistant and save it.
    Save {
        #[command(subcommand)]
        command: SaveCommand,
    },
    /// Open an assistant you saved on GitHub, on this computer.
    #[command(override_usage = "voice open [REPO] [SLUG]\n       voice open --update <SLUG>")]
    Open {
        /// Take the newest saved version of this assistant.
        #[arg(long, conflicts_with = "slug")]
        update: bool,
        /// The GitHub repository: <owner>/<repo>, or the assistant's folder name with --update.
        repo: Option<String>,
        /// The assistant's folder name.
        #[arg(requires = "repo")]
        slug: Option<String>,
    },
    /// Read a member's configuration.
    Member {
        #[command(subcommand)]
        command: MemberCommand,
    },
    /// List the agents Voice can build with.
    Agents,
    /// Check your own Claude Code.
    Claude {
        #[command(subcommand)]
        command: ClaudeCommand,
    },
    /// Interview yourself: twenty questions for a thin history, or a few on thin kinds.
    Interview {
        #[command(subcommand)]
        command: InterviewCommand,
    },
    /// Show a waiting change or answer it from this computer.
    Growth {
        #[command(subcommand)]
        command: growth::GrowthCommand,
    },
    /// The background services Voice runs on this computer, for other apps to list
    #[command(args_conflicts_with_subcommands = true)]
    Services {
        #[arg(long)]
        json: bool,
        #[command(subcommand)]
        command: Option<services::ServicesCommand>,
    },
    /// Start or stop Voice in the background
    Service {
        #[command(subcommand)]
        command: services::ServiceCommand,
    },
    /// Draft a change from your answers, then approve or reject it.
    Refresh {
        #[command(subcommand)]
        command: RefreshCommand,
    },
    /// Keep an answer you gave your assistant, so it learns from it.
    Keep {
        member_dir: PathBuf,
        /// Your answer: a JSON file in your assistant's private folder.
        #[arg(long)]
        signal: String,
    },
    /// Show how many tests your answers have made.
    Cases { member_dir: PathBuf },
    /// Build your assistant from your history: sort your decisions, learn how you decide, and test it on questions it hasn't seen.
    Build {
        member_dir: PathBuf,
        /// Your merged history: a file in your assistant's private folder.
        #[arg(long, default_value = "decisions.jsonl")]
        corpus: String,
        /// The model to build with. Default: the one your assistant's provider uses.
        #[arg(long)]
        model: Option<String>,
        /// The daily limit, in US dollars as Claude Code estimates them; 0 for no limit (default: the limit set for this assistant, else $50). Anthropic Console sign-in only.
        #[arg(long)]
        daily_cap_usd: Option<f64>,
        /// The most one call may spend, in US dollars as Claude Code estimates them; 0 for no limit (default: the limit set for this assistant, else $5). Under a Claude subscription, 0 means $5.
        #[arg(long)]
        call_cap_usd: Option<f64>,
    },
    /// Show how well your assistant knows you, from its last build.
    Report { member_dir: PathBuf },
    /// Show or change what this assistant has permission to read
    Grants {
        #[command(subcommand)]
        command: GrantsCommand,
    },
    /// Choose or read the calendar you exported
    Calendar {
        #[command(subcommand)]
        command: calendar::CalendarCommand,
    },
    /// Read this assistant's log of permissions and source reads
    Audit {
        #[command(subcommand)]
        command: AuditCommand,
    },
    /// Use a model server on your own machines for this assistant
    SelfHosted {
        #[command(subcommand)]
        command: SelfHostedCommand,
    },
    /// Show or choose which AI this assistant uses
    Provider {
        #[command(subcommand)]
        command: provider::ProviderCommand,
    },
    /// Show or choose answers in other apps' panels; answering and missed turns are shown only in the app
    OtherPanels {
        #[command(subcommand)]
        command: other_panels::OtherPanelsCommand,
    },
    /// Show or set how much building this assistant may use.
    Limit {
        #[command(subcommand)]
        command: LimitCommand,
    },
    /// Show what building this assistant has spent today.
    Spend {
        member_dir: PathBuf,
        /// The daily limit, in US dollars as Claude Code estimates them; 0 for no limit (default: the limit set for this assistant, else $50). Anthropic Console sign-in only.
        #[arg(long)]
        daily_cap_usd: Option<f64>,
    },
    /// Read for the Voice app, inside its sandbox (not for use in a terminal)
    #[command(hide = true)]
    Reader { step: ReaderStep },
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum ReaderStep {
    #[value(name = "claude-code-folders")]
    ClaudeCodeFolders,
    #[value(name = "read-claude-code")]
    ReadClaudeCode,
    #[value(name = "claudeai-export-status")]
    ClaudeaiExportStatus,
    #[value(name = "list-claudeai-chats")]
    ListClaudeaiChats,
    #[value(name = "read-claudeai")]
    ReadClaudeai,
    #[value(name = "skills")]
    Skills,
    #[value(name = "read-calendar")]
    ReadCalendar,
}
impl From<ReaderStep> for voice_api::reader::Step {
    fn from(step: ReaderStep) -> Self {
        match step {
            ReaderStep::ClaudeCodeFolders => Self::ClaudeCodeFolders,
            ReaderStep::ReadClaudeCode => Self::ReadClaudeCode,
            ReaderStep::ClaudeaiExportStatus => Self::ClaudeaiExportStatus,
            ReaderStep::ListClaudeaiChats => Self::ListClaudeaiChats,
            ReaderStep::ReadClaudeai => Self::ReadClaudeai,
            ReaderStep::Skills => Self::Skills,
            ReaderStep::ReadCalendar => Self::ReadCalendar,
        }
    }
}

#[derive(Subcommand)]
enum GrantsCommand {
    /// Show what this assistant has permission to read
    Show { member_dir: PathBuf },
    /// Give this assistant permission to read a source
    Give {
        member_dir: PathBuf,
        capability: String,
        #[arg(long, default_value_t = 0)]
        past_days: u16,
        #[arg(long, default_value_t = 14)]
        next_days: u16,
    },
    /// Take back permission to read a source
    Revoke {
        member_dir: PathBuf,
        capability: String,
    },
}
#[derive(Subcommand)]
enum AuditCommand {
    /// Show the latest permissions and reads for this assistant
    Show {
        member_dir: PathBuf,
        #[arg(long, default_value_t = 50)]
        last: usize,
    },
}
fn grants(command: GrantsCommand) -> Result<()> {
    use voice_agent::{
        grants::{self, Capability, Window},
        text,
    };
    let member_dir = match &command {
        GrantsCommand::Show { member_dir }
        | GrantsCommand::Give { member_dir, .. }
        | GrantsCommand::Revoke { member_dir, .. } => member_dir,
    };
    let (member, home) = member_and_home(member_dir)?;
    let capability = |id: &str| {
        Capability::from_id(id).ok_or_else(|| Error::Invalid(text::unknown_capability(id)))
    };
    let lock = || {
        voice_ingest::private::lock_existing_state(&home, &member.slug).map_err(|error| match error
        {
            Error::Io { ref source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
                Error::Invalid(text::NO_STATE_FOR_GRANTS.into())
            }
            error => error,
        })
    };
    match command {
        GrantsCommand::Show { .. } => {
            let grants = grants::load(&home, &member.slug)?;
            for capability in Capability::ALL {
                println!(
                    "{}",
                    text::grant_shown(
                        capability,
                        grants.iter().find(|g| g.capability == capability)
                    )
                );
            }
        }
        GrantsCommand::Give {
            capability: id,
            past_days,
            next_days,
            ..
        } => {
            let capability = capability(&id)?;
            let window = Window::new(past_days, next_days)?;
            let _lock = lock()?;
            let grant = grants::give(
                &home,
                &member.slug,
                capability,
                window,
                std::time::SystemTime::now(),
            )?;
            println!("{}", text::grant_given(&member.name, &grant));
        }
        GrantsCommand::Revoke { capability: id, .. } => {
            let capability = capability(&id)?;
            let _lock = lock()?;
            let changed = grants::revoke(
                &home,
                &member.slug,
                capability,
                std::time::SystemTime::now(),
            )?;
            println!("{}", text::grant_revoked(&member.name, capability, changed));
        }
    }
    Ok(())
}
fn audit(command: AuditCommand) -> Result<()> {
    use voice_agent::{grants, text};
    let AuditCommand::Show { member_dir, last } = command;
    let (member, home) = member_and_home(&member_dir)?;
    let audit = grants::audit(&home, &member.slug, last)?;
    for entry in &audit.entries {
        println!("{}", text::audit_entry(entry));
    }
    if audit.unreadable > 0 {
        println!("{}", text::audit_unreadable(audit.unreadable));
    }
    if audit.older {
        println!("{}", text::AUDIT_OLDER);
    }
    if audit.entries.is_empty() && audit.unreadable == 0 && !audit.older {
        println!("{}", text::audit_empty(&member.name));
    }
    Ok(())
}

#[derive(Subcommand)]
enum SelfHostedCommand {
    /// Show the model server set up for this assistant
    Show { member_dir: PathBuf },
    /// Use a model server on this computer or your own network
    Set {
        member_dir: PathBuf,
        #[arg(long)]
        url: String,
        #[arg(long)]
        model: String,
        /// Allow a computer on your own network, not only this one
        #[arg(long)]
        network: bool,
    },
    /// Stop using a model server
    Off { member_dir: PathBuf },
}

fn self_hosted(command: SelfHostedCommand) -> Result<()> {
    use voice_agent::text;
    let member_dir = match &command {
        SelfHostedCommand::Show { member_dir }
        | SelfHostedCommand::Set { member_dir, .. }
        | SelfHostedCommand::Off { member_dir } => member_dir,
    };
    let (member, home) = member_and_home(member_dir)?;
    let lock = || {
        voice_ingest::private::lock_existing_state(&home, &member.slug).map_err(|error| match error
        {
            Error::Io { ref source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
                Error::Invalid(text::NO_STATE_FOR_SERVER.into())
            }
            error => error,
        })
    };
    match command {
        SelfHostedCommand::Show { .. } => match Server::load(&home, &member.slug)? {
            Some(server) => println!("{}", text::server(&server)),
            None => println!("{}", text::NO_SERVER),
        },
        SelfHostedCommand::Set {
            url,
            model,
            network,
            ..
        } => {
            let provider = SelfHosted::new(Server::new(&url, &model, network)?);
            provider.check()?;
            let _lock = lock()?;
            provider.server().save(&home, &member.slug)?;
            println!("{}", text::server(provider.server()));
        }
        SelfHostedCommand::Off { .. } => {
            let _lock = lock()?;
            Server::remove(&home, &member.slug)?;
            println!("{}", text::NO_SERVER);
        }
    }
    Ok(())
}

#[derive(Subcommand)]
enum LimitCommand {
    /// Show the daily limit saved for this assistant.
    Show { member_dir: PathBuf },
    /// Set the daily limit and the most one step may use; 0 for no limit in either field.
    Set {
        member_dir: PathBuf,
        /// The daily limit in US dollars; 0 for no limit. Anthropic Console sign-in only.
        #[arg(long)]
        daily_usd: f64,
        /// The most one step may use in US dollars; 0 for no limit.
        #[arg(long)]
        step_usd: f64,
    },
}

#[derive(Subcommand)]
enum RefreshCommand {
    /// Draft a change to how your assistant decides, from the answers you've given it.
    Propose {
        member_dir: PathBuf,
        /// The model to draft with. Default: the one your assistant's provider uses.
        #[arg(long)]
        model: Option<String>,
        /// The daily limit, in US dollars as Claude Code estimates them; 0 for no limit (default: the limit set for this assistant, else $50). Anthropic Console sign-in only.
        #[arg(long)]
        daily_cap_usd: Option<f64>,
        /// The most one call may spend, in US dollars as Claude Code estimates them; 0 for no limit (default: the limit set for this assistant, else $5). Under a Claude subscription, 0 means $5.
        #[arg(long)]
        call_cap_usd: Option<f64>,
    },
    /// Re-measure your assistant blind on the answers kept since the last kept change, and draft a change to its Calibration section only.
    Backtest {
        member_dir: PathBuf,
        /// The model to backtest with. Default: the one your assistant's provider uses.
        #[arg(long)]
        model: Option<String>,
        /// The daily limit, in US dollars as Claude Code estimates them; 0 for no limit (default: the limit set for this assistant, else $50). Anthropic Console sign-in only.
        #[arg(long)]
        daily_cap_usd: Option<f64>,
        /// The most one call may spend, in US dollars as Claude Code estimates them; 0 for no limit (default: the limit set for this assistant, else $5). Under a Claude subscription, 0 means $5.
        #[arg(long)]
        call_cap_usd: Option<f64>,
    },
    /// Test an approved change on all your answers, then keep it or undo it.
    Apply {
        member_dir: PathBuf,
        /// The change's id, as `refresh show` prints it.
        #[arg(value_name = "CHANGE")]
        proposal: String,
        /// The model to test with. Default: the one your assistant's provider uses.
        #[arg(long)]
        model: Option<String>,
        /// The daily limit, in US dollars as Claude Code estimates them; 0 for no limit (default: the limit set for this assistant, else $50). Anthropic Console sign-in only.
        #[arg(long)]
        daily_cap_usd: Option<f64>,
        /// The most one call may spend, in US dollars as Claude Code estimates them; 0 for no limit (default: the limit set for this assistant, else $5). Under a Claude subscription, 0 means $5.
        #[arg(long)]
        call_cap_usd: Option<f64>,
    },
    /// Show the change waiting for your answer.
    Show {
        member_dir: PathBuf,
        /// The change's id, as `refresh show` prints it.
        #[arg(value_name = "CHANGE")]
        proposal: Option<String>,
    },
    /// Approve a change to be tested before your assistant learns it.
    Approve {
        member_dir: PathBuf,
        /// The change's id, as `refresh show` prints it.
        #[arg(value_name = "CHANGE")]
        proposal: String,
        /// Your words to keep with your answer: a JSON file in your assistant's private folder, NAME or FOLDER/NAME, holding {"note": "..."}
        #[arg(long, value_name = "FILE")]
        note: Option<String>,
    },
    /// Reject a change and keep your answers for the next refresh.
    Reject {
        member_dir: PathBuf,
        /// The change's id, as `refresh show` prints it.
        #[arg(value_name = "CHANGE")]
        proposal: String,
        /// Your words to keep with your answer: a JSON file in your assistant's private folder, NAME or FOLDER/NAME, holding {"note": "..."}
        #[arg(long, value_name = "FILE")]
        note: Option<String>,
    },
}

#[derive(Subcommand)]
enum InterviewCommand {
    /// Draft twenty questions for a thin history, or a few on each thin kind of decision.
    Draft {
        member_dir: PathBuf,
        #[arg(long, default_value = "decisions.jsonl")]
        corpus: String,
        /// Labels from an earlier build, to find the kinds of decision your history holds least of.
        #[arg(long)]
        labels: Option<String>,
        /// Draft a practice round on this kind of decision only; repeat for up to 5 kinds. Keep each answer with voice keep.
        #[arg(long, value_name = "KIND")]
        kind: Vec<String>,
        /// With --kind: how many questions on each kind, 1 to 4.
        #[arg(long, value_name = "N", default_value_t = 4, requires = "kind", value_parser = clap::value_parser!(u8).range(1..=4))]
        per_kind: u8,
        /// The model to draft with. Default: the one your assistant's provider uses.
        #[arg(long)]
        model: Option<String>,
        /// The daily limit, in US dollars as Claude Code estimates them; 0 for no limit (default: the limit set for this assistant, else $50). Anthropic Console sign-in only.
        #[arg(long)]
        daily_cap_usd: Option<f64>,
        /// The most one call may spend, in US dollars as Claude Code estimates them; 0 for no limit (default: the limit set for this assistant, else $5). Under a Claude subscription, 0 means $5.
        #[arg(long)]
        call_cap_usd: Option<f64>,
        /// Draft new questions in place of the ones waiting for your answers.
        #[arg(long)]
        replace: bool,
    },
    /// Keep your answers to the interview as training for your assistant.
    Answer {
        member_dir: PathBuf,
        #[arg(long, default_value = "decisions.jsonl")]
        corpus: String,
        /// Your answers: a file in your assistant's private folder.
        #[arg(long)]
        answers: String,
        /// The questions you answered: a file in your assistant's private folder.
        #[arg(long)]
        questions: Option<String>,
        /// Keep these answers in place of the ones kept before.
        #[arg(long)]
        replace: bool,
    },
}

#[derive(Subcommand)]
enum ConsentCommand {
    /// Show what you agree to before Voice reads your history
    Show,
    /// Agree, for one assistant
    Agree { member_dir: PathBuf },
}

#[derive(Subcommand)]
enum ClaudeCommand {
    /// Check that Claude Code is installed and signed in.
    Check,
    /// Sign in with an Anthropic Console account (on a Mac, paste its API key).
    SignIn {
        #[cfg(feature = "claude-subscription")]
        #[arg(
            long,
            help = "Sign in with a Claude subscription (testers' builds only)."
        )]
        subscription: bool,
    },
    /// Sign out of Claude Code in Voice.
    SignOut,
}

#[derive(Subcommand)]
enum ClaudeaiCommand {
    /// Check the export has what Voice reads (shows field names only, never your words).
    Inspect {
        #[arg(long)]
        export: PathBuf,
    },
    /// List your claude.ai chats in a review file, so you can mark which are yours.
    Titles {
        member_dir: PathBuf,
        #[arg(long)]
        export: PathBuf,
        #[arg(long, default_value = "claudeai-review.tsv")]
        review: String,
        #[arg(long)]
        project_field: Option<String>,
        #[arg(long)]
        dry_run: bool,
    },
    /// Mark chats in the review file as yours (y) or not (n).
    Mark {
        member_dir: PathBuf,
        #[arg(long = "as", value_parser = ["y", "n"])]
        mark: String,
        #[arg(long, default_value = "claudeai-review.tsv")]
        review: String,
        #[arg(long = "uuid", action = clap::ArgAction::Append)]
        uuids: Vec<String>,
        #[arg(long)]
        project: Option<String>,
        #[arg(long, allow_hyphen_values = true)]
        title: Option<String>,
        #[arg(long)]
        before: Option<String>,
        #[arg(long)]
        after: Option<String>,
        #[arg(long)]
        unmarked: bool,
        #[arg(long)]
        all: bool,
    },
    /// Read the chats you marked as yours into your assistant's private folder.
    Mine {
        member_dir: PathBuf,
        #[arg(long)]
        export: PathBuf,
        #[arg(long, default_value = "claudeai-review.tsv")]
        review: String,
        #[arg(long, default_value = "decisions-claudeai.jsonl")]
        out: String,
        #[arg(long, conflicts_with = "cutoff", allow_hyphen_values = true)]
        holdout: Option<String>,
        #[arg(long)]
        cutoff: Option<String>,
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum MemberCommand {
    /// Show the member configuration, including private overrides.
    Show { path: PathBuf },
}

#[derive(Subcommand)]
enum SaveCommand {
    /// Show where your assistant can be kept.
    #[command(verbatim_doc_comment)]
    Options { path: PathBuf },
    /// Sign in to GitHub, so your assistant can be saved there.
    #[command(verbatim_doc_comment)]
    SignIn,
    /// Sign out of GitHub on this computer.
    #[command(verbatim_doc_comment)]
    SignOut,
    /// Choose where your assistant is kept.
    #[command(verbatim_doc_comment)]
    Choose {
        path: PathBuf,
        #[command(subcommand)]
        choice: SaveChoice,
    },
    /// Save your assistant where you chose.
    #[command(verbatim_doc_comment)]
    Push { path: PathBuf },
}

#[derive(Subcommand)]
enum SaveChoice {
    /// Keep it on this computer only.
    #[command(verbatim_doc_comment)]
    Local,
    /// Save it in a GitHub repo your AI setup already uses.
    #[command(verbatim_doc_comment)]
    Here { folder: PathBuf },
    /// Save it to a new private GitHub repo with this name.
    #[command(verbatim_doc_comment)]
    Github { name: String },
}

fn home() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| Error::Io {
            path: "~".into(),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "HOME"),
        })
}
fn expand_home(path: PathBuf, home: &std::path::Path) -> PathBuf {
    if path.as_os_str().as_encoded_bytes().starts_with(b"~/") {
        home.join(path.strip_prefix("~").expect("leading ~/"))
    } else {
        path
    }
}
fn projects_path(projects: Option<PathBuf>, home: &std::path::Path) -> Result<PathBuf> {
    let path = expand_home(
        projects.unwrap_or_else(|| home.join(".claude/projects")),
        home,
    );
    if !path.exists() {
        return Err(Error::Invalid(format!(
            "{} doesn't exist: there is no Claude Code history there",
            path.display()
        )));
    }
    Ok(path)
}
fn split_choice(
    holdout: Option<String>,
    cutoff: Option<String>,
) -> Result<voice_ingest::mine::Split> {
    use voice_ingest::mine;
    let split = match cutoff {
        Some(cutoff) => mine::Split::Cutoff(cutoff),
        None => {
            let holdout = match holdout {
                Some(value) => value.parse::<f64>().ok(),
                None => Some(mine::DEFAULT_HOLDOUT),
            };
            let holdout = holdout
                .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
                .ok_or_else(|| Error::Invalid("--holdout must be a number from 0 to 1".into()))?;
            mine::Split::Holdout(holdout)
        }
    };
    Ok(split)
}
fn checked_member(
    member_dir: &std::path::Path,
    home: &std::path::Path,
) -> Result<voice_core::member::Member> {
    let member = read_member(&member_dir.join("member.json"))?;
    voice_core::member::private_state_dir(&member, home).ok_or_else(|| {
        Error::Invalid(format!(
            "Voice keeps your history only in ~/.claude/state/<slug>. This assistant's member.json says {}: change it to ~/.claude/state/<slug> and try again",
            member.state_dir
        ))
    })?;
    Ok(member)
}
/// Stops a history command for a member with a compartment map: it can't keep the map's fences yet.
fn refuse_compartment_map(
    member: &voice_core::member::Member,
    member_dir: &std::path::Path,
    command: &str,
) -> Result<()> {
    if member.extra.contains_key("compartments") {
        return Err(Error::Invalid(format!(
            "{name} keeps history by compartment, and voice {command} can't do that yet, so it stopped before \
             reading your history. From your copy of Voice, run python3 scripts/crew_decisions.py --member {path} \
             {command} instead; add --help to see its options. After you add a fenced folder, run that script's merge again before voice build, because history merged earlier still holds records from that folder.",
            name = member.name,
            path = member_dir.join("member.json").display(),
        )));
    }
    Ok(())
}
fn nothing_yet(slug: &str) -> Error {
    Error::Invalid(format!(
        "~/.claude/state/{slug} isn't there yet, so there's nothing to read. Start with voice mine, voice claudeai titles or voice interview draft."
    ))
}
fn no_review() -> Error {
    Error::Invalid("there's no review file yet: run voice claudeai titles first".into())
}
fn history_lock_new(home: &Path, slug: &str) -> Result<StateLock> {
    voice_ingest::private::lock_state(home, slug)
}
fn history_lock_existing(
    home: &Path,
    slug: &str,
    missing: impl FnOnce() -> Error,
) -> Result<StateLock> {
    use voice_ingest::private::lock_existing_state;
    lock_existing_state(home, slug).map_err(|error| match error {
        Error::Io { ref source, .. } if source.kind() == std::io::ErrorKind::NotFound => missing(),
        error => error,
    })
}
fn mine(
    member_dir: PathBuf,
    projects: Option<PathBuf>,
    out: String,
    holdout: Option<String>,
    cutoff: Option<String>,
    dry_run: bool,
) -> Result<()> {
    use voice_ingest::{filters::Filters, mine, private::write_private};
    voice_ingest::private::validate_name(&out)?;
    let split = split_choice(holdout, cutoff)?;
    let home = home()?;
    let member = checked_member(&member_dir, &home)?;
    refuse_compartment_map(&member, &member_dir, "mine")?;
    let projects = projects_path(projects, &home)?;
    let filters = Filters::compile(&member.filters)?;
    let _lock = if dry_run {
        None
    } else {
        Some(history_lock_new(&home, &member.slug)?)
    };
    let mined = mine::mine(&member, &filters, &projects, &home, &split)?;
    if dry_run {
        println!("{}dry run: nothing written", mine::summary(&mined));
    } else {
        write_private(
            &home,
            &member.slug,
            &out,
            mine::to_jsonl(&mined.records).as_bytes(),
        )?;
        println!(
            "{}saved to ~/.claude/state/{}/{out}",
            mine::summary(&mined),
            member.slug
        );
    }
    Ok(())
}
fn claudeai_inspect(export: PathBuf) -> Result<()> {
    use voice_ingest::claudeai;
    let home = home()?;
    let export = claudeai::read_export(&expand_home(export, &home), &DenyList::new(&home, &[])?)?;
    let inspection = claudeai::inspect(&export)?;
    print!("{}", inspection.text);
    if !inspection.missing.is_empty() {
        return Err(Error::Invalid(format!(
            "the export is missing fields Voice reads: {}",
            inspection.missing.join(", ")
        )));
    }
    println!("ok: every field the adapter reads is present");
    Ok(())
}
fn existing_review(
    home: &std::path::Path,
    slug: &str,
    review: &str,
) -> Result<Vec<voice_ingest::claudeai::ReviewRow>> {
    use voice_ingest::{claudeai::read_review, private::read_private};
    let bytes = read_private(home, slug, review).map_err(|error| match error {
        Error::Invalid(message) if message.ends_with("doesn't exist") => no_review(),
        other => other,
    })?;
    read_review(review, &bytes)
}
fn claudeai_titles(
    member_dir: PathBuf,
    export: PathBuf,
    review: String,
    project_field: Option<String>,
    dry_run: bool,
) -> Result<()> {
    use voice_ingest::{
        claudeai::{self, review_text},
        filters::Filters,
        private::{validate_review_name, write_private},
    };
    validate_review_name(&review)?;
    let home = home()?;
    let member = checked_member(&member_dir, &home)?;
    let filters = Filters::compile(&member.filters)?;
    let export = claudeai::read_export(
        &expand_home(export, &home),
        &DenyList::for_member(&member, &home)?,
    )?;
    let _lock = if dry_run {
        None
    } else {
        Some(history_lock_new(&home, &member.slug)?)
    };
    let existing = match existing_review(&home, &member.slug, &review) {
        Ok(rows) => rows,
        Err(Error::Invalid(message)) if message.starts_with("there's no review file yet") => {
            vec![]
        }
        Err(other) => return Err(other),
    };
    let titles = claudeai::titles(&filters, &export, &existing, project_field.as_deref())?;
    if !dry_run {
        write_private(
            &home,
            &member.slug,
            &review,
            review_text(&titles.rows).as_bytes(),
        )?;
    }
    print!(
        "{}",
        claudeai::titles_summary(
            &titles,
            &format!("~/.claude/state/{}/{review}", member.slug)
        )
    );
    if dry_run {
        println!("dry run: nothing written");
    }
    Ok(())
}
struct MarkArgs {
    mark: String,
    review: String,
    uuids: Vec<String>,
    project: Option<String>,
    title: Option<String>,
    before: Option<String>,
    after: Option<String>,
    unmarked: bool,
    all: bool,
}
fn claudeai_mark(member_dir: PathBuf, args: MarkArgs) -> Result<()> {
    use voice_ingest::{
        claudeai::{self, Selector, review_text},
        private::{validate_review_name, write_private},
    };
    validate_review_name(&args.review)?;
    let given = |value: Option<String>| value.filter(|v| !v.is_empty());
    let title = given(args.title);
    let mut selector = Selector {
        uuids: args.uuids,
        project: given(args.project),
        title: None,
        before: given(args.before),
        after: given(args.after),
        unmarked: args.unmarked,
        all: args.all,
    };
    if !selector.is_given() && title.is_none() {
        return Err(Error::Invalid(
            "mark needs a selector: --uuid, --project, --title, --before, --after, --unmarked or --all".into(),
        ));
    }
    selector.title = title
        .map(|pattern| claudeai::title_pattern(&pattern))
        .transpose()?;
    let home = home()?;
    let member = checked_member(&member_dir, &home)?;
    let _lock = history_lock_existing(&home, &member.slug, no_review)?;
    let mut rows = existing_review(&home, &member.slug, &args.review)?;
    let changed = claudeai::mark(&mut rows, &selector, &args.mark);
    write_private(
        &home,
        &member.slug,
        &args.review,
        review_text(&rows).as_bytes(),
    )?;
    println!("marked {changed} conversations {}", args.mark);
    Ok(())
}
fn claudeai_mine(
    member_dir: PathBuf,
    export: PathBuf,
    review: String,
    out: String,
    holdout: Option<String>,
    cutoff: Option<String>,
    dry_run: bool,
) -> Result<()> {
    use voice_ingest::{
        claudeai,
        filters::Filters,
        mine::to_jsonl,
        private::{validate_name, validate_review_name, write_private},
    };
    validate_review_name(&review)?;
    validate_name(&out)?;
    let split = split_choice(holdout, cutoff)?;
    let home = home()?;
    let member = checked_member(&member_dir, &home)?;
    let _lock = if dry_run {
        None
    } else {
        Some(history_lock_existing(&home, &member.slug, no_review)?)
    };
    let filters = Filters::compile(&member.filters)?;
    let export = claudeai::read_export(
        &expand_home(export, &home),
        &DenyList::for_member(&member, &home)?,
    )?;
    let rows = existing_review(&home, &member.slug, &review)?;
    let mined = claudeai::mine(&filters, &export, &rows, &split)?;
    if !dry_run {
        write_private(
            &home,
            &member.slug,
            &out,
            to_jsonl(&mined.records).as_bytes(),
        )?;
    }
    print!("{}", claudeai::mine_summary(&mined));
    if dry_run {
        println!("dry run: nothing written");
    } else {
        println!("saved to ~/.claude/state/{}/{out}", member.slug);
    }
    Ok(())
}
fn merge(
    member_dir: PathBuf,
    mut inputs: Vec<(String, voice_ingest::corpus::Mode)>,
    out: String,
    holdout: Option<String>,
    cutoff: Option<String>,
    dry_run: bool,
) -> Result<()> {
    use voice_ingest::{
        corpus::{self, Input, Mode},
        filters::Filters,
        mine::to_jsonl,
        private::{list_private, read_private, validate_name, write_private},
    };
    validate_name(&out)?;
    for (name, _) in &inputs {
        validate_name(name)?;
    }
    let split = split_choice(holdout, cutoff)?;
    let home = home()?;
    let member = checked_member(&member_dir, &home)?;
    refuse_compartment_map(&member, &member_dir, "merge")?;
    let _lock = if dry_run {
        None
    } else {
        Some(history_lock_existing(&home, &member.slug, || {
            nothing_yet(&member.slug)
        })?)
    };
    let filters = Filters::compile(&member.filters)?;
    if inputs.is_empty() {
        let names = list_private(&home, &member.slug)?;
        inputs = corpus::discover(&names, &out);
        if inputs.is_empty() {
            return Err(Error::Invalid(format!(
                "nothing to merge yet: ~/.claude/state/{} has no decisions-*.jsonl",
                member.slug
            )));
        }
    }
    if inputs.iter().any(|(name, _)| name == &out) {
        return Err(Error::Invalid(
            "the output can't also be one of the inputs".into(),
        ));
    }
    let bytes = inputs
        .iter()
        .map(|(name, _)| read_private(&home, &member.slug, name))
        .collect::<Result<Vec<_>>>()?;
    let borrowed: Vec<_> = inputs
        .iter()
        .zip(&bytes)
        .map(|((name, mode), bytes)| Input {
            name,
            mode: *mode,
            bytes,
        })
        .collect();
    let merged = corpus::merge(&filters, &borrowed, &split)?;
    if !dry_run {
        write_private(
            &home,
            &member.slug,
            &out,
            to_jsonl(&merged.records).as_bytes(),
        )?;
    }
    let names: Vec<_> = inputs
        .iter()
        .map(|(name, mode)| match mode {
            Mode::History => name.clone(),
            Mode::Train => format!("{name} (always training)"),
            Mode::Round => format!("{name} (keeps its split)"),
        })
        .collect();
    println!("merging: {}", names.join(", "));
    print!("{}", corpus::merge_summary(&merged));
    if dry_run {
        println!("dry run: nothing written");
    } else {
        println!("saved to ~/.claude/state/{}/{out}", member.slug);
    }
    Ok(())
}
fn split_corpus(
    member_dir: PathBuf,
    corpus: String,
    questions: String,
    answers: String,
    dry_run: bool,
) -> Result<()> {
    use voice_ingest::{
        corpus as corpus_ops,
        mine::to_jsonl,
        private::{read_private, validate_name, write_private},
    };
    for name in [&corpus, &questions, &answers] {
        validate_name(name)?;
    }
    if corpus == questions || corpus == answers || questions == answers {
        return Err(Error::Invalid(
            "--corpus, --questions and --answers must be three different files".into(),
        ));
    }
    let home = home()?;
    let member = checked_member(&member_dir, &home)?;
    refuse_compartment_map(&member, &member_dir, "split")?;
    let _lock = if dry_run {
        None
    } else {
        Some(history_lock_existing(&home, &member.slug, || {
            nothing_yet(&member.slug)
        })?)
    };
    let held = corpus_ops::split(
        &member,
        &corpus,
        &read_private(&home, &member.slug, &corpus)?,
    )?;
    if !dry_run {
        write_private(
            &home,
            &member.slug,
            &questions,
            to_jsonl(&held.questions).as_bytes(),
        )?;
        write_private(
            &home,
            &member.slug,
            &answers,
            to_jsonl(&held.answers).as_bytes(),
        )?;
    }
    print!("{}", corpus_ops::split_summary(&held));
    if dry_run {
        println!("dry run: nothing written");
    } else {
        println!(
            "saved to ~/.claude/state/{}/{questions} and {answers}",
            member.slug
        );
    }
    Ok(())
}
/// A member whose state folder is the private one, with the home it lives under.
fn member_and_home(member_dir: &std::path::Path) -> Result<(voice_core::member::Member, PathBuf)> {
    let home = home()?;
    let member = checked_member(member_dir, &home)?;
    Ok((member, home))
}
/// A corpus file, `NAME` or `FOLDER/NAME` inside the state folder.
fn corpus_at(home: &std::path::Path, slug: &str, argument: &str) -> Result<Records> {
    use voice_ingest::{corpus::read_records, private};
    let (folder, name) = private::place(argument)?;
    private::validate_name(name)?;
    read_records(
        argument,
        &private::read_private_at(home, slug, folder, name)?,
    )
}
/// A JSON file, `NAME` or `FOLDER/NAME` inside the state folder.
fn json_at(home: &std::path::Path, slug: &str, argument: &str) -> Result<Vec<u8>> {
    use voice_ingest::private;
    let (folder, name) = private::place(argument)?;
    private::validate_json_name(name)?;
    private::read_private_at(home, slug, folder, name)
}
fn chunk(member_dir: PathBuf, corpus: String, out_dir: String, size: u64) -> Result<()> {
    use voice_ingest::private::{
        private_folder, remove_private_files_matching_at, write_private_at,
    };
    let (member, home) = member_and_home(&member_dir)?;
    refuse_compartment_map(&member, &member_dir, "chunk")?;
    let _lock = history_lock_existing(&home, &member.slug, || nothing_yet(&member.slug))?;
    let records = corpus_at(&home, &member.slug, &corpus)?;
    let size = usize::try_from(size).map_err(|_| Error::Invalid("--size is too large".into()))?;
    let chunks = voice_steps::chunk::chunk(&corpus, &records, size)?;
    private_folder(&home, &member.slug, &out_dir)?;
    remove_private_files_matching_at(
        &home,
        &member.slug,
        &out_dir,
        voice_steps::chunk::is_chunk_file,
    )?;
    for (name, text) in chunks.files() {
        write_private_at(&home, &member.slug, Some(&out_dir), &name, text.as_bytes())?;
    }
    print!("{}", chunks.summary());
    println!("saved to ~/.claude/state/{}/{out_dir}/", member.slug);
    Ok(())
}
fn check_labels(
    member_dir: PathBuf,
    chunk: String,
    labels: String,
    mode: String,
) -> Result<std::process::ExitCode> {
    use voice_steps::{book::book, input::read_object, labels as steps};
    let (member, home) = member_and_home(&member_dir)?;
    let book = book(&member)?;
    let records = corpus_at(&home, &member.slug, &chunk)?;
    let given = read_object(&labels, &json_at(&home, &member.slug, &labels)?)?;
    let mode = if mode == "train" {
        steps::Mode::Train
    } else {
        steps::Mode::Heldout
    };
    let problems = steps::label_problems(&book, &chunk, &records, &given, mode)?;
    print!("{}", steps::render_problems(&problems));
    Ok(if problems.is_empty() {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    })
}
fn tally(member_dir: PathBuf, corpus: String, labels: String, json: bool) -> Result<()> {
    use voice_steps::{input::read_objects, labels as steps};
    let (member, home) = member_and_home(&member_dir)?;
    refuse_compartment_map(&member, &member_dir, "tally")?;
    let records = corpus_at(&home, &member.slug, &corpus)?;
    let given = read_objects(&labels, &json_at(&home, &member.slug, &labels)?)?;
    let rows = steps::tally(&corpus, &records, &labels, &given)?;
    print!(
        "{}",
        if json {
            steps::tally_json(&rows)
        } else {
            steps::tally_markdown(&rows)
        }
    );
    Ok(())
}
fn distil_in(member_dir: PathBuf, corpus: String, labels: String, out_dir: String) -> Result<()> {
    use voice_ingest::{
        mine::to_jsonl,
        private::{private_folder, write_private_at},
    };
    use voice_steps::{book::book, distil, input::read_objects};
    let (member, home) = member_and_home(&member_dir)?;
    refuse_compartment_map(&member, &member_dir, "distil-in")?;
    let _lock = history_lock_existing(&home, &member.slug, || nothing_yet(&member.slug))?;
    let book = book(&member)?;
    let records = corpus_at(&home, &member.slug, &corpus)?;
    let given = read_objects(&labels, &json_at(&home, &member.slug, &labels)?)?;
    let groups = distil::distil_in(&book, &corpus, &records, &labels, &given)?;
    private_folder(&home, &member.slug, &out_dir)?;
    for group in &groups {
        write_private_at(
            &home,
            &member.slug,
            Some(&out_dir),
            &format!("{}.jsonl", group.name),
            to_jsonl(&group.rows).as_bytes(),
        )?;
    }
    print!("{}", distil::summary(&groups));
    println!("saved to ~/.claude/state/{}/{out_dir}/", member.slug);
    Ok(())
}
fn score(
    member_dir: PathBuf,
    answers: String,
    labels: String,
    predictions: String,
    json: bool,
) -> Result<()> {
    use voice_steps::{input::read_objects, score as steps};
    let (member, home) = member_and_home(&member_dir)?;
    let records = corpus_at(&home, &member.slug, &answers)?;
    let given = read_objects(&labels, &json_at(&home, &member.slug, &labels)?)?;
    let guesses = read_objects(&predictions, &json_at(&home, &member.slug, &predictions)?)?;
    let result = steps::score(&member, &answers, &records, &labels, &given, &guesses)?;
    print!(
        "{}",
        if json {
            steps::score_json(&member, &result)?
        } else {
            steps::score_markdown(&member, &result)
        }
    );
    Ok(())
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SimilarInput {
    query: String,
}

fn similar(
    member_dir: PathBuf,
    corpus: String,
    query: Option<String>,
    stdin: bool,
    k: usize,
    json: bool,
) -> Result<()> {
    use voice_steps::similar as steps;
    let query = if stdin {
        let cli = Cli::command();
        let command = cli
            .find_subcommand("similar")
            .expect("similar command")
            .clone()
            .bin_name("voice similar");
        stdin_json::read::<SimilarInput>(&command).query
    } else {
        query.expect("clap requires --query without --stdin")
    };
    let (member, home) = member_and_home(&member_dir)?;
    refuse_compartment_map(&member, &member_dir, "similar")?;
    let records = corpus_at(&home, &member.slug, &corpus)?;
    let hits = steps::similar(&member, &corpus, &records, &query, k)?;
    print!(
        "{}",
        if json {
            steps::similar_json(hits)
        } else {
            steps::similar_text(&member, &hits)
        }
    );
    Ok(())
}
fn shingle(
    member_dir: PathBuf,
    doc: PathBuf,
    corpora: Vec<String>,
    n: u64,
) -> Result<std::process::ExitCode> {
    use voice_steps::shingle;
    let (member, home) = member_and_home(&member_dir)?;
    let doc = expand_home(doc, &home);
    DenyList::for_member(&member, &home)?.check(&doc)?;
    let bytes = std::fs::read(&doc).map_err(|source| Error::Io {
        path: doc.clone(),
        source,
    })?;
    let text = String::from_utf8(bytes)
        .map_err(|_| Error::Invalid(format!("{} is not UTF-8 text", doc.display())))?;
    let read = corpora
        .iter()
        .map(|name| corpus_at(&home, &member.slug, name))
        .collect::<Result<Vec<_>>>()?;
    let pairs: Vec<_> = corpora
        .iter()
        .map(String::as_str)
        .zip(read.iter().map(Vec::as_slice))
        .collect();
    let n = usize::try_from(n).map_err(|_| Error::Invalid("--n is too large".into()))?;
    let hits = shingle::overlaps(&text, &pairs, n)?;
    print!("{}", shingle::render(&hits));
    Ok(if hits.is_empty() {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::FAILURE
    })
}
fn round(
    member_dir: PathBuf,
    name: String,
    questions: String,
    answers: String,
    heldout: bool,
    out: Option<String>,
) -> Result<()> {
    use voice_ingest::{
        filters::Filters,
        mine::to_jsonl,
        private::{validate_name, write_private},
    };
    use voice_steps::{input::read_object, round as steps};
    steps::validate_name(&name)?;
    let out = out.unwrap_or_else(|| steps::default_out(&name));
    validate_name(&out)?;
    let (member, home) = member_and_home(&member_dir)?;
    let _lock = history_lock_existing(&home, &member.slug, || nothing_yet(&member.slug))?;
    let filters = Filters::compile(&member.filters)?;
    let asked = read_object(&questions, &json_at(&home, &member.slug, &questions)?)?;
    let answered = read_object(&answers, &json_at(&home, &member.slug, &answers)?)?;
    let imported = steps::round(&member, &filters, &name, &asked, &answered, heldout)?;
    write_private(
        &home,
        &member.slug,
        &out,
        to_jsonl(&imported.records).as_bytes(),
    )?;
    print!("{}", steps::summary(&imported));
    println!("saved to ~/.claude/state/{}/{out}", member.slug);
    Ok(())
}
fn folders(member_dir: PathBuf, projects: Option<PathBuf>) -> Result<()> {
    use voice_ingest::{filters::Filters, mine};
    let home = home()?;
    let member = read_member(&member_dir.join("member.json"))?;
    refuse_compartment_map(&member, &member_dir, "folders")?;
    let filters = Filters::compile(&member.filters)?;
    let projects = projects_path(projects, &home)?;
    print!(
        "{}",
        mine::render_folders(&mine::folders(
            &filters,
            &projects,
            &home,
            &DenyList::for_member(&member, &home)?
        )?)
    );
    Ok(())
}
fn agents() -> Result<()> {
    for agent in voice_agent::agents::AGENTS {
        println!("{}  {}", agent.id, agent.name);
    }
    Ok(())
}
fn claude_check() -> Result<()> {
    use voice_agent::{claude, text};
    let home = home()?;
    let path = std::env::var_os("PATH");
    let claude = claude::find(path.as_deref(), &home)?;
    let ready = claude.status(&home)?;
    if ready.subscription_refused {
        return Err(Error::Invalid(text::SUBSCRIPTION_REFUSED.into()));
    }
    if !ready.signed_in {
        let mut message = text::signed_out_at(
            &ready.version,
            &text::shown_program(claude.program(), &home),
        );
        message.push(' ');
        message.push_str(text::sign_in_cli());
        return Err(Error::Invalid(message));
    }
    println!("{}", text::ready(&ready.version));
    Ok(())
}
fn claude_sign_out() -> Result<()> {
    let home = home()?;
    let path = std::env::var_os("PATH");
    claude_sign_out_in(
        &home,
        path.as_deref(),
        &voice_agent::claude::fallbacks(&home),
    )?;
    println!("{}", voice_agent::text::SIGN_OUT_SUCCESS);
    Ok(())
}

fn claude_sign_out_in(
    home: &std::path::Path,
    path: Option<&std::ffi::OsStr>,
    fallbacks: &[PathBuf],
) -> Result<()> {
    let forgotten = voice_agent::claude::forget_key(home);
    let logout = match voice_agent::claude::find_for_sign_out_in(home, path, fallbacks) {
        Ok(claude) => claude.sign_out(home),
        Err(Error::Invalid(message)) if message == voice_agent::text::NOT_INSTALLED => {
            match std::fs::symlink_metadata(
                voice_agent::claude::profile_folder(home).join(".credentials.json"),
            ) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                _ => Err(Error::Invalid(
                    voice_agent::text::SIGN_OUT_NOT_INSTALLED_FILE_LEFT.into(),
                )),
            }
        }
        Err(error) => Err(error),
    };
    forgotten.and(logout)
}

/// Read a pasted key without echo, keeping all input buffers zeroized on every exit.
fn read_key(stop: &std::sync::atomic::AtomicBool) -> Result<voice_save::secret::Secret> {
    use std::{
        io::{Read, Write},
        sync::atomic::Ordering,
    };
    use voice_agent::text;
    use zeroize::Zeroizing;

    struct EchoGuard(libc::termios);
    impl Drop for EchoGuard {
        fn drop(&mut self) {
            // SAFETY: the saved settings came from fd 0 and remain live throughout the call.
            unsafe {
                libc::tcsetattr(0, libc::TCSANOW, &self.0);
            }
            eprintln!();
        }
    }

    // SAFETY: isatty only inspects the process's stdin descriptor.
    let _echo = if unsafe { libc::isatty(0) } == 1 {
        eprintln!("{}", text::KEY_HOW);
        eprintln!("{}", text::KEY_PROMPT);
        std::io::stderr()
            .flush()
            .map_err(|_| Error::Invalid(text::FAILED.into()))?;
        // SAFETY: tcgetattr initializes the termios before it is read; both pointers are valid.
        let mut saved: libc::termios = unsafe { std::mem::zeroed() };
        if unsafe { libc::tcgetattr(0, &mut saved) } != 0 {
            return Err(Error::Invalid(text::FAILED.into()));
        }
        let guard = EchoGuard(saved);
        let mut hidden = saved;
        hidden.c_lflag &= !libc::ECHO;
        // SAFETY: hidden holds the valid settings from tcgetattr, with only ECHO cleared.
        if unsafe { libc::tcsetattr(0, libc::TCSANOW, &hidden) } != 0 {
            return Err(Error::Invalid(text::FAILED.into()));
        }
        Some(guard)
    } else {
        None
    };

    let mut input = Zeroizing::new(Vec::with_capacity(4096));
    let mut buffer = Zeroizing::new([0u8; 128]);
    // Read fd 0 directly: Stdin's shared buffer cannot be zeroized here.
    use std::os::fd::BorrowedFd;
    // SAFETY: stdin stays open while its descriptor is borrowed and duplicated.
    let fd = unsafe { BorrowedFd::borrow_raw(0) }
        .try_clone_to_owned()
        .map_err(|_| Error::Invalid(text::FAILED.into()))?;
    let mut stdin = std::fs::File::from(fd);
    'read: loop {
        if stop.load(Ordering::SeqCst) {
            return Err(Error::Invalid(text::SIGN_IN_STOPPED.into()));
        }
        match stdin.read(buffer.as_mut()) {
            Ok(0) => break,
            Ok(count) => {
                for &byte in &buffer[..count] {
                    if byte == b'\n' {
                        break 'read;
                    }
                    if input.len() == 4096 {
                        return Err(Error::Invalid(text::KEY_SHAPE.into()));
                    }
                    input.push(byte);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {
                if stop.load(Ordering::SeqCst) {
                    return Err(Error::Invalid(text::SIGN_IN_STOPPED.into()));
                }
            }
            Err(_) => return Err(Error::Invalid(text::KEY_SHAPE.into())),
        }
    }
    let key = std::str::from_utf8(&input).map_err(|_| Error::Invalid(text::KEY_SHAPE.into()))?;
    Ok(voice_save::secret::Secret::new(
        key.trim_matches(|c: char| c.is_ascii_whitespace())
            .to_owned(),
    ))
}

fn claude_sign_in(sign_in: voice_agent::claude::SignIn) -> Result<()> {
    use voice_agent::{claude, text};
    let stop = claude::stop_on_interrupt();
    let home = home()?;
    let path = std::env::var_os("PATH");
    let mut pasted_key = None;
    let claude = match claude::find(path.as_deref(), &home) {
        Err(Error::Invalid(message))
            if message == text::KEY_UNREADABLE && claude::takes_key(sign_in) =>
        {
            let key = read_key(stop)?;
            if stop.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(Error::Invalid(text::SIGN_IN_STOPPED.into()));
            }
            if !voice_agent::console_key::valid(key.expose()) {
                return Err(Error::Invalid(text::KEY_SHAPE.into()));
            }
            claude::forget_key(&home)?;
            pasted_key = Some(key);
            claude::find(path.as_deref(), &home)?
        }
        found => found?,
    };
    let status = claude.status(&home)?;
    if stop.load(std::sync::atomic::Ordering::SeqCst) {
        return Err(Error::Invalid(text::SIGN_IN_STOPPED.into()));
    }
    if status.signed_in {
        println!("{}", text::ready(&status.version));
        return Ok(());
    }
    if claude::takes_key(sign_in) {
        let key = match pasted_key {
            Some(key) => key,
            None => read_key(stop)?,
        };
        if stop.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(Error::Invalid(text::SIGN_IN_STOPPED.into()));
        }
        claude.save_key(&home, key)?;
        if stop.load(std::sync::atomic::Ordering::SeqCst) {
            claude::forget_key(&home)?;
            return Err(Error::Invalid(text::SIGN_IN_STOPPED.into()));
        }
        println!("{}", text::ready(&status.version));
        return Ok(());
    }
    if claude::starts(sign_in) {
        println!("{}", text::SIGN_IN_WAITING);
    }
    let result = claude.sign_in(&home, stop, sign_in);
    if let Err(Error::Invalid(message)) = &result
        && message == text::SIGN_IN_STOPPED
    {
        return result;
    }
    if let Ok(status) = claude.status(&home) {
        if status.signed_in {
            println!("{}", text::ready(&status.version));
            return Ok(());
        }
        if status.subscription_refused {
            return Err(Error::Invalid(text::SUBSCRIPTION_REFUSED.into()));
        }
    }
    Err(result
        .err()
        .unwrap_or_else(|| Error::Invalid(text::SIGN_IN_FAILED.into())))
}
fn cap_for(
    home: &std::path::Path,
    slug: &str,
    daily: Option<f64>,
    call: Option<f64>,
    subscription: bool,
) -> Result<voice_agent::ledger::Cap> {
    use voice_agent::ledger::Cap;
    let saved = Cap::load(home, slug)?;
    let daily = if subscription {
        0.0
    } else {
        daily.unwrap_or(saved.daily_usd())
    };
    let call = call.unwrap_or_else(|| {
        let step = saved.call_usd();
        if daily > 0.0 && step > 0.0 {
            step.min(daily)
        } else {
            step
        }
    });
    Ok(Cap::new(daily, call)?.for_sign_in(subscription))
}
fn limit_show(member_dir: PathBuf) -> Result<()> {
    use voice_agent::{ledger::Cap, text};
    let (member, home) = member_and_home(&member_dir)?;
    let cap = Cap::load(&home, &member.slug)?;
    if signed_in_with_subscription(&home, &member) {
        println!("{}", text::LIMIT_SUBSCRIPTION);
    } else {
        println!("{}", text::limit(cap));
    }
    Ok(())
}
fn limit_set(member_dir: PathBuf, daily_usd: f64, step_usd: f64) -> Result<()> {
    use voice_agent::{ledger::Cap, text};
    let (member, home) = member_and_home(&member_dir)?;
    let cap = Cap::new(daily_usd, step_usd)?;
    let _lock = voice_ingest::private::lock_existing_state(&home, &member.slug).map_err(
        |error| match error {
            Error::Io { ref source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
                Error::Invalid(text::NO_STATE_FOR_LIMIT.into())
            }
            error => error,
        },
    )?;
    cap.save(&home, &member.slug)?;
    drop(_lock);
    if signed_in_with_subscription(&home, &member) {
        println!("{}", text::LIMIT_SAVED_SUBSCRIPTION);
    } else {
        println!("{}", text::limit(cap));
    }
    Ok(())
}
fn model_or_default(model: Option<String>, chosen: &voice_agent::chosen::Chosen) -> String {
    model.unwrap_or_else(|| chosen.default_model().to_owned())
}

fn closing_spend(
    session: &voice_agent::ledger::Session,
    subscription: bool,
    choice: ProviderChoice,
) -> Result<String> {
    use voice_agent::text;
    match choice {
        ProviderChoice::SelfHosted => Ok(text::SPEND_OWN_SERVER.into()),
        ProviderChoice::Command => Ok(text::SPEND_OWN_COMMAND.into()),
        ProviderChoice::ClaudeCode if subscription => Ok(text::usage(session.used_today()?)),
        ProviderChoice::ClaudeCode => Ok(text::spend(
            session.spent_today()?,
            session.cap().daily_usd(),
        )),
    }
}

fn signed_in_with_subscription(home: &Path, member: &Member) -> bool {
    use voice_agent::claude;
    if !matches!(
        provider_choice(member),
        None | Some(ProviderChoice::ClaudeCode)
    ) {
        return false;
    }
    claude::SUBSCRIPTION_OFFERED
        && claude::find(std::env::var_os("PATH").as_deref(), home)
            .and_then(|claude| claude.status(home))
            .is_ok_and(|status| status.subscription)
}

fn spend(member_dir: PathBuf, daily_cap_usd: Option<f64>) -> Result<()> {
    use voice_agent::{ledger::Session, text};
    let home = home()?;
    let member = checked_member(&member_dir, &home)?;
    let subscription = signed_in_with_subscription(&home, &member);
    let cap = cap_for(&home, &member.slug, daily_cap_usd, None, subscription)?;
    let session = Session::open(&home, &member.slug, cap)?;
    let report = if subscription {
        text::usage(session.used_today()?)
    } else {
        text::spend(session.spent_today()?, session.cap().daily_usd())
    };
    println!("{report}");
    Ok(())
}
struct BuildArgs {
    corpus: String,
    model: Option<String>,
    daily_cap_usd: Option<f64>,
    call_cap_usd: Option<f64>,
}
fn build(member_dir: PathBuf, args: BuildArgs) -> Result<()> {
    use voice_agent::{claude, ledger::Session};
    use voice_build::{build, interview, report, run, text};
    let (member, home) = member_and_home(&member_dir)?;
    run::prepare(&member, &member_dir, &home, &args.corpus)?;
    let path = std::env::var_os("PATH");
    let chosen =
        voice_agent::chosen::choose(&home, path.as_deref(), &claude::fallbacks(&home), &member)
            .map_err(Error::from)?;
    let model = model_or_default(args.model.clone(), &chosen);
    let subscription = chosen.check(&home).map_err(Error::from)?;
    let cap = cap_for(
        &home,
        &member.slug,
        args.daily_cap_usd,
        args.call_cap_usd,
        subscription,
    )?;
    let guard = Guard::new(chosen.providers(), Ceilings::for_member(&member)?);
    let session =
        Session::open_existing(&home, &member.slug, cap).map_err(|error| match error {
            Error::Io { ref source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
                nothing_yet(&member.slug)
            }
            error => error,
        })?;
    let prepared = run::prepare(&member, &member_dir, &home, &args.corpus)?;
    if prepared.answered < interview::THIN_BELOW {
        println!("{}", text::thin_history(prepared.answered));
    }
    let built = build::build(
        &guard,
        &session,
        &home,
        &prepared.inputs(&member, &args.corpus, &model),
        &mut |p| println!("{}", p.line),
    )?;
    println!("{}", text::CHECKING);
    let checked = run::check(&member, &prepared, &built, &model)?;
    let report = run::save(&member, &member_dir, &home, checked)?;
    println!("{}", text::written(&member_dir.display().to_string()));
    for line in report::render(&report) {
        println!("{line}");
    }
    println!(
        "{}",
        closing_spend(&session, subscription, chosen.choice())?
    );
    Ok(())
}
fn report(member_dir: PathBuf) -> Result<()> {
    use voice_build::{report, text};
    let (member, home) = member_and_home(&member_dir)?;
    let built = report::read(&home, &member.slug)?;
    if let Some(report) = &built {
        println!("{}", text::report_from(&report.built));
        for line in report::render(report) {
            println!("{line}");
        }
    } else {
        println!("{}", text::no_report(&member_dir.display().to_string()));
    }
    let store = voice_grow::store::Store::open(&home, &member)?;
    if let Some(line) =
        voice_grow::apply::growth(&store, built.as_ref().map(|report| report.built.as_str()))?
    {
        println!("{line}");
    }
    Ok(())
}
struct DraftArgs {
    corpus: String,
    labels: Option<String>,
    kind: Vec<String>,
    per_kind: u8,
    model: Option<String>,
    daily_cap_usd: Option<f64>,
    call_cap_usd: Option<f64>,
    replace: bool,
}
struct DraftPlan {
    answered: usize,
    form: voice_build::interview::Form,
    weights: Vec<(String, Option<usize>)>,
    weighted: bool,
}
fn draft_plan(
    home: &Path,
    member: &voice_core::member::Member,
    book: &voice_steps::book::Book,
    args: &DraftArgs,
) -> Result<DraftPlan> {
    use voice_build::{interview, report, text};
    use voice_ingest::{corpus::read_records, private::read_private_optional};
    use voice_steps::{input::read_objects, labels::tally};
    if !args.kind.is_empty() {
        for (at, kind) in args.kind.iter().enumerate() {
            if kind == "other" || !book.categories.contains(kind) {
                return Err(Error::Invalid(text::invalid_practice_kind(kind)));
            }
            if args.kind[..at].contains(kind) {
                return Err(Error::Invalid(text::repeated_practice_kind(kind)));
            }
        }
        if args.kind.len() > interview::MOST_THIN_KINDS {
            return Err(Error::Invalid(text::TOO_MANY_PRACTICE_KINDS.into()));
        }
        return Ok(DraftPlan {
            answered: 0,
            form: interview::Form::Practice {
                per_kind: usize::from(args.per_kind),
            },
            weights: args.kind.iter().map(|kind| (kind.clone(), None)).collect(),
            weighted: false,
        });
    }
    let records = match read_private_optional(home, &member.slug, &args.corpus)? {
        Some(bytes) => read_records(&args.corpus, &bytes)?,
        None => Vec::new(),
    };
    let answered = interview::answered(&records);
    let form = interview::Form::for_answered(answered);
    let rows = match &args.labels {
        Some(labels) => {
            let given = read_objects(labels, &json_at(home, &member.slug, labels)?)?;
            Some(tally(&args.corpus, &records, labels, &given)?)
        }
        None => None,
    };
    let (weights, weighted) = match rows {
        Some(rows) => (interview::weights(book, Some(&rows))?, true),
        None => {
            let report = report::read(home, &member.slug).ok().flatten();
            (
                interview::weights_from_report(book, report.as_ref())?,
                report.is_some(),
            )
        }
    };
    let weights = if form == interview::Form::Short {
        interview::thin_kinds(&weights)
    } else {
        weights
    };
    Ok(DraftPlan {
        answered,
        form,
        weights,
        weighted,
    })
}
fn interview_draft(member_dir: PathBuf, args: DraftArgs) -> Result<()> {
    use voice_agent::{claude, ledger::Session};
    use voice_build::{interview, text};
    use voice_ingest::private::{read_private_optional, write_private};
    use voice_steps::{book::book, input::pretty};
    let (member, home) = member_and_home(&member_dir)?;
    let book = book(&member)?;
    let existed = voice_core::member::private_state_dir(&member, &home)
        .is_some_and(|dir| dir.symlink_metadata().is_ok());
    let DraftPlan {
        answered,
        form,
        weights,
        ..
    } = draft_plan(&home, &member, &book, &args)?;
    if form == interview::Form::Short && weights.is_empty() {
        println!("{}", text::enough(answered));
        return Ok(());
    }
    if !args.replace && read_private_optional(&home, &member.slug, form.questions_file())?.is_some()
    {
        return Err(Error::Invalid(text::ALREADY_DRAFTED.into()));
    }
    let path = std::env::var_os("PATH");
    let chosen =
        voice_agent::chosen::choose(&home, path.as_deref(), &claude::fallbacks(&home), &member)
            .map_err(Error::from)?;
    let model = model_or_default(args.model.clone(), &chosen);
    let subscription = chosen.check(&home).map_err(Error::from)?;
    let cap = cap_for(
        &home,
        &member.slug,
        args.daily_cap_usd,
        args.call_cap_usd,
        subscription,
    )?;
    let guard = Guard::new(chosen.providers(), Ceilings::for_member(&member)?);
    let session = if existed {
        Session::open_existing(&home, &member.slug, cap).map_err(|error| match error {
            Error::Io { ref source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
                nothing_yet(&member.slug)
            }
            error => error,
        })?
    } else {
        Session::open(&home, &member.slug, cap)?
    };
    let DraftPlan {
        answered,
        form,
        weights,
        weighted,
    } = draft_plan(&home, &member, &book, &args)?;
    if form == interview::Form::Short && weights.is_empty() {
        println!("{}", text::enough(answered));
        return Ok(());
    }
    // Again under the lock: another draft may have saved questions since the first look.
    if !args.replace && read_private_optional(&home, &member.slug, form.questions_file())?.is_some()
    {
        return Err(Error::Invalid(text::ALREADY_DRAFTED.into()));
    }
    let drafted = interview::draft(form, &guard, &session, &model, &book, &weights)?;
    write_private(
        &home,
        &member.slug,
        form.questions_file(),
        pretty(&serde_json::Value::Object(drafted)).as_bytes(),
    )?;
    println!(
        "{}",
        match form {
            interview::Form::Full => text::drafted(interview::COUNT, weighted),
            interview::Form::Short => text::drafted_short(form.count(&weights), &weights),
            interview::Form::Practice { .. } => {
                text::drafted_practice(form.count(&weights), &weights)
            }
        }
    );
    println!(
        "saved to ~/.claude/state/{}/{}",
        member.slug,
        form.questions_file()
    );
    let folder = member_dir.display().to_string();
    println!(
        "{}",
        match form {
            interview::Form::Practice { .. } => text::practice_next(&folder),
            _ => text::swap(&folder),
        }
    );
    println!(
        "{}",
        closing_spend(&session, subscription, chosen.choice())?
    );
    Ok(())
}
fn interview_answer(
    member_dir: PathBuf,
    corpus: String,
    answers: String,
    questions: Option<String>,
    replace: bool,
) -> Result<()> {
    use voice_build::{interview, text};
    use voice_ingest::{
        filters::Filters,
        mine::to_jsonl,
        private::{read_private_optional, write_private},
    };
    use voice_steps::input::read_object;
    let (member, home) = member_and_home(&member_dir)?;
    let _lock = history_lock_existing(&home, &member.slug, || nothing_yet(&member.slug))?;
    let records = match read_private_optional(&home, &member.slug, &corpus)? {
        Some(bytes) => voice_ingest::corpus::read_records(&corpus, &bytes)?,
        None => Vec::new(),
    };
    let form = interview::Form::for_answered(interview::answered(&records));
    let questions = questions.unwrap_or_else(|| form.questions_file().into());

    if !replace && read_private_optional(&home, &member.slug, form.out())?.is_some() {
        return Err(Error::Invalid(text::ALREADY_ANSWERED.into()));
    }
    let filters = Filters::compile(&member.filters)?;
    let asked = read_object(&questions, &json_at(&home, &member.slug, &questions)?)?;
    let answered = read_object(&answers, &json_at(&home, &member.slug, &answers)?)?;
    let kept = interview::answer(form, &member, &filters, &asked, &answered)?;
    write_private(
        &home,
        &member.slug,
        form.out(),
        to_jsonl(&kept.records).as_bytes(),
    )?;
    print!("{}", interview::summary(&kept));
    println!("saved to ~/.claude/state/{}/{}", member.slug, form.out());
    println!("{}", text::merge_next(&member_dir.display().to_string()));
    Ok(())
}
type Drafter<'a> = Box<
    dyn FnOnce(
            &Guard,
            &voice_agent::ledger::Session,
            &Path,
            &voice_grow::store::Store,
            &voice_core::member::Member,
            &voice_ingest::filters::Filters,
            &str,
        ) -> Result<()>
        + 'a,
>;

/// What `refresh propose` and `refresh backtest` share: the member, Claude Code, the caps, the
/// guard and the session, then the closing spend line.
fn refresh_draft(
    member_dir: &Path,
    model: Option<String>,
    daily_cap_usd: Option<f64>,
    call_cap_usd: Option<f64>,
    draft: Drafter<'_>,
) -> Result<()> {
    use voice_agent::{claude, ledger::Session};
    use voice_grow::store::Store;
    use voice_ingest::filters::Filters;
    let (member, home) = member_and_home(member_dir)?;
    let filters = Filters::compile(&member.filters)?;
    // Preserve the early Console-limit error, even when Claude Code is missing.
    if !signed_in_with_subscription(&home, &member) {
        cap_for(&home, &member.slug, daily_cap_usd, call_cap_usd, false)?;
    }
    let path = std::env::var_os("PATH");
    let chosen =
        voice_agent::chosen::choose(&home, path.as_deref(), &claude::fallbacks(&home), &member)
            .map_err(Error::from)?;
    let model = model_or_default(model, &chosen);
    let subscription = chosen.check(&home).map_err(Error::from)?;
    let cap = cap_for(
        &home,
        &member.slug,
        daily_cap_usd,
        call_cap_usd,
        subscription,
    )?;
    let guard = Guard::new(chosen.providers(), Ceilings::for_member(&member)?);
    let store = Store::open(&home, &member)?;
    let session = Session::open(&home, &member.slug, cap)?;
    draft(&guard, &session, &home, &store, &member, &filters, &model)?;
    println!(
        "{}",
        closing_spend(&session, subscription, chosen.choice())?
    );
    Ok(())
}
fn refresh_propose(
    member_dir: PathBuf,
    model: Option<String>,
    daily_cap_usd: Option<f64>,
    call_cap_usd: Option<f64>,
) -> Result<()> {
    use voice_grow::{
        refresh::{self, Proposed},
        store::utc_now,
        text,
    };
    refresh_draft(
        &member_dir,
        model,
        daily_cap_usd,
        call_cap_usd,
        Box::new(|guard, session, home, store, member, filters, model| {
            match refresh::propose(
                guard,
                session,
                home,
                store,
                member,
                &member_dir,
                filters,
                model,
                &utc_now(),
            )? {
                Proposed::Nothing => println!("{}", text::NOTHING_TO_REFRESH),
                Proposed::Drafted(proposal) => {
                    for line in refresh::render(&proposal, &member_dir) {
                        println!("{line}");
                    }
                }
            }
            Ok(())
        }),
    )
}
fn refresh_backtest(
    member_dir: PathBuf,
    model: Option<String>,
    daily_cap_usd: Option<f64>,
    call_cap_usd: Option<f64>,
) -> Result<()> {
    use voice_grow::{
        backtest::{self, Backtested},
        refresh,
        store::utc_now,
        text,
    };
    refresh_draft(
        &member_dir,
        model,
        daily_cap_usd,
        call_cap_usd,
        Box::new(|guard, session, home, store, member, filters, model| {
            match backtest::backtest(
                guard,
                session,
                home,
                store,
                member,
                &member_dir,
                filters,
                model,
                &utc_now(),
                None,
                &mut |line| println!("{line}"),
            )? {
                Backtested::TooFew(n) => println!("{}", text::too_few_to_backtest(n)),
                Backtested::NoneRight => println!("{}", text::BACKTEST_NONE_RIGHT),
                Backtested::Unchanged => println!("{}", text::BACKTEST_UNCHANGED),
                Backtested::Declined => println!("{}", text::BACKTEST_DECLINED),
                Backtested::Drafted(proposal) => {
                    for line in refresh::render(&proposal, &member_dir) {
                        println!("{line}");
                    }
                }
            }
            Ok(())
        }),
    )
}
fn refresh_apply(
    member_dir: PathBuf,
    model: Option<String>,
    daily_cap_usd: Option<f64>,
    call_cap_usd: Option<f64>,
    id: String,
) -> Result<()> {
    use voice_agent::{claude, ledger::Session};
    use voice_build::report;
    use voice_grow::{
        apply::{self, Measured},
        record::KeepOrRevert,
        store::{Store, utc_now},
        text,
    };
    use voice_ingest::filters::Filters;
    let (member, home) = member_and_home(&member_dir)?;
    let filters = Filters::compile(&member.filters)?;
    let path = std::env::var_os("PATH");
    let chosen =
        voice_agent::chosen::choose(&home, path.as_deref(), &claude::fallbacks(&home), &member)
            .map_err(Error::from)?;
    let model = model_or_default(model, &chosen);
    let subscription = chosen.check(&home).map_err(Error::from)?;
    let cap = cap_for(
        &home,
        &member.slug,
        daily_cap_usd,
        call_cap_usd,
        subscription,
    )?;
    let guard = Guard::new(chosen.providers(), Ceilings::for_member(&member)?);
    let store = Store::open(&home, &member)?;
    let session = Session::open(&home, &member.slug, cap)?;
    let Measured {
        proposal,
        measurement,
        already,
    } = apply::measure(
        &guard,
        &session,
        &home,
        &store,
        &member,
        &member_dir,
        &filters,
        &model,
        &id,
        &utc_now,
        &mut |line| println!("{line}"),
    )?;
    let finished = apply::finish(
        &store,
        &member,
        &member_dir,
        &filters,
        &proposal,
        &measurement,
    )?;
    let kept = finished.outcome == KeepOrRevert::Keep;
    if already {
        println!(
            "{}",
            if finished.left.is_empty() {
                text::nothing_left(&id, kept)
            } else {
                text::finished_left(&id)
            }
        );
    } else {
        println!(
            "{}",
            if kept {
                text::kept(&id)
            } else {
                text::undone(&id)
            }
        );
        println!("{}", measurement.reason);
    }
    let built = report::read(&home, &member.slug)?;
    if let Some(report) = &built {
        for line in report::render(report) {
            println!("{line}");
        }
    }
    if let Some(line) = apply::growth(&store, built.as_ref().map(|report| report.built.as_str()))? {
        println!("{line}");
    }
    println!(
        "{}",
        closing_spend(&session, subscription, chosen.choice())?
    );
    Ok(())
}
fn refresh_show(member_dir: PathBuf, proposal: Option<String>) -> Result<()> {
    use voice_grow::{refresh, store::Store, text};
    let (member, home) = member_and_home(&member_dir)?;
    let store = Store::open(&home, &member)?;
    if let Some(proposal) = refresh::show(&store, &member_dir, proposal.as_deref())? {
        for line in refresh::render(&proposal, &member_dir) {
            println!("{line}");
        }
    } else {
        println!("{}", text::NO_OPEN);
    }
    Ok(())
}
fn read_answer_note(home: &Path, slug: &str, argument: &str) -> Result<(StateLock, String)> {
    use voice_grow::text;
    use voice_ingest::private::{place, read_private_at_max, validate_json_name};
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Note {
        note: String,
    }
    let (folder, name) = place(argument)?;
    validate_json_name(name)?;
    let lock = history_lock_existing(home, slug, || nothing_yet(slug))?;
    let input = read_private_at_max(home, slug, folder, name, 16 * 1024)?;
    let shape = || Error::Invalid(text::NOTE_SHAPE.into());
    let input = std::str::from_utf8(&input).map_err(|_| shape())?;
    // Serde also accepts structs from arrays; this file must hold an object.
    if !input.trim_start().starts_with('{') {
        return Err(shape());
    }
    let input: Note = serde_json::from_str(input).map_err(|_| shape())?;
    let note = input.note.trim();
    if note.is_empty() {
        return Err(Error::Invalid(text::NOTE_EMPTY.into()));
    }
    if note
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    {
        return Err(Error::Invalid(text::NOTE_CONTROL.into()));
    }
    Ok((lock, note.to_owned()))
}

fn refresh_answer(
    member_dir: PathBuf,
    proposal: String,
    decision: voice_grow::record::Decision,
    note: Option<String>,
) -> Result<()> {
    use voice_grow::{
        record::Decision,
        refresh,
        store::{Store, utc_now},
        text,
    };
    let (member, home) = member_and_home(&member_dir)?;
    let store = Store::open(&home, &member)?;
    if let Some(note) = note {
        let (_lock, note) = read_answer_note(&home, &member.slug, &note)?;
        refresh::answer_locked(
            &store,
            &member_dir,
            &proposal,
            decision,
            Some(&note),
            &utc_now(),
        )?;
    } else {
        refresh::answer(&store, &member_dir, &proposal, decision, None, &utc_now())?;
    }
    println!(
        "{}",
        match decision {
            Decision::Approved => text::approved(&proposal),
            Decision::Rejected => text::rejected(&proposal),
        }
    );
    Ok(())
}
fn keep_answer(member_dir: PathBuf, signal: String) -> Result<()> {
    use voice_grow::{
        keep,
        store::{Store, utc_now},
        text,
    };
    use voice_ingest::filters::Filters;
    let (member, home) = member_and_home(&member_dir)?;
    let filters = Filters::compile(&member.filters)?;
    let (folder, name) = voice_ingest::private::place(&signal)?;
    voice_ingest::private::validate_json_name(name)?;
    let _lock = history_lock_existing(&home, &member.slug, || nothing_yet(&member.slug))?;
    let input =
        voice_ingest::private::read_private_at_max(&home, &member.slug, folder, name, 64 * 1024)?;
    let store = Store::open(&home, &member)?;
    keep::keep_locked(&store, &member, &filters, &input, &utc_now())?;
    println!("{}", text::KEPT);
    println!("saved to ~/.claude/state/{}/growth/", member.slug);
    Ok(())
}
fn cases(member_dir: PathBuf) -> Result<()> {
    use voice_grow::{store::Store, text};
    let (member, home) = member_and_home(&member_dir)?;
    let categories = voice_steps::book::book(&member)?.categories;
    let store = Store::open(&home, &member)?;
    println!("{}", text::cases_summary(&store.cases()?, &categories));
    Ok(())
}
fn github_client(http: &UreqHttp) -> Result<Github<'_>> {
    Github::new(
        http,
        Endpoints::github(),
        github::client_id().ok_or_else(|| Error::Invalid(text::NOT_SET_UP.into()))?,
    )
}
fn save_options(path: PathBuf) -> Result<()> {
    let home = home()?;
    let member = MemberPaths::load(&path, &home)?;
    let options = flow::options(&flow::detect(&Git::system(), &home, &member.dir)?, &home);
    for (index, choice) in options.choices.iter().enumerate() {
        let label = match choice {
            Choice::Existing { label, .. } | Choice::Github { label } | Choice::Local { label } => {
                label
            }
        };
        let recommended = if index == options.selected {
            " (recommended)"
        } else {
            ""
        };
        println!("{}. {label}{recommended}", index + 1);
    }
    if let Some(note) = options.note {
        println!("{note}");
    }
    Ok(())
}
fn save_sign_in() -> Result<()> {
    let http = UreqHttp::default();
    let github = github_client(&http)?;
    let code = github.start_sign_in()?;
    println!(
        "{}",
        text::sign_in_prompt(&code.verification_uri, &code.user_code)
    );
    println!("{}", text::SIGN_IN_WAITING);
    let token = github.finish_sign_in(&code, &mut std::thread::sleep)?;
    let account = github.account(&token)?;
    Keychain::github().save(&token)?;
    println!("{}", text::signed_in(&account.login));
    Ok(())
}
fn save_sign_out() -> Result<()> {
    Keychain::github().forget()?;
    println!("{}", text::SIGNED_OUT);
    Ok(())
}
fn save_choose_local(path: PathBuf) -> Result<()> {
    let member = MemberPaths::load(&path, &home()?)?;
    Saver {
        git: &Git::system(),
        github: None,
        tokens: &Keychain::github(),
    }
    .choose_local(&member)?;
    println!("{}", text::CHOSE_LOCAL);
    Ok(())
}
fn save_choose_existing(path: PathBuf, folder: PathBuf) -> Result<()> {
    let http = UreqHttp::default();
    let github = github_client(&http)?;
    let home = home()?;
    let member = MemberPaths::load(&path, &home)?;
    let record = Saver {
        git: &Git::system(),
        github: Some(&github),
        tokens: &Keychain::github(),
    }
    .choose_existing(&member, &home, &folder, &GithubRemotes { github: &github })?;
    let SaveRecord::Existing { repo, .. } = record else {
        unreachable!("choose_existing returns an existing save record");
    };
    println!("{}", text::chose_existing(&flow::shown(&repo, &home)));
    Ok(())
}
fn save_choose_github(path: PathBuf, name: String) -> Result<()> {
    let http = UreqHttp::default();
    let github = github_client(&http)?;
    let member = MemberPaths::load(&path, &home()?)?;
    let repo = Saver {
        git: &Git::system(),
        github: Some(&github),
        tokens: &Keychain::github(),
    }
    .choose_github(&member, &name)?;
    println!("{}", text::chose_github(&repo.full()));
    Ok(())
}
fn save_push(path: PathBuf) -> Result<()> {
    let home = home()?;
    let member = MemberPaths::load(&path, &home)?;
    let http = UreqHttp::default();
    let github = github::client_id()
        .map(|id| Github::new(&http, Endpoints::github(), id))
        .transpose()?;
    let remotes = github.as_ref().map(|github| GithubRemotes { github });
    let check: &dyn RemoteCheck = match &remotes {
        Some(remotes) => remotes,
        None => &voice_api::UnavailableRemotes,
    };
    let saved = Saver {
        git: &Git::system(),
        github: github.as_ref(),
        tokens: &Keychain::github(),
    }
    .save_now_from(
        &member,
        &home,
        &voice_api::FolderPrivacy,
        check,
        voice_save::computer::name().as_deref(),
    )?;
    match saved {
        Saved::KeptLocal => println!("{}", text::KEPT_LOCAL),
        Saved::Pushed { message } => println!("{message}"),
    }
    Ok(())
}

fn open_saved(repo: Option<String>, slug: Option<String>) -> Result<()> {
    let failure = |error: voice_api::dto::Failure| Error::Invalid(error.message);
    match (repo, slug) {
        (Some(repo), Some(slug)) => {
            let (owner, repo) = repo.split_once('/').ok_or_else(|| {
                Error::Invalid(
                    "Choose a saved assistant with: voice open <owner>/<repo> <slug>".into(),
                )
            })?;
            let opened = voice_api::save::open_saved(voice_api::dto::OpenSavedRequest {
                owner: owner.into(),
                repo: repo.into(),
                slug,
            })
            .map_err(failure)?;
            println!("{}", opened.message);
            if let Some(backup) = opened.backup {
                println!("backup: {backup}");
            }
            println!(
                "Next: voice consent agree ~/.claude/crew/{}",
                opened.assistant.slug
            );
        }
        (None, None) => {
            let saved = voice_api::save::saved_on_github().map_err(failure)?;
            if !saved.signed_in {
                return Err(Error::Invalid(
                    "Sign in to GitHub first: voice save sign-in".into(),
                ));
            }
            if saved.items.is_empty() {
                println!("Voice found no saved assistants in your private GitHub repos.");
            }
            for item in saved.items {
                println!(
                    "{}/{}  {}  {}{}",
                    item.owner,
                    item.repo,
                    item.slug,
                    item.name,
                    if item.here {
                        "  (on this computer)"
                    } else {
                        ""
                    }
                );
            }
        }
        _ => unreachable!("clap requires the repo and slug together"),
    }
    Ok(())
}

fn places(claude_home: Option<PathBuf>) -> Result<Places> {
    let home = std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .ok_or_else(|| Error::Invalid("HOME is not set".into()))?;
    let home = PathBuf::from(home);
    let claude_home = claude_home.unwrap_or_else(|| {
        voice_api::claude_home(&home, std::env::var_os("CLAUDE_CONFIG_DIR").as_deref())
    });
    Ok(Places { home, claude_home })
}
fn forget(member_dir: PathBuf, yes: bool) -> Result<()> {
    let home = places(None)?.home;
    let member = read_member(&member_dir.join("member.json"))?;
    let mut forgotten = voice_core::forget::forget(&member_dir, &home, false)?;
    if yes && forgotten.existed {
        let _lock = match voice_ingest::private::lock_existing_state(&home, &member.slug) {
            Ok(lock) => lock,
            Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
                println!(
                    "Nothing to forget: {} is not there.",
                    forgotten.path.display()
                );
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        forgotten = voice_core::forget::forget(&member_dir, &home, true)?;
    }
    if !forgotten.existed {
        println!(
            "Nothing to forget: {} is not there.",
            forgotten.path.display()
        );
    } else if yes {
        println!(
            "Deleted {} files in {}. {}'s own files in {} are untouched.",
            forgotten.files,
            forgotten.path.display(),
            member.name,
            member_dir.display()
        );
        if let Some(stays) = voice_api::panels::left_in_radio(&home, &member) {
            println!("{stays}");
        }
    } else {
        println!(
            "This deletes {} files in {}: the history {} learned from and the drafts of each build.",
            forgotten.files,
            forgotten.path.display(),
            member.name
        );
        println!(
            "{}'s own files in {} stay.",
            member.name,
            member_dir.display()
        );
        println!("To go ahead: voice forget {} --yes", member_dir.display());
    }
    Ok(())
}
fn pack(member_dir: PathBuf, out: PathBuf) -> Result<()> {
    let member = read_member(&member_dir.join("member.json"))?;
    let paths = voice_core::pack::pack(&member_dir, &out)?;
    println!(
        "Made {}'s claude.ai Project pack in {}:",
        member.name,
        out.display()
    );
    for path in paths {
        println!(
            "  {}",
            path.file_name().expect("pack file has a name").display()
        );
    }
    println!(
        "To use it: in claude.ai, make a new Project, paste instructions.md into \"Set project"
    );
    println!(
        "instructions\", and add the other files to the Project's knowledge with the + button."
    );
    Ok(())
}
fn turn_on(member_dir: PathBuf, claude_home: Option<PathBuf>, replace_old: bool) -> Result<()> {
    let places = places(claude_home)?;
    let member = voice_core::crew::MemberDir::open(&member_dir)?.member;
    let found = match voice_core::replace_old::find(&places, &member.slug) {
        Ok(found) => Some(found),
        Err(_) if !replace_old => None,
        Err(error) => return Err(error),
    };
    if found.as_ref().is_some_and(|found| found.skill.is_some()) && !replace_old {
        return Err(Error::Invalid(format!(
            "Claude Code already has a skill called {} that Voice didn't add, so Voice didn't turn {} on. Run voice on <member_dir> --replace-old to back it up and move it aside.",
            member.slug, member.name
        )));
    }
    if found.as_ref().is_some_and(|found| found.any()) && replace_old {
        let replaced = voice_core::replace_old::replace(
            &places,
            &member.slug,
            &voice_agent::ledger::local_stamp(std::time::SystemTime::now()),
        )?;
        println!("backup: {}", replaced.backup.display());
        if let Some(leftover) = replaced.leftover {
            println!("left: {}", leftover.display());
        }
    }
    let on = install::turn_on(&member_dir, &places)?;
    println!("{} is on in Claude Code.", on.name);
    println!("Added the skill /{} in {}.", on.slug, on.skill.display());
    println!("Added one line to {}:", on.claude_md.display());
    println!("  {}", on.import_line);
    println!(
        "Start a new Claude Code session to use {0}. To turn {0} off: voice off",
        on.name
    );
    Ok(())
}
fn turn_off(claude_home: Option<PathBuf>) -> Result<()> {
    let off = install::turn_off(&places(claude_home)?)?;
    match off.name {
        None => println!("No assistant is on in Claude Code."),
        Some(name) if off.left.is_empty() => {
            println!("{name} is off. Everything Voice added is removed.")
        }
        Some(name) => {
            println!("{name} is off. These were left in place:");
            for left in off.left {
                println!("  {}: {}", left.path.display(), left.why);
            }
        }
    }
    Ok(())
}
fn status(claude_home: Option<PathBuf>) -> Result<()> {
    match install::status(&places(claude_home)?)? {
        None => println!("No assistant is on in Claude Code."),
        Some(status) => {
            println!("{} is on in Claude Code.", status.name);
            println!(
                "The line in CLAUDE.md: {}",
                if status.line { "there" } else { "missing" }
            );
            for (path, state) in status.files {
                let state = match state {
                    FileState::Present => "there",
                    FileState::Changed => "changed",
                    FileState::Missing => "missing",
                };
                println!("{}: {state}", path.display());
            }
            if status.out_of_date {
                println!(
                    "{} has changed since it was turned on. To update it: voice on {}",
                    status.name,
                    status.member_dir.display()
                );
            }
        }
    }
    Ok(())
}

fn run(cli: Cli) -> Result<std::process::ExitCode> {
    let result = match cli.command {
        Some(Command::CheckText {
            member_dir,
            model_check,
        }) => return check_text::run(member_dir, model_check),
        Some(Command::Reader { step }) => {
            std::panic::set_hook(Box::new(|_| {}));
            let home = std::env::var_os("HOME")
                .filter(|home| !home.is_empty())
                .map(PathBuf::from);
            return Ok(
                if voice_api::reader::serve(
                    home.as_deref(),
                    step.into(),
                    &mut std::io::stdin().lock(),
                    &mut std::io::stdout().lock(),
                ) {
                    std::process::ExitCode::SUCCESS
                } else {
                    std::process::ExitCode::FAILURE
                },
            );
        }
        Some(Command::Roles { command }) => return roles::run(command),
        Some(Command::Skills { command }) => return skills::run(command),
        Some(Command::Anonymize { member_dir, out }) => return skills::anonymize(member_dir, out),
        Some(Command::Ceilings { command }) => ceilings(command),
        Some(Command::Panel { command }) => return panel::run(command),
        Some(Command::Radio { command }) => return radio::run(command),
        Some(Command::New {
            name,
            principal,
            pronouns,
            principal_pronouns,
            bring_in,
            leave,
            claude_home,
        }) => assistants::make(
            &name,
            &pronouns,
            &principal,
            &principal_pronouns,
            bring_in,
            &leave,
            claude_home,
        ),
        Some(Command::Existing { name, claude_home }) => assistants::existing(&name, claude_home),
        Some(Command::Assistants) => assistants::list(),
        Some(Command::Consent { command }) => match command {
            ConsentCommand::Show => {
                assistants::show_consent();
                Ok(())
            }
            ConsentCommand::Agree { member_dir } => assistants::agree(member_dir),
        },
        Some(Command::PrivacyCheck { folder }) => {
            let report = voice_ingest::check::privacy_check(&folder)?;
            print!("{}", voice_ingest::check::render(&report));
            return Ok(if report.hits.is_empty() {
                std::process::ExitCode::SUCCESS
            } else {
                std::process::ExitCode::FAILURE
            });
        }
        Some(Command::CheckLabels {
            member_dir,
            chunk,
            labels,
            mode,
        }) => return check_labels(member_dir, chunk, labels, mode),
        Some(Command::Shingle {
            member_dir,
            doc,
            corpora,
            n,
        }) => return shingle(member_dir, doc, corpora, n),
        Some(Command::Chunk {
            member_dir,
            corpus,
            out_dir,
            size,
        }) => chunk(member_dir, corpus, out_dir, size),
        Some(Command::Tally {
            member_dir,
            corpus,
            labels,
            json,
        }) => tally(member_dir, corpus, labels, json),
        Some(Command::DistilIn {
            member_dir,
            corpus,
            labels,
            out_dir,
        }) => distil_in(member_dir, corpus, labels, out_dir),
        Some(Command::Score {
            member_dir,
            answers,
            labels,
            predictions,
            json,
        }) => score(member_dir, answers, labels, predictions, json),
        Some(Command::Similar {
            member_dir,
            corpus,
            query,
            stdin,
            k,
            json,
        }) => similar(member_dir, corpus, query, stdin, k, json),
        Some(Command::Record { member_dir, args }) => record::run(member_dir, args),
        Some(Command::Round {
            member_dir,
            name,
            questions,
            answers,
            heldout,
            out,
        }) => round(member_dir, name, questions, answers, heldout, out),
        Some(Command::Forget { member_dir, yes }) => forget(member_dir, yes),
        Some(Command::Merge {
            member_dir,
            inputs,
            train,
            rounds,
            out,
            holdout,
            cutoff,
            dry_run,
        }) => {
            use voice_ingest::corpus::Mode;
            let inputs = inputs
                .into_iter()
                .map(|n| (n, Mode::History))
                .chain(train.into_iter().map(|n| (n, Mode::Train)))
                .chain(rounds.into_iter().map(|n| (n, Mode::Round)))
                .collect();
            merge(member_dir, inputs, out, holdout, cutoff, dry_run)
        }
        Some(Command::Split {
            member_dir,
            corpus,
            questions,
            answers,
            dry_run,
        }) => split_corpus(member_dir, corpus, questions, answers, dry_run),
        Some(Command::Mine {
            member_dir,
            projects,
            out,
            holdout,
            cutoff,
            dry_run,
        }) => mine(member_dir, projects, out, holdout, cutoff, dry_run),
        Some(Command::Claudeai { command }) => match command {
            ClaudeaiCommand::Inspect { export } => claudeai_inspect(export),
            ClaudeaiCommand::Titles {
                member_dir,
                export,
                review,
                project_field,
                dry_run,
            } => claudeai_titles(member_dir, export, review, project_field, dry_run),
            ClaudeaiCommand::Mark {
                member_dir,
                mark,
                review,
                uuids,
                project,
                title,
                before,
                after,
                unmarked,
                all,
            } => claudeai_mark(
                member_dir,
                MarkArgs {
                    mark,
                    review,
                    uuids,
                    project,
                    title,
                    before,
                    after,
                    unmarked,
                    all,
                },
            ),
            ClaudeaiCommand::Mine {
                member_dir,
                export,
                review,
                out,
                holdout,
                cutoff,
                dry_run,
            } => claudeai_mine(member_dir, export, review, out, holdout, cutoff, dry_run),
        },
        Some(Command::Folders {
            member_dir,
            projects,
        }) => folders(member_dir, projects),
        Some(Command::Pack { member_dir, out }) => pack(member_dir, out),
        Some(Command::On {
            member_dir,
            claude_home,
            replace_old,
        }) => turn_on(member_dir, claude_home, replace_old),
        Some(Command::Off { claude_home }) => turn_off(claude_home),
        Some(Command::Status { claude_home }) => status(claude_home),
        Some(Command::Member {
            command: MemberCommand::Show { path },
        }) => {
            print!("{}", to_python_json(&read_member(&path)?)?);
            Ok(())
        }
        Some(Command::Save { command }) => match command {
            SaveCommand::Options { path } => save_options(path),
            SaveCommand::SignIn => save_sign_in(),
            SaveCommand::SignOut => save_sign_out(),
            SaveCommand::Choose { path, choice } => match choice {
                SaveChoice::Local => save_choose_local(path),
                SaveChoice::Here { folder } => save_choose_existing(path, folder),
                SaveChoice::Github { name } => save_choose_github(path, name),
            },
            SaveCommand::Push { path } => save_push(path),
        },
        Some(Command::Open { repo, slug, update }) => {
            if update {
                let slug = repo.unwrap_or_else(|| {
                    open_usage_error(
                        clap::error::ErrorKind::MissingRequiredArgument,
                        "Name the assistant's folder, such as wren.",
                    )
                });
                if voice_core::crew::slugify(&slug).as_deref() != Some(slug.as_str()) {
                    open_usage_error(
                        clap::error::ErrorKind::InvalidValue,
                        "Use the assistant's folder name, such as wren.",
                    );
                }
                let taken = voice_api::save::take_newest(voice_api::dto::SlugRequest { slug })
                    .map_err(|error| Error::Invalid(error.message))?;
                println!("{}", taken.message);
                Ok(())
            } else {
                if repo.is_some() && slug.is_none() {
                    open_usage_error(
                        clap::error::ErrorKind::MissingRequiredArgument,
                        "the following required arguments were not provided:\n  <SLUG>",
                    );
                }
                open_saved(repo, slug)
            }
        }
        Some(Command::Agents) => agents(),
        Some(Command::Claude { command }) => match command {
            ClaudeCommand::Check => claude_check(),
            ClaudeCommand::SignOut => claude_sign_out(),
            ClaudeCommand::SignIn {
                #[cfg(feature = "claude-subscription")]
                subscription,
            } => {
                #[cfg(feature = "claude-subscription")]
                let sign_in = if subscription {
                    voice_agent::claude::SignIn::Subscription
                } else {
                    voice_agent::claude::SignIn::Console
                };
                #[cfg(not(feature = "claude-subscription"))]
                let sign_in = voice_agent::claude::SignIn::Console;
                claude_sign_in(sign_in)
            }
        },
        Some(Command::Interview { command }) => match command {
            InterviewCommand::Draft {
                member_dir,
                corpus,
                labels,
                kind,
                per_kind,
                model,
                daily_cap_usd,
                call_cap_usd,
                replace,
            } => interview_draft(
                member_dir,
                DraftArgs {
                    corpus,
                    labels,
                    kind,
                    per_kind,
                    model,
                    daily_cap_usd,
                    call_cap_usd,
                    replace,
                },
            ),
            InterviewCommand::Answer {
                member_dir,
                corpus,
                answers,
                questions,
                replace,
            } => interview_answer(member_dir, corpus, answers, questions, replace),
        },
        Some(Command::Growth { command }) => return growth::run(command),
        Some(Command::Services { json, command }) => return services::run(json, command),
        Some(Command::Service { command }) => return services::service(command),
        Some(Command::Refresh { command }) => match command {
            RefreshCommand::Propose {
                member_dir,
                model,
                daily_cap_usd,
                call_cap_usd,
            } => refresh_propose(member_dir, model, daily_cap_usd, call_cap_usd),
            RefreshCommand::Backtest {
                member_dir,
                model,
                daily_cap_usd,
                call_cap_usd,
            } => refresh_backtest(member_dir, model, daily_cap_usd, call_cap_usd),
            RefreshCommand::Apply {
                member_dir,
                proposal,
                model,
                daily_cap_usd,
                call_cap_usd,
            } => refresh_apply(member_dir, model, daily_cap_usd, call_cap_usd, proposal),
            RefreshCommand::Show {
                member_dir,
                proposal,
            } => refresh_show(member_dir, proposal),
            RefreshCommand::Approve {
                member_dir,
                proposal,
                note,
            } => refresh_answer(
                member_dir,
                proposal,
                voice_grow::record::Decision::Approved,
                note,
            ),
            RefreshCommand::Reject {
                member_dir,
                proposal,
                note,
            } => refresh_answer(
                member_dir,
                proposal,
                voice_grow::record::Decision::Rejected,
                note,
            ),
        },
        Some(Command::Keep { member_dir, signal }) => keep_answer(member_dir, signal),
        Some(Command::Cases { member_dir }) => cases(member_dir),
        Some(Command::Build {
            member_dir,
            corpus,
            model,
            daily_cap_usd,
            call_cap_usd,
        }) => build(
            member_dir,
            BuildArgs {
                corpus,
                model,
                daily_cap_usd,
                call_cap_usd,
            },
        ),
        Some(Command::Report { member_dir }) => report(member_dir),
        Some(Command::Grants { command }) => grants(command),
        Some(Command::Calendar { command }) => calendar::run(command),
        Some(Command::Ask {
            member_dir,
            question_file,
            capabilities,
        }) => ask::run(member_dir, question_file, capabilities),
        Some(Command::Audit { command }) => audit(command),
        Some(Command::SelfHosted { command }) => self_hosted(command),
        Some(Command::Provider { command }) => provider::run(command),
        Some(Command::OtherPanels { command }) => other_panels::run(command),
        Some(Command::Limit { command }) => match command {
            LimitCommand::Show { member_dir } => limit_show(member_dir),
            LimitCommand::Set {
                member_dir,
                daily_usd,
                step_usd,
            } => limit_set(member_dir, daily_usd, step_usd),
        },
        Some(Command::Spend {
            member_dir,
            daily_cap_usd,
        }) => spend(member_dir, daily_cap_usd),
        None => Ok(()),
    };
    result.map(|()| std::process::ExitCode::SUCCESS)
}

fn open_usage_error(kind: clap::error::ErrorKind, message: &str) -> ! {
    Cli::command()
        .find_subcommand_mut("open")
        .expect("open subcommand")
        .clone()
        .bin_name("voice open")
        .error(kind, message)
        .exit()
}

fn main() -> std::process::ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("voice: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod cap_tests {
    use super::*;

    #[test]
    fn subscription_cap_ignores_daily_flags_and_keeps_the_step() {
        let home = std::env::temp_dir().join(format!("voice-cap-flags-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        {
            let _lock = voice_ingest::private::lock_state(&home, "wren").unwrap();
            voice_agent::ledger::Cap::new(50.0, 5.0)
                .unwrap()
                .save(&home, "wren")
                .unwrap();
        }
        for step in [None, Some(5.0)] {
            let cap = cap_for(&home, "wren", Some(2.0), step, true).unwrap();
            assert_eq!(cap.daily_limit(), None);
            assert_eq!(cap.budget_for(2.0), Ok(Some(5.0)));
        }
        assert!(cap_for(&home, "wren", Some(2.0), Some(5.0), false).is_err());
        assert_eq!(
            cap_for(&home, "wren", Some(2.0), None, false)
                .unwrap()
                .call_limit(),
            Some(2.0)
        );
        std::fs::remove_dir_all(home).unwrap();
    }
}

#[cfg(all(test, target_os = "macos"))]
mod sign_out_tests {
    use super::*;
    use std::fs;
    #[test]
    fn not_installed_sign_out_refuses_a_remaining_login_file() {
        for kind in ["file", "directory", "link", "uncheckable", "missing"] {
            let home = std::env::temp_dir()
                .join(format!("voice-cli-sign-out-{}-{kind}", std::process::id()));
            fs::create_dir(&home).unwrap();
            let store = home.join(".voice-test-claude-console-key");
            fs::write(&store, format!("sk-ant-api03-{}", "a".repeat(40))).unwrap();
            let profile = voice_agent::claude::profile_folder(&home);
            fs::create_dir_all(&profile).unwrap();
            let credentials = profile.join(".credentials.json");
            match kind {
                "file" => fs::write(&credentials, "stale").unwrap(),
                "directory" => fs::create_dir(&credentials).unwrap(),
                "link" => std::os::unix::fs::symlink(home.join("missing"), &credentials).unwrap(),
                "missing" => {}
                _ => {
                    fs::remove_dir(&profile).unwrap();
                    fs::write(&profile, "not a folder").unwrap();
                }
            }
            let result = claude_sign_out_in(&home, None, &[]);
            assert!(!store.exists());
            fs::remove_dir_all(&home).unwrap();
            if kind == "missing" {
                result.unwrap();
            } else {
                assert_eq!(
                    result.unwrap_err().to_string(),
                    voice_agent::text::SIGN_OUT_NOT_INSTALLED_FILE_LEFT,
                    "{kind}"
                );
            }
        }
    }
}

#[cfg(test)]
mod provider_model_tests {
    use super::*;

    #[test]
    fn chosen_command_never_checks_subscription_claude() {
        use std::{fs, os::unix::fs::PermissionsExt, process::Command};
        use voice_agent::claude;

        const CHILD_HOME: &str = "VOICE_TEST_COMMAND_SUBSCRIPTION_HOME";
        if let Some(home) = std::env::var_os(CHILD_HOME) {
            let home = PathBuf::from(home);
            let mut member: Member =
                serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
            member
                .extra
                .insert("provider".into(), serde_json::json!("command"));
            let status = claude::find(std::env::var_os("PATH").as_deref(), &home)
                .unwrap()
                .status(&home)
                .unwrap();
            assert_eq!(status.subscription, claude::SUBSCRIPTION_OFFERED);
            fs::remove_file(home.join("bin/checked")).unwrap();
            assert!(!signed_in_with_subscription(&home, &member));
            assert!(
                !home.join("bin/checked").exists(),
                "command-only spend must never run Claude Code"
            );
            return;
        }

        let home =
            std::env::temp_dir().join(format!("voice-command-subscription-{}", std::process::id()));
        let bin = home.join("bin");
        fs::create_dir_all(&bin).unwrap();
        let program = bin.join("claude");
        fs::write(&program, "#!/bin/sh\nfor arg in \"$@\"; do if [ \"$arg\" = --version ]; then printf '2.1.292 (Claude Code)\\n'; exit 0; fi; done\n: > \"${0%/*}/checked\"\nprintf '%s\\n' '{\"loggedIn\":true,\"authMethod\":\"claude.ai\"}'\n").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let result = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "provider_model_tests::chosen_command_never_checks_subscription_claude",
                "--nocapture",
            ])
            .env(CHILD_HOME, &home)
            .env("PATH", &bin)
            .output()
            .unwrap();
        fs::remove_dir_all(&home).unwrap();
        assert!(
            result.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
    }

    #[test]
    fn model_resolution_keeps_an_explicit_model_and_defaults_to_the_server() {
        let home =
            std::env::temp_dir().join(format!("voice-model-resolution-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let mut member: voice_core::member::Member =
            serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
        member.slug = "wren".into();
        voice_agent::self_hosted::Server::new("http://127.0.0.1:1", "qwen3:8b", false)
            .unwrap()
            .save(&home, &member.slug)
            .unwrap();
        let chosen = voice_agent::chosen::choose_with(&home, &member, &mut || {
            Err(Error::Invalid(voice_agent::text::NOT_INSTALLED.into()))
        })
        .unwrap();
        assert!(!chosen.uses_claude());
        assert_eq!(
            model_or_default(Some("explicit-model".into()), &chosen),
            "explicit-model"
        );
        assert_eq!(model_or_default(None, &chosen), "qwen3:8b");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn claude_spend_keeps_subscription_usage_and_console_fees() {
        let home = std::env::temp_dir().join(format!("voice-claude-spend-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        {
            let session = voice_agent::ledger::Session::open(
                &home,
                "wren",
                voice_agent::ledger::Cap::default(),
            )
            .unwrap();
            for subscription in [false, true] {
                let expected = if subscription {
                    voice_agent::text::usage(session.used_today().unwrap())
                } else {
                    voice_agent::text::spend(
                        session.spent_today().unwrap(),
                        session.cap().daily_usd(),
                    )
                };
                assert_eq!(
                    closing_spend(&session, subscription, ProviderChoice::ClaudeCode).unwrap(),
                    expected
                );
            }
        }
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn own_server_spend_explains_that_there_are_no_fees() {
        let home =
            std::env::temp_dir().join(format!("voice-provider-spend-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        {
            let session = voice_agent::ledger::Session::open(
                &home,
                "wren",
                voice_agent::ledger::Cap::default(),
            )
            .unwrap();
            assert_eq!(
                closing_spend(&session, false, ProviderChoice::SelfHosted).unwrap(),
                "Your model server runs on your own machines, so this step cost nothing in fees."
            );
        }
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn own_command_spend_explains_that_voice_counted_no_fees() {
        let home = std::env::temp_dir().join(format!("voice-command-spend-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        {
            let session = voice_agent::ledger::Session::open(
                &home,
                "wren",
                voice_agent::ledger::Cap::default(),
            )
            .unwrap();
            assert_eq!(
                closing_spend(&session, false, ProviderChoice::Command).unwrap(),
                "Your own command ran this step, so Voice counted no fees for it."
            );
        }
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn refresh_model_help_uses_the_providers_default() {
        let help = Cli::command()
            .find_subcommand_mut("refresh")
            .unwrap()
            .find_subcommand_mut("propose")
            .unwrap()
            .render_long_help()
            .to_string();
        assert!(
            help.contains("Default: the one your assistant's provider uses"),
            "{help}"
        );
        assert!(!help.contains("Claude model"), "{help}");
    }

    #[test]
    fn refresh_propose_without_a_model_leaves_it_to_the_provider() {
        let args = Cli::try_parse_from(["voice", "refresh", "propose", "assistant"]).unwrap();
        let Some(Command::Refresh {
            command: RefreshCommand::Propose { model, .. },
        }) = args.command
        else {
            panic!("expected refresh propose");
        };
        assert_eq!(format!("{model:?}"), "None");
    }
}
