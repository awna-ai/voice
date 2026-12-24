//! What Voice keeps of a panel's rounds because Radio has no place for it.
use crate::{interjections::Place, turns::TurnUsage};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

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
        /// The newest message in each room the panel ran in before, oldest first, when this seat's brief
        /// was made: the person may still post there.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        seen_before: Vec<u64>,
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
    /// A post of the person that a brief left out, kept so they are told of it once.
    LeftOut {
        /// The room the post is in, and its number there.
        part: usize,
        seq: u64,
        /// The kinds of private detail in it; none when it didn't fit.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        kinds: Vec<String>,
        at: String,
    },
}

/// The person's posts that briefs left out, never with a detail itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PostsLeftOut {
    /// How many had a private detail, and the kinds of it among them.
    pub private: usize,
    pub kinds: BTreeSet<String>,
    /// How many didn't fit beside newer ones.
    pub earlier: usize,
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

/// The newest message this seat's turns could take in, for each of the panel's `rooms`; 0 where none
/// did. Not a turn's own number: a message may arrive while the seat is answering.
pub(crate) fn seen(notes: &[Note], seat: &str, rooms: usize) -> Vec<u64> {
    let mut newest = vec![0; rooms];
    for note in notes {
        if let Note::Post {
            part,
            seat: from,
            seen: Some(seen),
            seen_before,
            ..
        } = note
            && from == seat
        {
            let before = seen_before.iter().take(*part).copied().enumerate();
            for (room, seen) in before.chain([(*part, *seen)]) {
                if let Some(newest) = newest.get_mut(room) {
                    *newest = seen;
                }
            }
        }
    }
    newest
}

/// Whether the person has been told that this post was left out.
pub(crate) fn is_told(notes: &[Note], place: Place) -> bool {
    notes
        .iter()
        .any(|note| matches!(note, Note::LeftOut { part, seq, .. } if (*part, *seq) == place))
}

/// The posts of the person these notes say were left out, if any.
pub(crate) fn left_out(notes: &[Note]) -> Option<PostsLeftOut> {
    let mut posts = PostsLeftOut::default();
    for note in notes {
        match note {
            Note::LeftOut { kinds, .. } if kinds.is_empty() => posts.earlier += 1,
            Note::LeftOut { kinds, .. } => {
                posts.private += 1;
                posts.kinds.extend(kinds.iter().cloned());
            }
            _ => {}
        }
    }
    (posts != PostsLeftOut::default()).then_some(posts)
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
            seen_before: Vec::new(),
            usage: None,
            at: String::new(),
        };
        let notes = [post(1, Some(4)), post(2, None)];
        assert_eq!(seen(&notes, "pebble", 2), [4, 0]);
        assert_eq!(seen(&notes, "quill", 2), [0, 0]);
    }

    #[test]
    fn a_damaged_note_names_no_room_but_the_panels_own() {
        let post = |part, seen_before: &[u64]| Note::Post {
            part,
            round: 1,
            seat: "pebble".into(),
            withheld: Vec::new(),
            unread: None,
            error: None,
            seen: Some(4),
            seen_before: seen_before.to_vec(),
            usage: None,
            at: String::new(),
        };
        assert_eq!(seen(&[post(0, &[9, 9])], "pebble", 2), [4, 0]);
        assert_eq!(seen(&[post(9, &[7, 7, 7])], "pebble", 2), [7, 7]);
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
            seen_before: Vec::new(),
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
