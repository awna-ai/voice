//! A stand-in for Radio's deliberations. It steps rounds with `radio-panels` and answers the same
//! phrases as the daemon Voice pins, in the same order.
use radio_client::{Deliberation, DeliberationResult, DeliberationRound, Member, Message};
use radio_panels::{
    Block, DeliberationState, Kind, Outcome, RoundReport, TimeBox, build_result, match_key,
    parse_block, render_markdown, step_round,
};
use std::collections::{BTreeMap, BTreeSet};

pub const CLOSED: &str = "the deliberation is closed";
pub const NOT_BLOCK: &str = "the turn holds no valid deliberation block";

type Result<T> = std::result::Result<T, String>;

#[derive(Default)]
pub struct RadioRooms {
    /// Each app's own list, as `register` gives it.
    pub members: BTreeMap<String, Vec<Member>>,
    pub rooms: BTreeMap<String, Room>,
    /// Seconds, as the daemon's clock.
    pub now: f64,
}

pub struct Room {
    pub title: String,
    pub messages: Vec<Message>,
    seats: Vec<Member>,
    state: DeliberationState,
    pending: BTreeMap<String, Block>,
    last: Option<RoundReport>,
    time_box: Option<(String, f64)>,
    expired: bool,
    turns: Vec<(u32, u64)>,
}

pub struct Convening {
    pub title: String,
    pub kind: String,
    pub n: Option<i64>,
    pub seats: Vec<Member>,
    pub time_box: Option<String>,
}

impl RadioRooms {
    pub fn register(&mut self, app: &str, members: Vec<Member>) {
        self.members.insert(app.into(), members);
    }

    /// The person at the computer always is one.
    fn is_member(&self, member: &Member) -> bool {
        member.kind == "human" || self.members.values().any(|listed| listed.contains(member))
    }

    pub fn convene(&mut self, id: &str, new: Convening) -> Result<()> {
        if !new.seats.iter().all(|seat| self.is_member(seat)) {
            return Err("not a member".into());
        }
        if self.rooms.contains_key(id) {
            return Err("the room already exists".into());
        }
        let crew = new.seats.iter().map(|seat| seat.name.clone()).collect();
        let kind = Kind::parse(&new.kind).ok_or("not a deliberation kind")?;
        let state =
            DeliberationState::new(kind, new.n, crew).map_err(|error| format!("{error:?}"))?;
        let now = self.now;
        self.rooms.insert(
            id.into(),
            Room {
                title: new.title,
                messages: Vec::new(),
                seats: new.seats,
                state,
                pending: BTreeMap::new(),
                last: None,
                time_box: new.time_box.map(|word| (word, now)),
                expired: false,
                turns: Vec::new(),
            },
        );
        Ok(())
    }

    pub fn turn(&mut self, id: &str, author: &Member, body: &str) -> Result<()> {
        if !self.is_member(author) {
            return Err("not a member".into());
        }
        if body.len() > 4096 {
            return Err("the message is too long".into());
        }
        let room = self.room(id)?;
        room.open(author)?;
        if room.pending.contains_key(&author.name) {
            return Err("this seat has already posted in this round".into());
        }
        let known = room.state.drafts.keys().cloned().collect();
        let round = room.state.round_no + 1;
        let body = &clean_body(body);
        let block = parse_block(
            body,
            room.state.kind,
            room.state.n,
            round,
            &author.name,
            &room.state.crew,
            &known,
        )
        .ok_or(NOT_BLOCK)?;
        let block = clean_block(block)?;
        let seq = room.say(author, body);
        room.turns.push((round, seq));
        room.pending.insert(author.name.clone(), block);
        if room.pending.len() == room.seats.len() {
            room.step();
        }
        Ok(())
    }

    pub fn step(&mut self, id: &str, author: &Member) -> Result<()> {
        let room = self.room(id)?;
        room.open(author)?;
        if room.pending.is_empty() {
            return Err("no seat has posted in this round".into());
        }
        room.step();
        Ok(())
    }

    pub fn time_box(&mut self, id: &str, word: &str) -> Result<()> {
        let now = self.now;
        let room = self.room(id)?;
        if room.state.closed.is_some() || room.expired {
            return Err(CLOSED.into());
        }
        if room.time_box.is_some() {
            return Err("the deliberation already has a time box".into());
        }
        room.time_box = Some((word.into(), now));
        Ok(())
    }

    pub fn state(&mut self, id: &str) -> Result<Deliberation> {
        Ok(self.room(id)?.view())
    }

    pub fn result(&mut self, id: &str) -> Result<(DeliberationResult, String)> {
        let room = self.room(id)?;
        let last = room.last.as_ref().ok_or("no round has finished yet")?;
        let result = build_result(&room.state, last).map_err(|error| format!("{error:?}"))?;
        let markdown = render_markdown(&result).map_err(|error| format!("{error:?}"))?;
        let result = serde_json::from_value(serde_json::to_value(result).unwrap()).unwrap();
        Ok((result, markdown))
    }

    /// The room after its time box is applied, as the daemon applies it on every read.
    pub fn room(&mut self, id: &str) -> Result<&mut Room> {
        let now = self.now;
        let room = self.rooms.get_mut(id).ok_or("no such room")?;
        let ends = room
            .time_box
            .as_ref()
            .and_then(|(word, from)| Some(from + TimeBox::parse(word).ok()?.seconds()?));
        if ends.is_some_and(|ends| now >= ends) && !room.expired && room.state.closed.is_none() {
            if !room.pending.is_empty() {
                room.step();
            }
            room.expired = true;
        }
        Ok(room)
    }
}

impl Room {
    fn open(&self, author: &Member) -> Result<()> {
        if !self.seats.contains(author) {
            return Err("not a seat".into());
        }
        if self.state.closed.is_some() || self.expired {
            return Err(CLOSED.into());
        }
        if self.state.round_no >= 50 {
            return Err("the deliberation has had its 50 rounds".into());
        }
        Ok(())
    }

    /// Adds a message that is not a turn.
    pub fn say(&mut self, author: &Member, body: &str) -> u64 {
        let seq = self.messages.len() as u64 + 1;
        self.messages.push(Message {
            seq,
            kind: "post".into(),
            author_host: "stand-in".into(),
            author: author.clone(),
            body: body.into(),
            sent_at: 0.0,
            delivered_at: None,
        });
        seq
    }

    fn step(&mut self) {
        let blocks = std::mem::take(&mut self.pending);
        self.last = Some(step_round(&mut self.state, &blocks).unwrap());
    }

    fn view(&self) -> Deliberation {
        let mut rounds: BTreeMap<u32, Vec<u64>> = BTreeMap::new();
        for (round, seq) in &self.turns {
            rounds.entry(*round).or_default().push(*seq);
        }
        Deliberation {
            kind: match self.state.kind {
                Kind::List => "list",
                Kind::Text => "text",
            }
            .into(),
            n: self.state.n,
            seats: self.seats.clone(),
            round: self.state.round_no,
            posted: self
                .seats
                .iter()
                .filter(|seat| self.pending.contains_key(&seat.name))
                .cloned()
                .collect(),
            outcome: match self.state.closed {
                None => "open",
                Some(Outcome::Agreed) => "agreed",
                Some(Outcome::Deadlock) => "deadlock",
            }
            .into(),
            time_box: self.time_box.as_ref().map(|(word, _)| word.clone()),
            time_box_ends: None,
            turns: rounds
                .into_iter()
                .map(|(round, seqs)| DeliberationRound { round, seqs })
                .collect(),
            expired: self.expired,
        }
    }
}

/// As the daemon keeps a body: its own table of invisible characters, not Voice's.
pub fn clean_body(body: &str) -> String {
    let invisible = |c: char| {
        matches!(c,
            '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}'..='\u{1160}'
                | '\u{17B4}'..='\u{17B5}' | '\u{180B}'..='\u{180F}'
                | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}'
                | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFB}'
                | '\u{1BCA0}'..='\u{1BCA3}' | '\u{1D173}'..='\u{1D17A}'
                | '\u{E0000}'..='\u{E0FFF}')
    };
    let clean = |c: char| match c {
        '\n' | '\t' => c,
        c if c.is_control() || invisible(c) => ' ',
        c => c,
    };
    body.chars().map(clean).collect::<String>().trim().into()
}

/// A JSON escape can bring back a character the body no longer holds, so the daemon cleans again.
fn clean_block(mut block: Block) -> Result<Block> {
    block.draft = block.draft.map(|draft| clean_body(&draft));
    block.objections = clean_body(&block.objections);
    for item in &mut block.items {
        *item = clean_body(item);
        if item.is_empty() {
            return Err(NOT_BLOCK.into());
        }
    }
    let mut seen = BTreeSet::new();
    block.items.retain(|item| seen.insert(match_key(item)));
    Ok(block)
}
