//! The runner's Radio in memory, with the clock and the failures a test needs.
#![allow(dead_code, reason = "each test file uses its own part")]
#[path = "../../../test-support/radio_rooms.rs"]
pub mod radio_rooms;
use radio_client::{Deliberation, DeliberationResult, Member, Message};
use radio_rooms::{CLOSED, Convening, NOT_BLOCK, RadioRooms};
use std::sync::{Arc, Mutex};
use voice_panel_runner::{Clock, NewRoom, RoomError, Rooms, rooms::SEAT_KIND, text::RADIO_DOWN};

pub fn seat(name: &str) -> Member {
    Member {
        kind: SEAT_KIND.into(),
        name: name.into(),
    }
}

/// Runs once, right after Radio answers the numbered call of its name.
type After = Box<dyn FnOnce(&mut RadioRooms) + Send>;

#[derive(Default)]
pub struct FakeRadio {
    pub rooms: Mutex<RadioRooms>,
    /// Every call, as `name room`.
    pub calls: Mutex<Vec<String>>,
    /// The assistants `register` makes members.
    pub listed: Vec<String>,
    pub down: Mutex<bool>,
    /// The daemon's clock; it stands still without one.
    pub clock: Mutex<Option<Arc<dyn Clock + Send + Sync>>>,
    /// Answered as every result's markdown when set.
    pub markdown: Mutex<Option<String>>,
    after: Mutex<Option<(&'static str, usize, After)>>,
}

impl FakeRadio {
    pub fn new(listed: &[&str]) -> Self {
        Self {
            listed: listed.iter().map(|name| (*name).into()).collect(),
            ..Self::default()
        }
    }
    /// Acts after the next such call.
    pub fn after(&self, call: &'static str, act: impl FnOnce(&mut RadioRooms) + Send + 'static) {
        self.after_nth(call, self.count(call) + 1, act);
    }
    /// Acts after the call that is the `nth` of its name, from 1.
    pub fn after_nth(
        &self,
        call: &'static str,
        nth: usize,
        act: impl FnOnce(&mut RadioRooms) + Send + 'static,
    ) {
        *self.after.lock().unwrap() = Some((call, nth, Box::new(act)));
    }
    pub fn stop(&self) {
        *self.down.lock().unwrap() = true;
    }
    pub fn count(&self, call: &str) -> usize {
        let calls = self.calls.lock().unwrap();
        let name = |made: &str| made.split(' ').next() == Some(call);
        calls.iter().filter(|made| name(made)).count()
    }
    pub fn bodies(&self, room: &str) -> Vec<String> {
        let mut rooms = self.rooms.lock().unwrap();
        let messages = &rooms.room(room).unwrap().messages;
        messages
            .iter()
            .map(|message| message.body.clone())
            .collect()
    }
    fn ask<T>(
        &self,
        call: &'static str,
        room: &str,
        act: impl FnOnce(&mut RadioRooms) -> Result<T, String>,
    ) -> Result<T, RoomError> {
        self.calls.lock().unwrap().push(format!("{call} {room}"));
        if *self.down.lock().unwrap() {
            return Err(RoomError::Unreachable(RADIO_DOWN.into()));
        }
        let mut rooms = self.rooms.lock().unwrap();
        if let Some(clock) = self.clock.lock().unwrap().as_ref() {
            rooms.now = clock.seconds();
        }
        let answer = act(&mut rooms).map_err(|phrase| match phrase.as_str() {
            CLOSED => RoomError::Closed,
            NOT_BLOCK => RoomError::NoBlock,
            _ => RoomError::Refused(format!("Radio said: {phrase}.")),
        });
        let mut after = self.after.lock().unwrap();
        let due = |(on, nth, _): &mut (_, usize, _)| *on == call && *nth == self.count(call);
        if let Some((_, _, act)) = after.take_if(due) {
            act(&mut rooms);
        }
        answer
    }
}

impl Rooms for FakeRadio {
    fn register(&self) -> Result<(), RoomError> {
        self.ask("register", "", |rooms| {
            let listed = self.listed.iter().map(|name| seat(name)).collect();
            rooms.register("voice", listed);
            Ok(())
        })
    }
    fn convene(&self, new: NewRoom<'_>) -> Result<(), RoomError> {
        self.ask("convene", new.id, |rooms| {
            rooms.convene(
                new.id,
                Convening {
                    title: new.question.into(),
                    kind: match new.kind {
                        radio_panels::Kind::List => "list".into(),
                        radio_panels::Kind::Text => "text".into(),
                    },
                    n: new.n,
                    seats: new.seats.iter().map(|name| seat(name)).collect(),
                    time_box: new.time_box.map(str::to_owned),
                },
            )
        })
    }
    fn turn(&self, room: &str, name: &str, body: &str) -> Result<(), RoomError> {
        self.ask("turn", room, |rooms| {
            rooms.turn(room, &seat(name), body)?;
            let kept = &rooms.room(room)?.messages.last().unwrap().body;
            assert_eq!(kept, body, "Radio keeps another body than Voice posted");
            Ok(())
        })
    }
    fn step(&self, room: &str, name: &str) -> Result<(), RoomError> {
        self.ask("step", room, |rooms| rooms.step(room, &seat(name)))
    }
    fn time_box(&self, room: &str, _: &str, word: &str) -> Result<(), RoomError> {
        self.ask("time_box", room, |rooms| rooms.time_box(room, word))
    }
    fn state(&self, room: &str) -> Result<Deliberation, RoomError> {
        self.ask("state", room, |rooms| rooms.state(room))
    }
    fn result(&self, room: &str) -> Result<(DeliberationResult, String), RoomError> {
        let (result, markdown) = self.ask("result", room, |rooms| rooms.result(room))?;
        let planted = self.markdown.lock().unwrap().clone();
        Ok((result, planted.unwrap_or(markdown)))
    }
    fn messages(&self, room: &str) -> Result<Vec<Message>, RoomError> {
        self.ask("messages", room, |rooms| {
            Ok(rooms.room(room)?.messages.clone())
        })
    }
}
