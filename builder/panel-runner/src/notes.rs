//! What Voice keeps of a panel's rounds because Radio has no place for it.
use crate::turns::TurnUsage;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const FILE: &str = "notes.jsonl";

/// `part` counts the panel's deliberations from 0 and `round` is Radio's own, from 1.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub(crate) enum Note {
    /// One answer. Its text is Radio's, unless Radio could read no block in it.
    Post {
        part: usize,
        round: u32,
        seat: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        withheld: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unread: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        /// The newest message in Radio when this seat's brief was made, once Radio took its answer.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seen: Option<u64>,
        usage: Option<TurnUsage>,
        at: String,
    },
    Steer {
        part: usize,
        round: u32,
        text: String,
        at: String,
    },
    Round {
        part: usize,
        round: u32,
        duration_s: f64,
        elapsed_s: f64,
    },
}

/// Why a seat's post was kept from the others, and in which round.
pub type Withheld = BTreeMap<String, (u32, Vec<String>)>;

/// What the next briefs say that Radio doesn't know.
#[derive(Default)]
pub(crate) struct Told {
    pub steers: Vec<String>,
    pub withheld: Withheld,
    pub unread: BTreeMap<String, String>,
}

/// The notes a brief after `done` rounds shows: that round's, and any earlier try at the next one.
pub(crate) fn told(notes: &[Note], part: usize, done: u32) -> Told {
    let next = done.saturating_add(1);
    let mut told = Told::default();
    for note in notes {
        match note {
            Note::Post {
                part: at,
                round,
                seat,
                withheld,
                unread,
                ..
            } if *at == part && (*round == done || *round == next) => {
                if withheld.is_empty() {
                    told.withheld.remove(seat);
                } else {
                    told.withheld
                        .insert(seat.clone(), (*round, withheld.clone()));
                }
                if *round == done {
                    match unread {
                        Some(text) => told.unread.insert(seat.clone(), text.clone()),
                        None => told.unread.remove(seat),
                    };
                }
            }
            Note::Steer {
                part: at,
                round,
                text,
                ..
            } if *at == part && *round == next => told.steers.push(text.clone()),
            _ => {}
        }
    }
    told
}

/// The newest message this seat's last turn could take in; 0 before its first. Not the turn's own
/// number: a message may arrive while the seat is answering.
pub(crate) fn seen(notes: &[Note], part: usize, seat: &str) -> u64 {
    notes
        .iter()
        .rev()
        .find_map(|note| match note {
            Note::Post {
                part: at,
                seat: from,
                seen,
                ..
            } if *at == part && from == seat => *seen,
            _ => None,
        })
        .unwrap_or(0)
}

/// Seconds spent on this deliberation's finished rounds, pauses left out.
pub(crate) fn elapsed(notes: &[Note], part: usize) -> f64 {
    notes
        .iter()
        .rev()
        .find_map(|note| match note {
            Note::Round {
                part: at,
                elapsed_s,
                ..
            } if *at == part => Some(*elapsed_s),
            _ => None,
        })
        .unwrap_or(0.0)
}

pub(crate) fn durations(notes: &[Note], part: usize) -> Vec<f64> {
    notes
        .iter()
        .filter_map(|note| match note {
            Note::Round {
                part: at,
                duration_s,
                ..
            } if *at == part => Some(*duration_s),
            _ => None,
        })
        .collect()
}

/// Withheld categories and failed seats of one round, by its newest try.
pub(crate) fn of_round(
    notes: &[Note],
    part: usize,
    round: u32,
) -> (BTreeMap<String, Vec<String>>, Vec<String>) {
    let mut posts = BTreeMap::new();
    for note in notes {
        if let Note::Post {
            part: at,
            round: counted,
            seat,
            withheld,
            error,
            ..
        } = note
            && (*at, *counted) == (part, round)
        {
            posts.insert(seat.clone(), (withheld.clone(), error.is_some()));
        }
    }
    let failed = posts
        .iter()
        .filter(|(_, (_, failed))| *failed)
        .map(|(seat, _)| seat.clone())
        .collect();
    let withheld = posts
        .into_iter()
        .filter(|(_, (withheld, _))| !withheld.is_empty())
        .map(|(seat, (withheld, _))| (seat, withheld))
        .collect();
    (withheld, failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_that_did_not_count_leaves_what_the_one_before_it_took_in() {
        let post = |round, seen| Note::Post {
            part: 0,
            round,
            seat: "pebble".into(),
            withheld: Vec::new(),
            unread: None,
            error: None,
            seen,
            usage: None,
            at: String::new(),
        };
        assert_eq!(seen(&[post(1, Some(4)), post(2, None)], 0, "pebble"), 4);
    }

    #[test]
    fn a_seat_whose_second_try_was_shared_is_not_told_its_first_was_withheld() {
        let post = |seat: &str, withheld: &[&str]| Note::Post {
            part: 0,
            round: 1,
            seat: seat.into(),
            withheld: withheld.iter().map(|word| (*word).into()).collect(),
            unread: None,
            error: None,
            seen: None,
            usage: None,
            at: String::new(),
        };
        let mut notes = vec![post("pebble", &["email"]), post("quill", &["path"])];
        assert_eq!(told(&notes, 0, 0).withheld.len(), 2);
        notes.extend([post("pebble", &[]), post("quill", &["email"])]);
        let withheld = told(&notes, 0, 1).withheld;
        assert_eq!(
            withheld,
            BTreeMap::from([("quill".into(), (1, vec!["email".into()]))])
        );
    }
}
