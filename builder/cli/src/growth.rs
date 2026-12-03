//! Show and answer a private waiting change from this computer.
use clap::{Subcommand, ValueEnum};
use std::{path::PathBuf, process::ExitCode};
use voice_core::error::Result;
use voice_grow::{
    practice,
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
    /// Answer a practice round and keep your answers as tests.
    Practice {
        /// Your assistant's folder.
        member_dir: PathBuf,
        /// The round's id, as `growth show` prints it.
        round: String,
        /// Your answers in a JSON file in your assistant's private folder, NAME or FOLDER/NAME.
        #[arg(long, value_name = "FILE")]
        answers_file: String,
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
            if let Some(round) = practice::waiting(&store)? {
                let shown = text::waiting_shown;
                println!("{}", text::practice_heading(&shown(&round.drafted)));
                for q in round.questions {
                    println!("Q{} {} ({})", q.n, shown(&q.question), shown(&q.kind));
                    for (i, option) in q.options.iter().enumerate() {
                        let description = if option.description.is_empty() {
                            String::new()
                        } else {
                            format!(": {}", shown(&option.description))
                        };
                        println!(
                            "{}) {}{}",
                            char::from(b'a' + i as u8),
                            shown(&option.label),
                            description
                        );
                    }
                }
                println!(
                    "voice growth practice {} {} --answers-file <FILE>",
                    member_dir.display(),
                    shown(&round.round)
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        GrowthCommand::Practice {
            member_dir,
            round,
            answers_file,
        } => {
            let (member, home) = crate::member_and_home(&member_dir)?;
            let store = Store::open(&home, &member)?;
            let answers = read_answers(&home, &member.slug, &answers_file)?;
            let round = practice::answer(
                &store,
                &round,
                answers.picks,
                answers.words,
                Via::Command,
                &utc_now(),
            )?;
            let answered = round.kept.len() + round.refused.len();
            let sentence = text::practice_kept(
                round.kept.len(),
                round.refused.len(),
                round.questions.len() - answered,
            );
            if round.refused.is_empty() {
                println!("{sentence}");
                Ok(ExitCode::SUCCESS)
            } else {
                eprintln!("{sentence}");
                Ok(ExitCode::FAILURE)
            }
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

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct PracticeAnswers {
    #[serde(default)]
    picks: std::collections::BTreeMap<u8, char>,
    #[serde(default)]
    words: std::collections::BTreeMap<u8, String>,
}
fn read_answers(home: &std::path::Path, slug: &str, argument: &str) -> Result<PracticeAnswers> {
    use voice_core::error::Error;
    use voice_ingest::private::{place, read_private_at_max, validate_json_name};
    let (folder, name) = place(argument)?;
    validate_json_name(name)?;
    let _lock = crate::history_lock_existing(home, slug, || crate::nothing_yet(slug))?;
    let input = read_private_at_max(home, slug, folder, name, 16 * 1024)?;
    let shape = || Error::Invalid(text::PRACTICE_ANSWER_FILE.into());
    let input = std::str::from_utf8(&input).map_err(|_| shape())?;
    if !input.trim_start().starts_with('{') {
        return Err(shape());
    }
    serde_json::from_str(input).map_err(|_| shape())
}
