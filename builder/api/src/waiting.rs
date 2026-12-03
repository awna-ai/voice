//! The private waiting question at the app boundary.
use crate::{
    assistants::home,
    dto::*,
    history::{FIND, failure, readable},
    review::{self, GROWTH_DAMAGED},
};
use std::path::Path;
use voice_core::{assistants, error::Error};
use voice_grow::{
    record::Decision,
    refresh,
    store::{self, Store},
    text,
    waiting::{self, Choice, ClosedAs, Outcome, Via},
};
type Result<T> = std::result::Result<T, Failure>;
const CHANGE_UNREADABLE: &str =
    "Voice couldn't read the change that's waiting. Use the voice command to see what's wrong.";
const ANSWER_SAVE: &str = "Voice couldn't save your answer. Try again.";

pub fn waiting_change_in(home: &Path, request: SlugRequest) -> Result<WaitingChangeView> {
    let member = readable(home, &request.slug)?;
    let dir = assistants::assistant_dir(home, &request.slug).map_err(|_| failure(FIND))?;
    let store = Store::open(home, &member).map_err(|_| failure(GROWTH_DAMAGED))?;
    let mut view = WaitingChangeView {
        change: None,
        closed: None,
        refused: None,
    };
    // show takes Store's state lock itself, the same lock used by history::locked.
    let (outcome, file) = match waiting::show(&store, &dir, &store::utc_now()) {
        Ok(value) => value,
        Err(Error::Invalid(message)) if message == text::NOT_BUILT => return Ok(view),
        Err(_) => return Err(failure(GROWTH_DAMAGED)),
    };
    if let Outcome::Waits { reason } = outcome {
        view.refused = Some(reason);
    } else if let Some(file) = file {
        if let Some(closed) = file.closed {
            view.closed = Some(WaitingClosed {
                id: file.change,
                decision: match closed.r#as {
                    ClosedAs::Approved => WaitingDecision::Approved,
                    ClosedAs::Declined => WaitingDecision::Declined,
                    ClosedAs::Superseded => WaitingDecision::Superseded,
                },
                elsewhere: !file.answers.last().is_some_and(|a| a.via == Via::Voice),
            });
        } else {
            match refresh::waiting(&store, &dir) {
                Ok(Some((p, false))) if p.id == file.change => {
                    view.change = Some(review::change(p, false));
                }
                Ok(_) => view.refused = Some(CHANGE_UNREADABLE.into()),
                Err(Error::Invalid(message)) if message == text::NOT_BUILT => return Ok(view),
                Err(_) => return Err(failure(GROWTH_DAMAGED)),
            }
        }
    }
    Ok(view)
}

pub fn answer_waiting_change_in(
    home: &Path,
    request: WaitingAnswerRequest,
) -> Result<WaitingChangeView> {
    let member = readable(home, &request.slug)?;
    let dir = assistants::assistant_dir(home, &request.slug).map_err(|_| failure(FIND))?;
    let store = Store::open(home, &member).map_err(|_| failure(ANSWER_SAVE))?;
    // answer owns the state lock too; never hold history::locked across this call.
    match waiting::answer(
        &store,
        &dir,
        &request.id,
        if request.approve {
            Choice::Approve
        } else {
            Choice::Decline
        },
        Via::Voice,
        None,
        &store::utc_now(),
    ) {
        Ok(Outcome::Settled { change, decision }) => Ok(WaitingChangeView {
            change: None,
            closed: Some(WaitingClosed {
                id: change,
                decision: match decision {
                    Decision::Approved => WaitingDecision::Approved,
                    Decision::Rejected => WaitingDecision::Declined,
                },
                elsewhere: false,
            }),
            refused: None,
        }),
        Ok(Outcome::Superseded { change }) => Ok(WaitingChangeView {
            change: None,
            closed: Some(WaitingClosed {
                id: change,
                decision: WaitingDecision::Superseded,
                elsewhere: false,
            }),
            refused: None,
        }),
        Ok(outcome) => Err(failure(&text::waiting_outcome(&outcome, &dir))),
        Err(Error::Invalid(message)) => Err(failure(&message)),
        Err(_) => Err(failure(ANSWER_SAVE)),
    }
}

pub fn waiting_change(request: SlugRequest) -> Result<WaitingChangeView> {
    waiting_change_in(&home(FIND)?, request)
}
pub fn answer_waiting_change(request: WaitingAnswerRequest) -> Result<WaitingChangeView> {
    answer_waiting_change_in(&home(FIND)?, request)
}
