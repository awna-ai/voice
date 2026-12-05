//! Practice rounds at the app boundary; only the person supplies answers.
use crate::{
    assistants::home,
    dto::*,
    history::{FIND, failure, readable},
    review::GROWTH_DAMAGED,
    waiting::ANSWER_SAVE,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use voice_core::error::Error;
use voice_grow::{
    practice,
    store::{self, Store},
    text,
    waiting::Via,
};
type Result<T> = std::result::Result<T, Failure>;

pub fn practice_round_in(home: &Path, request: SlugRequest) -> Result<PracticeRoundView> {
    let member = readable(home, &request.slug)?;
    let store = Store::open(home, &member).map_err(|_| failure(GROWTH_DAMAGED))?;
    let mut view = PracticeRoundView {
        round: None,
        refused: None,
    };
    match practice::waiting(&store) {
        Ok(None) => {}
        Ok(Some(round)) => {
            view.round = Some(PracticeRound {
                id: round.round,
                drafted: round.drafted.chars().take(10).collect(),
                questions: round
                    .questions
                    .into_iter()
                    .map(|q| PracticeQuestion {
                        n: q.n,
                        kind: q.kind,
                        question: q.question,
                        options: q
                            .options
                            .into_iter()
                            .enumerate()
                            .map(|(i, o)| PracticeOption {
                                letter: char::from(b'a' + i as u8).to_string(),
                                label: o.label,
                                description: o.description,
                            })
                            .collect(),
                    })
                    .collect(),
            })
        }
        Err(Error::Invalid(message)) => view.refused = Some(message),
        Err(_) => return Err(failure(GROWTH_DAMAGED)),
    }
    Ok(view)
}

pub fn answer_practice_round_in(
    home: &Path,
    request: PracticeAnswerRequest,
) -> Result<PracticeAnswered> {
    let member = readable(home, &request.slug)?;
    let store = Store::open(home, &member).map_err(|_| failure(GROWTH_DAMAGED))?;
    let mut seen = BTreeSet::new();
    if request.picks.len() > 5
        || request.words.len() > 5
        || !request
            .picks
            .iter()
            .map(|p| p.n)
            .chain(request.words.iter().map(|w| w.n))
            .all(|n| seen.insert(n))
        || request
            .picks
            .iter()
            .any(|p| p.letter.len() != 1 || !p.letter.as_bytes()[0].is_ascii_lowercase())
    {
        return Err(failure(&text::practice_refused(text::PRACTICE_ANSWERS)));
    }
    let picks: BTreeMap<_, _> = request
        .picks
        .into_iter()
        .map(|p| (p.n, char::from(p.letter.as_bytes()[0])))
        .collect();
    let words = request.words.into_iter().map(|w| (w.n, w.text)).collect();
    // answer owns Store's state lock; never hold history::locked across this call.
    match practice::answer(
        &store,
        &request.round,
        picks,
        words,
        Via::Voice,
        &store::utc_now(),
    ) {
        Ok(round) => {
            let kept = round.kept.len();
            let refused = round.refused.len();
            let unanswered = round.questions.len() - kept - refused;
            Ok(PracticeAnswered {
                kept: kept as u32,
                refused: refused as u32,
                unanswered: unanswered as u32,
                line: text::practice_kept(kept, refused, unanswered),
            })
        }
        Err(Error::Invalid(message)) => Err(failure(&message)),
        Err(_) => Err(failure(ANSWER_SAVE)),
    }
}

pub fn practice_round(request: SlugRequest) -> Result<PracticeRoundView> {
    practice_round_in(&home(FIND)?, request)
}
pub fn answer_practice_round(request: PracticeAnswerRequest) -> Result<PracticeAnswered> {
    answer_practice_round_in(&home(FIND)?, request)
}
