//! Radio's deliberations as the runner needs them, and one read back into the protocol's state.
use crate::{guard, interjections, text};
use radio_client::{Deliberation, DeliberationResult, Message};
use radio_panels::{Block, DeliberationState, Kind, Outcome, RoundReport, parse_block, step_round};
use std::collections::BTreeMap;
use voice_ingest::filters::Filters;

/// The kind of member each assistant is in Radio.
pub const SEAT_KIND: &str = "assistant";
/// Radio takes no more turns after this many rounds.
const ROUNDS_MAX: u32 = 50;
/// How often a deliberation that changed while it was read is read again.
const READS: usize = 3;

/// Why Radio didn't do what was asked. The sentences are ready to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoomError {
    /// The deliberation has an outcome, or its time ran out.
    Closed,
    /// Radio reads no valid block in the turn.
    NoBlock,
    Refused(String),
    /// Radio couldn't be asked at all.
    Unreachable(String),
}
impl RoomError {
    pub fn sentence(self) -> String {
        match self {
            Self::Closed => text::ENDED.into(),
            Self::NoBlock => text::READ_STATE.into(),
            Self::Refused(sentence) | Self::Unreachable(sentence) => sentence,
        }
    }
}
impl From<RoomError> for String {
    fn from(error: RoomError) -> Self {
        error.sentence()
    }
}

/// A new deliberation.
#[derive(Clone, Copy, Debug)]
pub struct NewRoom<'a> {
    pub id: &'a str,
    pub question: &'a str,
    pub kind: Kind,
    pub n: Option<i64>,
    pub seats: &'a [String],
    pub time_box: Option<&'a str>,
}

/// Radio's calls. A seat is named by its assistant's folder name.
pub trait Rooms {
    /// Makes every assistant on this computer a member, so each can hold a seat.
    fn register(&self) -> Result<(), RoomError>;
    fn convene(&self, new: NewRoom<'_>) -> Result<(), RoomError>;
    fn turn(&self, room: &str, seat: &str, body: &str) -> Result<(), RoomError>;
    /// Ends the open round with the seats that have posted.
    fn step(&self, room: &str, seat: &str) -> Result<(), RoomError>;
    fn time_box(&self, room: &str, seat: &str, word: &str) -> Result<(), RoomError>;
    fn state(&self, room: &str) -> Result<Deliberation, RoomError>;
    /// The result after the newest round, and the same as markdown.
    fn result(&self, room: &str) -> Result<(DeliberationResult, String), RoomError>;
    fn messages(&self, room: &str) -> Result<Vec<Message>, RoomError>;
}

/// How a deliberation ended, in Voice's words; none while it can still take a turn.
pub fn outcome(view: &Deliberation) -> Option<&str> {
    match view.outcome.as_str() {
        "open" if view.expired => Some("time_box"),
        "open" if view.round >= ROUNDS_MAX => Some("round_limit"),
        "open" => None,
        word => Some(word),
    }
}

/// A deliberation as Radio holds it, with the state a brief needs beside it. Never saved.
pub struct Held {
    pub view: Deliberation,
    pub state: DeliberationState,
    pub reports: Vec<RoundReport>,
    /// The newest finished round's posts, by seat.
    pub posts: BTreeMap<String, String>,
    /// Each seat's newest counted turn, whichever round it was in.
    pub newest: BTreeMap<String, (String, Block)>,
    /// What the person posted beside the turns, in the room's order.
    pub interjections: Vec<Message>,
    /// The newest message's number when the room was read.
    pub seen: u64,
}

impl Held {
    /// Reads one of Voice's own panels, which stops at a post that isn't fit to share.
    pub fn read(
        rooms: &dyn Rooms,
        id: &str,
        new: &DeliberationState,
        filters: &[&Filters],
    ) -> Result<Self, String> {
        let held = Self::replayed(rooms, id, &|view| {
            check_seats(view, new)?;
            Ok(new.clone())
        })?;
        if held
            .newest
            .values()
            .any(|(body, block)| !guard::post_findings_refs(body, Some(block), filters).is_empty())
        {
            return Err(text::PRIVATE_POST.into());
        }
        Ok(held)
    }

    /// Reads a deliberation another app convened, whoever its seats are. Its posts are not checked yet:
    /// `newest` and `posts` may hold anything.
    pub fn read_unchecked(rooms: &dyn Rooms, id: &str) -> Result<Self, String> {
        Self::replayed(rooms, id, &|view| {
            let kind = Kind::parse(&view.kind).ok_or(text::READ_STATE)?;
            let crew = view.seats.iter().map(|seat| seat.name.clone()).collect();
            DeliberationState::new(kind, view.n, crew).map_err(|_| text::READ_STATE.into())
        })
    }

    // Replays the turns Radio counted. `new` answers the state before the first round.
    fn replayed(
        rooms: &dyn Rooms,
        id: &str,
        new: &dyn Fn(&Deliberation) -> Result<DeliberationState, String>,
    ) -> Result<Self, String> {
        for _ in 0..READS {
            if let Some(held) = Self::read_once(rooms, id, new)? {
                return Ok(held);
            }
        }
        Err(text::DIFFERENT.into())
    }

    pub fn outcome(&self) -> Option<&str> {
        outcome(&self.view)
    }

    /// Whether this seat has posted in the open round.
    pub fn posted(&self, seat: &str) -> bool {
        self.view.posted.iter().any(|member| member.name == seat)
    }

    // None when the replay and Radio differ: a round may have ended between the reads.
    fn read_once(
        rooms: &dyn Rooms,
        id: &str,
        new: &dyn Fn(&Deliberation) -> Result<DeliberationState, String>,
    ) -> Result<Option<Self>, String> {
        let view = rooms.state(id)?;
        let mut state = new(&view)?;
        let messages = rooms.messages(id)?;
        let mut reports = Vec::new();
        let mut posts = BTreeMap::new();
        let mut newest: BTreeMap<String, (String, Block)> = BTreeMap::new();
        for round in 1..=view.round {
            let turns = counted(&view, round, &messages, &state)?;
            let blocks = turns
                .iter()
                .map(|(seat, (_, block))| (seat.clone(), block.clone()))
                .collect();
            posts = turns
                .iter()
                .map(|(seat, (body, _))| (seat.clone(), body.clone()))
                .collect();
            newest.extend(turns);
            let Ok(report) = step_round(&mut state, &blocks) else {
                return Ok(None);
            };
            reports.push(report);
        }
        if view.outcome != outcome_word(state.closed) {
            return Ok(None);
        }
        if view.round > 0 && !same_distances(&rooms.result(id)?.0.trajectory.d, &state.d_history) {
            return Ok(None);
        }
        Ok(Some(Self {
            view,
            state,
            reports,
            posts,
            newest,
            seen: messages.last().map_or(0, |message| message.seq),
            interjections: messages.into_iter().filter(interjections::is_one).collect(),
        }))
    }
}

/// The seats Radio names must be the panel's own.
pub(crate) fn check_seats(view: &Deliberation, new: &DeliberationState) -> Result<(), String> {
    let same = view.seats.len() == new.crew.len()
        && view
            .seats
            .iter()
            .zip(&new.crew)
            .all(|(member, seat)| member.kind == SEAT_KIND && member.name == *seat);
    if same && Kind::parse(&view.kind) == Some(new.kind) && view.n == new.n {
        Ok(())
    } else {
        Err(text::READ_STATE.into())
    }
}

fn counted(
    view: &Deliberation,
    round: u32,
    messages: &[Message],
    state: &DeliberationState,
) -> Result<BTreeMap<String, (String, Block)>, String> {
    let known = state.drafts.keys().cloned().collect();
    let seqs = view
        .turns
        .iter()
        .filter(|turns| turns.round == round)
        .flat_map(|turns| &turns.seqs);
    let mut turns = BTreeMap::new();
    for seq in seqs {
        let message = messages
            .iter()
            .find(|message| message.seq == *seq)
            .ok_or(text::READ_STATE)?;
        let seat = &message.author.name;
        let block = Some(message)
            .filter(|m| view.seats.contains(&m.author))
            .and_then(|m| {
                parse_block(
                    &m.body,
                    state.kind,
                    state.n,
                    round,
                    seat,
                    &state.crew,
                    &known,
                )
            })
            .ok_or(text::READ_STATE)?;
        turns.insert(seat.clone(), (message.body.clone(), block));
    }
    Ok(turns)
}

fn outcome_word(closed: Option<Outcome>) -> &'static str {
    match closed {
        None => "open",
        Some(Outcome::Agreed) => "agreed",
        Some(Outcome::Deadlock) => "deadlock",
    }
}

fn same_distances(radio: &[f64], replayed: &[f64]) -> bool {
    radio.len() == replayed.len()
        && radio
            .iter()
            .zip(replayed)
            .all(|(a, b)| (a - b).abs() < 1e-9)
}
