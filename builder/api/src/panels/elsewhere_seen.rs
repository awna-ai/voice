//! What Voice saw, without keeping another app's question, title or seat names.
use crate::dto::OtherPanels;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, OnceLock},
};

type Key = (PathBuf, String);
type Round = (String, u32);

#[derive(Clone)]
pub(crate) enum Reason {
    Off,
    Limit,
    Other(String),
}

#[derive(Default)]
struct Seen {
    answering: bool,
    missed: HashMap<Round, (u64, Reason)>,
    next: u64,
}

fn held() -> MutexGuard<'static, HashMap<Key, Seen>> {
    static SEEN: OnceLock<Mutex<HashMap<Key, Seen>>> = OnceLock::new();
    SEEN.get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

fn key(home: &Path, slug: &str) -> Key {
    (home.to_owned(), slug.to_owned())
}

pub(crate) fn record(home: &Path, slug: &str, room: &str, round: u32, reason: Reason) {
    let mut all = held();
    let seen = all.entry(key(home, slug)).or_default();
    let round = (room.to_owned(), round);
    if seen.missed.len() >= 1000 && !seen.missed.contains_key(&round) {
        return;
    }
    seen.next = seen.next.saturating_add(1);
    seen.missed.insert(round, (seen.next, reason));
}

pub(crate) fn answered(home: &Path, slug: &str, room: &str, round: u32) {
    if let Some(seen) = held().get_mut(&key(home, slug)) {
        seen.missed.remove(&(room.to_owned(), round));
    }
}

pub(crate) fn answering(home: &Path, slug: &str) -> bool {
    held()
        .get(&key(home, slug))
        .is_some_and(|seen| seen.answering)
}

pub(crate) struct Answering(Key);
impl Answering {
    pub(crate) fn start(home: &Path, slug: &str) -> Self {
        let key = key(home, slug);
        held().entry(key.clone()).or_default().answering = true;
        Self(key)
    }
}
impl Drop for Answering {
    fn drop(&mut self) {
        if let Some(seen) = held().get_mut(&self.0) {
            seen.answering = false;
        }
    }
}

pub(super) fn show(home: &Path, slug: &str, shown: &mut OtherPanels) {
    let all = held();
    let Some(seen) = all.get(&key(home, slug)) else {
        return;
    };
    shown.answering = seen.answering;
    let mut newest = None;
    for (when, reason) in seen.missed.values() {
        match reason {
            Reason::Off => shown.asked_while_off += 1,
            Reason::Limit => shown.missed_at_limit += 1,
            Reason::Other(reason) => {
                shown.missed += 1;
                if newest.is_none_or(|last| when > last) {
                    newest = Some(when);
                    shown.last_missed = Some(reason.clone());
                }
            }
        }
    }
}
