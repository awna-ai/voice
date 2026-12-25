use clap::{Subcommand, ValueEnum};
use std::path::PathBuf;
use voice_api::{
    dto::{OtherPanels, OtherPanelsRequest, SlugRequest},
    other_panels_in, set_other_panels_in,
};
use voice_core::error::{Error, Result};

#[derive(Subcommand)]
pub enum OtherPanelsCommand {
    /// Show the switch, daily limit and turns used today
    Show { member_dir: PathBuf },
    /// Turn answers on or off, keeping the saved daily limit unless given
    Set {
        member_dir: PathBuf,
        #[arg(value_enum)]
        choice: Choice,
        #[arg(long)]
        daily_turns: Option<u32>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Choice {
    On,
    Off,
}

pub fn run(command: OtherPanelsCommand) -> Result<()> {
    let member_dir = match &command {
        OtherPanelsCommand::Show { member_dir } | OtherPanelsCommand::Set { member_dir, .. } => {
            member_dir
        }
    };
    let (member, home) = super::member_and_home(member_dir)?;
    let shown = other_panels_in(
        &home,
        SlugRequest {
            slug: member.slug.clone(),
        },
    )
    .map_err(|error| Error::Invalid(error.message))?;
    let shown = match command {
        OtherPanelsCommand::Show { .. } => shown,
        OtherPanelsCommand::Set {
            choice,
            daily_turns,
            ..
        } => set_other_panels_in(
            &home,
            OtherPanelsRequest {
                slug: member.slug,
                on: matches!(choice, Choice::On),
                daily_turns: daily_turns.unwrap_or(shown.daily_turns),
            },
        )
        .map_err(|error| Error::Invalid(error.message))?,
    };
    print_setting(&shown);
    Ok(())
}

fn print_setting(shown: &OtherPanels) {
    let on = if shown.on { "on" } else { "off" };
    println!("Answer in other apps' panels: {on}.");
    if shown.problem.is_none() {
        println!(
            "{} of {} turns used today.",
            shown.turns_today, shown.daily_turns
        );
        if shown.turns_today == 0
            && let Some(day) = &shown.last_day
        {
            println!("Last turn: {day}.");
        }
    }
    if let Some(problem) = &shown.problem {
        eprintln!("{problem}");
    }
}
