//! The seats other apps give Voice's assistants, answered while Voice runs, with or without its window.
//! Radio has no push, so Voice looks for them.
use super::{consented, rooms::RadioRooms, runner, text};
use crate::radio::{AskError, Radio, seat};
use runner::{
    ClaudeTurns,
    guest::{self, Memory, Missed},
    rooms::outcome,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::Once,
    time::Duration,
};

const EVERY: Duration = Duration::from_secs(5);
/// How many assistants may answer at once.
const AT_ONCE: usize = 6;

/// What Voice remembers between looks.
#[derive(Default)]
pub struct Watch {
    /// The assistants Radio was last told of.
    told: Vec<String>,
    /// Rooms that will never have a turn for these assistants.
    passed: HashSet<String>,
    /// Rooms left alone because a damaged panel may own them. Said once each.
    doubted: HashSet<String>,
    seats: HashMap<(String, String), Memory>,
}

/// A turn an assistant can take now.
struct Due {
    slug: String,
    room: String,
    title: String,
    round: u32,
}

impl Watch {
    pub fn new() -> Self {
        Self::default()
    }

    /// Looks once, and returns when every turn it found has been taken or missed.
    pub fn look(
        &mut self,
        home: &Path,
        path: Option<&OsStr>,
        fallbacks: &[PathBuf],
    ) -> Result<(), String> {
        let due = self.due(home).inspect_err(|_| {
            // Radio may come back without Voice's list, after it was removed and installed again.
            self.told.clear();
        })?;
        for group in due.chunks(AT_ONCE) {
            let answered: Vec<_> = std::thread::scope(|scope| {
                let asked: Vec<_> = group
                    .iter()
                    .map(|due| {
                        let key = (due.room.clone(), due.slug.clone());
                        let memory = self.seats.get(&key).cloned().unwrap_or_default();
                        let mut before = memory.clone();
                        before.try_round(due.round);
                        let turn = scope.spawn(move || answer(home, path, fallbacks, due, memory));
                        (key, before, turn)
                    })
                    .collect();
                asked
                    .into_iter()
                    .filter_map(|(key, before, turn)| {
                        Some((key, turn.join().unwrap_or(Some(before))?))
                    })
                    .collect()
            });
            self.seats.extend(answered);
        }
        Ok(())
    }

    // An assistant answers in one room at a time; the one with the fewest rounds goes first.
    fn due(&mut self, home: &Path) -> Result<Vec<Due>, String> {
        let listed = voice_core::assistants::list(home).map_err(|_| crate::assistants::FIND)?;
        let slugs: Vec<_> = listed.into_iter().map(|one| one.member.slug).collect();
        if slugs.is_empty() {
            return Ok(Vec::new());
        }
        let radio = Radio::for_home(home);
        if self.told != slugs {
            radio.hello().map_err(|error| error.to_string())?;
            let all = slugs.iter().map(String::as_str);
            radio.register_assistants(all).map_err(sentence)?;
            self.told = slugs;
            self.passed.clear();
        }
        let rooms = radio.rooms().map_err(sentence)?;
        let ids: BTreeSet<_> = rooms.iter().map(|room| room.id.as_str()).collect();
        self.passed.retain(|id| ids.contains(id.as_str()));
        self.seats.retain(|(id, _), _| ids.contains(id.as_str()));
        let mut own = None;
        let mut due: BTreeMap<String, Due> = BTreeMap::new();
        for room in rooms {
            if self.passed.contains(&room.id) {
                continue;
            }
            let view = match radio.deliberation_state(&room.id) {
                Ok(view) => view,
                Err(AskError::Refused(phrase)) => {
                    if phrase == NOT_ONE {
                        self.passed.insert(room.id);
                    }
                    continue;
                }
                Err(error) => return Err(sentence(error)),
            };
            let ours: Vec<_> = self
                .told
                .iter()
                .filter(|slug| view.seats.contains(&seat(slug)))
                .collect();
            if ours.is_empty() || outcome(&view).is_some() {
                self.passed.insert(room.id);
                continue;
            }
            if own.is_none() {
                own = Some(runner::own_rooms(home)?);
            }
            if own.as_ref().is_some_and(|own| own.names(&room.id)) {
                self.passed.insert(room.id);
                continue;
            }
            if own.as_ref().is_some_and(|own| own.may_hold(&room.id)) {
                if self.doubted.insert(room.id) {
                    eprintln!("{}", text::GUEST_DOUBTED);
                }
                continue;
            }
            let round = view.round + 1;
            for slug in ours {
                let tried = |memory: &Memory| memory.has_tried(round);
                if view.posted.contains(&seat(slug))
                    || self
                        .seats
                        .get(&(room.id.clone(), slug.clone()))
                        .is_some_and(tried)
                    || due.get(slug).is_some_and(|first| first.round <= round)
                {
                    continue;
                }
                let turn = Due {
                    slug: slug.clone(),
                    room: room.id.clone(),
                    title: room.title.clone(),
                    round,
                };
                due.insert(slug.clone(), turn);
            }
        }
        Ok(due.into_values().collect())
    }
}

/// `NOT_ONE` in Radio's `deliberation.rs`.
const NOT_ONE: &str = "not a deliberation";

fn sentence(error: AskError) -> String {
    error.sentence().to_string()
}

// None when the assistant is busy elsewhere in Voice, so the next look asks again.
fn answer(
    home: &Path,
    path: Option<&OsStr>,
    fallbacks: &[PathBuf],
    due: &Due,
    mut memory: Memory,
) -> Option<Memory> {
    let taken = match ready(home, path, fallbacks, due) {
        Err(Missed::Turn(reason)) if reason.ends_with(text::ASSISTANT_BUSY) => return None,
        Err(missed) => Err(missed),
        Ok(None) => Ok(()),
        Ok(Some((turns, seat))) => guest::take_turn(
            home,
            &RadioRooms::new(home),
            &turns,
            &seat,
            &due.room,
            &due.title,
            &mut memory,
            &|| true,
        ),
    };
    if let Err(Missed::Unread(_)) = taken {
        memory.count_unread(due.round);
    } else {
        memory.try_round(due.round);
    }
    if let Err(Missed::Unread(reason) | Missed::Turn(reason)) = taken {
        eprintln!("{}", text::guest_missed(&due.slug, &reason));
    }
    Some(memory)
}

// The assistant and its model, both held; none when the room turns out to be Voice's own.
fn ready(
    home: &Path,
    path: Option<&OsStr>,
    fallbacks: &[PathBuf],
    due: &Due,
) -> Result<Option<(ClaudeTurns, runner::seats::Seat)>, Missed> {
    // Permission first: without it Claude Code isn't even looked for.
    drop(runner::seats::load_one(home, &due.slug, &consented, false)?);
    let turns = ClaudeTurns::new(home, path, fallbacks, std::slice::from_ref(&due.slug))?;
    let seat = runner::seats::load_one(home, &due.slug, &consented, true)?;
    // A run of Voice's own holds its assistants until it has written down which rooms are its own.
    let own = runner::own_rooms(home).map_err(Missed::Unread)?;
    Ok((!own.may_hold(&due.room)).then_some((turns, seat)))
}

/// Answers other apps' panels for as long as Voice runs.
pub fn start_on_launch() {
    static START: Once = Once::new();
    START.call_once(|| {
        let started = std::thread::Builder::new()
            .name("panel-seats".into())
            .spawn(|| {
                let mut watch = Watch::new();
                let mut last = None;
                loop {
                    let look = std::panic::AssertUnwindSafe(|| {
                        let home = crate::assistants::home(text::READ_FAILED)
                            .map_err(|error| error.message)?;
                        let path = std::env::var_os("PATH");
                        let fallbacks = voice_agent::claude::fallbacks(&home);
                        watch.look(&home, path.as_deref(), &fallbacks)
                    });
                    let failed = std::panic::catch_unwind(look)
                        .unwrap_or_else(|_| Err(text::FAILED.into()))
                        .err();
                    // Said once, not every look: Radio may be down for hours.
                    if let Some(reason) = failed.as_ref().filter(|_| failed != last) {
                        eprintln!("Voice can't look for other apps' panels. {reason}");
                    }
                    last = failed;
                    std::thread::sleep(EVERY);
                }
            });
        if started.is_err() {
            eprintln!(
                "Voice couldn't start answering other apps' panels. Close it and open it again."
            );
        }
    });
}
