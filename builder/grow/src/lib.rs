//! The growth loop’s records and rule checks.
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
pub mod diff;
pub mod edit;
pub mod keep;
pub mod record;
pub mod rules;
pub mod store;
pub mod text;
pub mod version;

mod apply_reply;
pub mod refresh;

pub mod apply;
pub mod backtest;

pub mod waiting;

pub mod schedule;

pub mod practice;
