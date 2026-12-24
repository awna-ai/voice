//! The panel runner's deliberations, carried to this computer's Radio.
use crate::radio::{AskError, Convening, Radio, seat, text as radio_text};
use radio_client::{Deliberation, DeliberationResult, Message};
use std::path::Path;
use voice_core::error::Error;
use voice_panel_runner::{NewRoom, RoomError, Rooms, text};

type Result<T> = std::result::Result<T, RoomError>;

pub(super) struct RadioRooms<'a> {
    home: &'a Path,
    radio: Radio,
}

impl<'a> RadioRooms<'a> {
    pub(super) fn new(home: &'a Path) -> Self {
        Self {
            home,
            radio: Radio::for_home(home),
        }
    }
}

impl Rooms for RadioRooms<'_> {
    fn register(&self) -> Result<()> {
        self.radio.hello().map_err(unreachable)?;
        let listed = voice_core::assistants::list(self.home)
            .map_err(|_| RoomError::Refused(crate::assistants::FIND.into()))?;
        self.radio
            .register_seats(listed.iter().map(|one| one.member.slug.as_str()))
            .map_err(room_error)
    }

    fn convene(&self, new: NewRoom<'_>) -> Result<()> {
        let author = new.seats.first().map(|slug| seat(slug));
        self.radio
            .deliberation_convene(Convening {
                room: new.id,
                title: new.question,
                author: author.ok_or_else(|| RoomError::Refused(text::BAD_SEATS.into()))?,
                kind: match new.kind {
                    radio_panels::Kind::List => "list",
                    radio_panels::Kind::Text => "text",
                },
                n: new.n,
                seats: new.seats.iter().map(|slug| seat(slug)).collect(),
                time_box: new.time_box,
            })
            .map_err(room_error)
    }

    fn turn(&self, room: &str, slug: &str, body: &str) -> Result<()> {
        self.radio
            .deliberation_turn(room, &seat(slug), body)
            .map(drop)
            .map_err(room_error)
    }

    fn step(&self, room: &str, slug: &str) -> Result<()> {
        self.radio
            .deliberation_step(room, &seat(slug))
            .map(drop)
            .map_err(room_error)
    }

    fn time_box(&self, room: &str, slug: &str, word: &str) -> Result<()> {
        self.radio
            .deliberation_time_box(room, &seat(slug), word)
            .map(drop)
            .map_err(room_error)
    }

    fn state(&self, room: &str) -> Result<Deliberation> {
        self.radio.deliberation_state(room).map_err(room_error)
    }

    fn result(&self, room: &str) -> Result<(DeliberationResult, String)> {
        self.radio.deliberation_result(room).map_err(room_error)
    }

    fn messages(&self, room: &str) -> Result<Vec<Message>> {
        self.radio.room_messages(room).map_err(room_error)
    }
}

// The two phrases the runner acts on are `CLOSED` and `NOT_BLOCK` in Radio's `deliberation.rs`.
fn room_error(error: AskError) -> RoomError {
    match error {
        AskError::Refused(phrase) if phrase == "the deliberation is closed" => RoomError::Closed,
        AskError::Refused(phrase) if phrase == "the turn holds no valid deliberation block" => {
            RoomError::NoBlock
        }
        AskError::Refused(_) => RoomError::Refused(error.sentence().to_string()),
        AskError::Other(error) => unreachable(error),
    }
}

fn unreachable(error: Error) -> RoomError {
    let sentence = error.to_string();
    RoomError::Unreachable(if sentence == radio_text::NOT_RUNNING {
        text::RADIO_DOWN.into()
    } else {
        sentence
    })
}
