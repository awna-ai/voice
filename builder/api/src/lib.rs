#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
pub mod ask;
pub mod assistants;
pub mod calendar;
pub mod check_text;
pub(crate) mod chosen;
pub use ask::{ask, ask_in};
pub use assistants::*;
pub mod dto;
pub mod json_object;
pub mod parity;
pub mod reader;

/// macOS's Dock reopens the window; elsewhere nothing would.
pub const KEEPS_RUNNING_IN_BACKGROUND: bool = cfg!(target_os = "macos");

pub fn app_info() -> dto::AppInfo {
    dto::AppInfo {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        agents: voice_agent::agents::AGENTS
            .iter()
            .map(|agent| dto::AgentInfo {
                id: agent.id.to_owned(),
                name: agent.name.to_owned(),
            })
            .collect(),
        keeps_running_in_background: KEEPS_RUNNING_IN_BACKGROUND,
    }
}

pub mod save;
pub use save::*;

pub mod history;
pub use history::*;
pub mod use_it;
pub use use_it::*;

pub mod provider_setting;
pub use provider_setting::*;

pub mod building;
pub use building::*;

pub mod review;
pub use review::*;
pub mod waiting;
pub use waiting::*;
pub mod practice_round;
pub use practice_round::*;

pub mod panels;
pub use panels::*;

pub mod skills;
pub use skills::*;

pub mod roles;
pub use roles::*;
mod roles_files;

pub mod reader_client;

pub mod radio;
pub use radio::screen::{radio_call, radio_person, radio_restart, radio_show_log, radio_start};

pub mod permissions;
pub use permissions::*;

pub mod pairing;
pub use pairing::{
    radio_invite, radio_join, radio_link_address, radio_name, radio_set_link_address,
};

pub mod sending;
pub use sending::{radio_history_status, radio_send_history, radio_take_deliveries};

pub mod weekly;

pub mod services;

pub mod flights;
pub use flights::{
    flights_approve, flights_decline, flights_held, flights_held_item, flights_runs, flights_status,
};
