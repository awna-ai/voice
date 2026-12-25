//! The providers Voice drives for its model calls, behind one tool-less trait: today
//! Claude Code and a model server on the person's own machines. Later providers join this list.
//! Every call spends against a daily cap and leaves one ledger line.
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]

pub mod agents;
pub mod chosen;
pub mod claude;
pub mod command;
pub mod console_key;
pub mod egress;
pub mod grants;
pub mod guard;
pub mod hosted;
pub mod ledger;
pub mod provider;
pub mod reader;
pub mod sandbox;
pub mod self_hosted;
pub mod spawn;
pub mod text;

#[cfg(feature = "test-stubs")]
mod test_store;
