//! Read panels back without running them.
use crate::{
    notes::{self, Note},
    old,
    post::plain,
    room::Room,
    rooms::{RoomError, Rooms, check_seats, outcome},
    run::{Convened, asked, new_state},
    text,
};
use radio_client::{DeliberationAnswer, DeliberationResult};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

/// Where a panel stands.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Status {
    pub status: String,
    pub round: u32,
    pub outcome: Option<String>,
    pub updated_at: String,
}

/// A panel in the newest-first list.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Summary {
    pub id: String,
    pub question: String,
    /// A panel from before Radio, which can only be read.
    pub read_only: bool,
    #[serde(flatten)]
    pub status: Status,
}

/// A finished round, with its withheld categories and failed assistants.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoundDetail {
    pub round: u32,
    pub d: f64,
    pub withheld: BTreeMap<String, Vec<String>>,
    pub failed: Vec<String>,
}

/// Read-only detail for the panel screen.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Detail {
    pub summary: Summary,
    pub convene: Convened,
    pub rounds: Vec<RoundDetail>,
    /// What the person is told of their posts no brief held.
    pub left_out: Option<String>,
    pub asked: bool,
    pub result: Option<serde_json::Value>,
    pub markdown: Option<String>,
}

/// Where a panel stands, without taking its run lock.
pub fn status(home: &Path, id: &str, rooms: &dyn Rooms) -> Result<Status, String> {
    let room = Room::open(home, id, false)?;
    let metadata = room.metadata()?;
    status_of(&room, &metadata, rooms)?.map_err(RoomError::sentence)
}

// The outer error is the folder's, the inner one Radio's.
fn status_of(
    room: &Room,
    metadata: &Convened,
    rooms: &dyn Rooms,
) -> Result<Result<Status, RoomError>, String> {
    if metadata.rooms.is_empty() {
        return old::status(room, metadata).map(Ok);
    }
    let kept = room.kept()?;
    let state = new_state(&metadata.input)?;
    let mut round: u32 = 0;
    let mut ended = None;
    for id in &metadata.rooms {
        let view = match rooms.state(id) {
            Ok(view) => view,
            Err(error) => return Ok(Err(error)),
        };
        check_seats(&view, &state)?;
        round = round.saturating_add(view.round);
        ended = outcome(&view).map(plain);
    }
    Ok(Ok(Status {
        status: if ended.is_some() {
            "closed".into()
        } else {
            kept.status
        },
        round,
        outcome: ended,
        updated_at: kept.updated_at,
    }))
}

/// The rooms Voice convened.
#[derive(Default)]
pub struct OwnRooms {
    ids: BTreeSet<String>,
    /// Some panel's own list of its rooms can't be read.
    damaged: bool,
}
impl OwnRooms {
    pub fn names(&self, room: &str) -> bool {
        self.ids.contains(room)
    }
    /// Whether the room may be Voice's: beside a damaged panel, any with a name of Voice's making.
    pub fn may_hold(&self, room: &str) -> bool {
        self.names(room) || (self.damaged && crate::room::validate_id(room).is_ok())
    }
}

/// Reads which rooms are Voice's own from its panels' folders.
pub fn own_rooms(home: &Path) -> Result<OwnRooms, String> {
    let paths = match std::fs::read_dir(home.join(".claude/voice/panels")) {
        Ok(paths) => paths,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(OwnRooms::default()),
        Err(_) => return Err(text::READ_STATE.into()),
    };
    let mut own = OwnRooms::default();
    for path in paths {
        let path = path.map_err(|_| text::READ_STATE)?;
        let Ok(id) = path.file_name().into_string() else {
            continue;
        };
        if crate::room::validate_id(&id).is_err() {
            continue;
        }
        match Room::open(home, &id, false).and_then(|room| {
            let mut rooms = room.opening()?;
            // A panel that never opened, or is opening now, has only its own name.
            if room.exists("convene.json")? {
                rooms.extend(room.metadata()?.rooms);
            }
            Ok(rooms)
        }) {
            Ok(rooms) => own.ids.extend(rooms),
            Err(_) => own.damaged = true,
        }
        // A panel's folder has its first room's name, and is there before the room is.
        own.ids.insert(id);
    }
    Ok(own)
}

/// Whether this assistant has had a seat in a panel that Radio holds, Voice's own or another app's.
pub fn has_sat(home: &Path, slug: &str) -> bool {
    if crate::room::sat_elsewhere(home, slug) {
        return true;
    }
    std::fs::read_dir(home.join(".claude/voice/panels")).is_ok_and(|paths| {
        paths.flatten().any(|path| {
            path.file_name()
                .to_str()
                .and_then(|id| Room::open(home, id, false).ok()?.metadata().ok())
                .is_some_and(|metadata| {
                    !metadata.rooms.is_empty()
                        && metadata.input.seats.iter().any(|seat| seat == slug)
                })
        })
    })
}

/// Read valid panels newest first, skipping damaged folders and rooms Radio no longer has.
pub fn list(home: &Path, rooms: &dyn Rooms) -> Result<Vec<Summary>, String> {
    let paths = match std::fs::read_dir(home.join(".claude/voice/panels")) {
        Ok(paths) => paths,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err(text::READ_STATE.into()),
    };
    let mut summaries = Vec::new();
    for path in paths.flatten() {
        let name = path.file_name();
        let Some(id) = name.to_str() else { continue };
        let Ok(room) = Room::open(home, id, false) else {
            continue;
        };
        let Ok(metadata) = room.metadata() else {
            continue;
        };
        match status_of(&room, &metadata, rooms) {
            Ok(Ok(status)) => summaries.push(Summary {
                id: id.into(),
                read_only: metadata.rooms.is_empty(),
                question: metadata.input.question,
                status,
            }),
            Ok(Err(RoomError::Unreachable(sentence))) => return Err(sentence),
            Ok(Err(_)) | Err(_) => {}
        }
    }
    summaries.sort_by(|a, b| b.id.cmp(&a.id));
    Ok(summaries)
}

/// Read a panel's rounds and result without taking its run lock.
pub fn detail(home: &Path, id: &str, rooms: &dyn Rooms) -> Result<Detail, String> {
    let room = Room::open(home, id, false)?;
    let metadata = room.metadata()?;
    if metadata.rooms.is_empty() {
        return old::detail(&room, metadata);
    }
    let kept: Vec<Note> = room.lines(notes::FILE)?;
    let mut rounds: Vec<RoundDetail> = Vec::new();
    let mut result = None;
    let mut boxed = false;
    for (part, id) in metadata.rooms.iter().enumerate() {
        let view = rooms.state(id)?;
        boxed = view.time_box.is_some();
        if view.round == 0 {
            // It ended before a round did, so the panel has no result, not an earlier one's.
            if outcome(&view).is_some() {
                result = None;
            }
            continue;
        }
        let (proposal, markdown) = rooms.result(id)?;
        let earlier = rounds.len() as u32;
        for (round, d) in (1..).zip(&proposal.trajectory.d) {
            let (withheld, failed) = notes::of_round(&kept, part, round);
            rounds.push(RoundDetail {
                round: earlier + round,
                d: *d,
                withheld,
                failed,
            });
        }
        if let Some(outcome) = outcome(&view) {
            result = Some((shown(proposal, outcome, &metadata)?, plain(&markdown)));
        }
    }
    let status = status_of(&room, &metadata, rooms)?.map_err(RoomError::sentence)?;
    let (result, markdown) = result.unzip();
    Ok(Detail {
        asked: status.outcome.is_none() && !boxed && asked(&room)?,
        summary: Summary {
            id: room.id.clone(),
            question: metadata.input.question.clone(),
            read_only: false,
            status,
        },
        convene: metadata,
        rounds,
        left_out: notes::left_out(&kept).map(|posts| text::your_posts_left_out(&posts)),
        result,
        markdown,
    })
}

// Radio's result with Voice's outcome. Its words are the models', so nothing hidden stays in them.
fn shown(
    mut result: DeliberationResult,
    outcome: &str,
    metadata: &Convened,
) -> Result<serde_json::Value, String> {
    let seated = |name: &String| metadata.input.seats.contains(name);
    if !result
        .groups
        .iter()
        .flat_map(|group| &group.members)
        .chain(result.dissent.iter().map(|dissent| &dissent.member))
        .all(seated)
    {
        return Err(text::READ_STATE.into());
    }
    result.outcome = plain(outcome);
    result.answer = result.answer.map(plain_answer);
    for group in &mut result.groups {
        group.answer = group.answer.take().map(plain_answer);
    }
    for dissent in &mut result.dissent {
        dissent.objections = plain(&dissent.objections);
    }
    serde_json::to_value(result).map_err(|_| text::READ_STATE.into())
}

fn plain_answer(answer: DeliberationAnswer) -> DeliberationAnswer {
    match answer {
        DeliberationAnswer::Text(text) => DeliberationAnswer::Text(plain(&text)),
        DeliberationAnswer::List(items) => {
            DeliberationAnswer::List(items.iter().map(|item| plain(item)).collect())
        }
    }
}
