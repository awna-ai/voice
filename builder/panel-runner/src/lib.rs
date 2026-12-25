//! Runs a panel of the person's own assistants on this computer, as deliberations in its Radio.
//! Every post is untrusted.
//! No tools are available in any turn.
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]

pub mod brief;
pub mod guard;
pub mod guest;
mod interjections;
mod notes;
mod old;
pub mod post;
pub mod room;
pub mod rooms;
pub mod run;
pub mod saved;
pub mod seats;
pub mod text;
pub mod turns;

pub use notes::{PostsLeftOut, Withheld};
pub use old::TimedRound;
pub use rooms::{NewRoom, RoomError, Rooms};
pub use run::*;
pub use saved::OwnRooms;
pub use saved::{Detail, RoundDetail, Status, Summary, detail, has_sat, list, own_rooms, status};
pub use turns::{ClaudeTurns, Turn, TurnUsage, Turns};
