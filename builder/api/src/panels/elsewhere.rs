//! Each assistant's choice about answering other apps' panels.
use crate::{
    assistants::home,
    dto::{Failure, OtherPanels, OtherPanelsRequest, SlugRequest},
    history::{self, failure},
};
use serde::{Deserialize, Serialize};
use std::path::Path;
use voice_agent::ledger;
use voice_ingest::private::{read_private_optional, write_private};

#[path = "elsewhere_seen.rs"]
mod seen;
pub(crate) use seen::{Answering, Reason, answered, answering, record};

pub(crate) const FILE: &str = "other-panels.json";
pub(crate) const SETTING_PROBLEM: &str =
    "Voice can't read this setting, so it answers nowhere. Choose again to replace it.";
pub(crate) const LEDGER_PROBLEM: &str =
    "Voice can't read what this assistant spent today, so it answers nowhere.";
const NUMBER: &str = "Choose a whole number from 1 to 1,000.";
const SAVE: &str =
    "Voice couldn't save your choice. Check there's space on this computer, then try again.";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    on: bool,
    daily_turns: u32,
}

pub(crate) struct Choice {
    pub on: bool,
    pub daily_turns: u32,
    pub made: bool,
}
impl Default for Choice {
    fn default() -> Self {
        Self {
            on: false,
            daily_turns: 20,
            made: false,
        }
    }
}

pub(crate) fn choice(home: &Path, slug: &str) -> Result<Choice, Failure> {
    let Some(bytes) =
        read_private_optional(home, slug, FILE).map_err(|_| failure(SETTING_PROBLEM))?
    else {
        return Ok(Choice::default());
    };
    let saved: Saved = serde_json::from_slice(&bytes).map_err(|_| failure(SETTING_PROBLEM))?;
    if !(1..=1000).contains(&saved.daily_turns) {
        return Err(failure(SETTING_PROBLEM));
    }
    Ok(Choice {
        on: saved.on,
        daily_turns: saved.daily_turns,
        made: true,
    })
}

pub(crate) fn refused(home: &Path, slug: &str) -> Option<Reason> {
    let Ok(choice) = choice(home, slug) else {
        return Some(Reason::Off);
    };
    if !choice.on {
        return Some(Reason::Off);
    }
    match ledger::step_use(home, slug, voice_panel_runner::turns::GUEST_STEP) {
        Ok(used) if used.today < choice.daily_turns => None,
        Ok(_) => Some(Reason::Limit),
        Err(_) => Some(Reason::Other(LEDGER_PROBLEM.into())),
    }
}

pub fn other_panels_in(home: &Path, request: SlugRequest) -> Result<OtherPanels, Failure> {
    history::readable(home, &request.slug)?;
    let (choice, mut problem) = match choice(home, &request.slug) {
        Ok(choice) => (choice, None),
        Err(error) => (Choice::default(), Some(error.message)),
    };
    let used = ledger::step_use(home, &request.slug, voice_panel_runner::turns::GUEST_STEP);
    let (turns_today, last_day) = match used {
        Ok(used) => (used.today, used.last_day),
        Err(_) => {
            problem.get_or_insert_with(|| LEDGER_PROBLEM.into());
            (0, None)
        }
    };
    let mut shown = OtherPanels {
        on: choice.on,
        daily_turns: choice.daily_turns,
        chosen: choice.made,
        answering: false,
        turns_today,
        last_day,
        asked_while_off: 0,
        missed_at_limit: 0,
        missed: 0,
        last_missed: None,
        problem,
    };
    seen::show(home, &request.slug, &mut shown);
    Ok(shown)
}

pub fn set_other_panels_in(
    home: &Path,
    request: OtherPanelsRequest,
) -> Result<OtherPanels, Failure> {
    history::readable(home, &request.slug)?;
    if !(1..=1000).contains(&request.daily_turns) {
        return Err(failure(NUMBER));
    }
    let saved = Saved {
        on: request.on,
        daily_turns: request.daily_turns,
    };
    let bytes = serde_json::to_vec(&saved).map_err(|_| failure(SAVE))?;
    // A turn holds the state lock; turning it off must still take effect during that turn.
    write_private(home, &request.slug, FILE, &bytes).map_err(|_| failure(SAVE))?;
    other_panels_in(home, SlugRequest { slug: request.slug })
}

pub fn other_panels(request: SlugRequest) -> Result<OtherPanels, Failure> {
    other_panels_in(&home(history::FIND)?, request)
}

pub fn set_other_panels(request: OtherPanelsRequest) -> Result<OtherPanels, Failure> {
    set_other_panels_in(&home(history::FIND)?, request)
}
