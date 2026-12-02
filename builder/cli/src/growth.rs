//! Show and answer a private waiting change from this computer.
use clap::{Subcommand, ValueEnum};
use std::{path::PathBuf, process::ExitCode};
use voice_core::error::Result;
use voice_grow::{
    store::{Store, utc_now},
    text,
    waiting::{self, Outcome, Via},
};

#[derive(Subcommand)]
pub(crate) enum GrowthCommand {
    /// Pause weekly learning on this computer.
    Pause,
    /// Turn weekly learning back on for this computer.
    Resume,
    /// Show the change waiting for your answer.
    Show {
        /// Your assistant's folder.
        member_dir: PathBuf,
    },
    /// Answer a waiting change; an approved change still has to be tested.
    Answer {
        /// Your assistant's folder.
        member_dir: PathBuf,
        /// The change's id, as `growth show` prints it.
        #[arg(value_name = "CHANGE")]
        change: String,
        /// Whether to approve or decline the change.
        choice: Choice,
        /// Your words to keep with your answer: a JSON file in your assistant's private folder, NAME or FOLDER/NAME, holding {"note": "..."}.
        #[arg(long, value_name = "FILE")]
        note_file: Option<String>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Choice {
    Approve,
    Decline,
}

pub(crate) fn run(command: GrowthCommand) -> Result<ExitCode> {
    match command {
        GrowthCommand::Pause | GrowthCommand::Resume => {
            let (result, sentence) = if matches!(command, GrowthCommand::Pause) {
                (
                    voice_api::weekly::pause(),
                    "Weekly learning is paused on this computer. Voice won't draft changes here until you run voice growth resume.",
                )
            } else {
                (
                    voice_api::weekly::resume(),
                    "Weekly learning is on again on this computer. Voice drafts at most one change a week for each assistant whose settings name this computer.",
                )
            };
            match result {
                Ok(()) => {
                    println!("{sentence}");
                    Ok(ExitCode::SUCCESS)
                }
                Err(error) => {
                    eprintln!("{}", error.message);
                    Ok(ExitCode::FAILURE)
                }
            }
        }
        GrowthCommand::Show { member_dir } => {
            let (member, home) = crate::member_and_home(&member_dir)?;
            let store = Store::open(&home, &member)?;
            let (outcome, file) = waiting::show(&store, &member_dir, &utc_now())?;
            println!("{}", text::waiting_outcome(&outcome, &member_dir));
            if let Some(file) = file.filter(|f| f.closed.is_none()) {
                // The file is outside input: never print a control or format character from it.
                let shown = text::waiting_shown;
                println!(
                    "{}",
                    text::refresh_heading(&shown(&file.drafted), &shown(&file.change))
                );
                println!("{}", shown(&file.summary));
                println!("{}", shown(&file.proposal.to_string_lossy()));
                for choice in ["approve", "decline"] {
                    println!(
                        "voice growth answer {} {} {choice}",
                        member_dir.display(),
                        shown(&file.change)
                    );
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        GrowthCommand::Answer {
            member_dir,
            change,
            choice,
            note_file,
        } => {
            let (member, home) = crate::member_and_home(&member_dir)?;
            let store = Store::open(&home, &member)?;
            let note = if let Some(argument) = note_file {
                let (_lock, note) = crate::read_answer_note(&home, &member.slug, &argument)?;
                Some(note)
            } else {
                None
            };
            let choice = match choice {
                Choice::Approve => waiting::Choice::Approve,
                Choice::Decline => waiting::Choice::Decline,
            };
            let outcome = waiting::answer(
                &store,
                &member_dir,
                &change,
                choice,
                Via::Command,
                note.as_deref(),
                &utc_now(),
            )?;
            let sentence = text::waiting_outcome(&outcome, &member_dir);
            match outcome {
                Outcome::Settled { .. } => {
                    println!("{sentence}");
                    Ok(ExitCode::SUCCESS)
                }
                Outcome::Superseded { .. } => {
                    eprintln!("{sentence}");
                    Ok(ExitCode::from(3))
                }
                _ => {
                    eprintln!("{sentence}");
                    Ok(ExitCode::FAILURE)
                }
            }
        }
    }
}
