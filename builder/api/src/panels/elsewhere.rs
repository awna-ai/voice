//! Compile-only seams for VF83's red tests. No choice is read or saved yet.
use crate::{
    assistants::home,
    dto::{Failure, OtherPanels, OtherPanelsRequest, SlugRequest},
};
use std::path::Path;

pub fn other_panels_in(_home: &Path, _request: SlugRequest) -> Result<OtherPanels, Failure> {
    Ok(OtherPanels {
        on: false,
        daily_turns: 20,
        chosen: false,
        answering: false,
        turns_today: 0,
        last_day: None,
        asked_while_off: 0,
        missed_at_limit: 0,
        missed: 0,
        last_missed: None,
        problem: None,
    })
}

pub fn set_other_panels_in(
    home: &Path,
    request: OtherPanelsRequest,
) -> Result<OtherPanels, Failure> {
    other_panels_in(home, SlugRequest { slug: request.slug })
}

pub fn other_panels(request: SlugRequest) -> Result<OtherPanels, Failure> {
    other_panels_in(&home(crate::history::FIND)?, request)
}

pub fn set_other_panels(request: OtherPanelsRequest) -> Result<OtherPanels, Failure> {
    set_other_panels_in(&home(crate::history::FIND)?, request)
}
