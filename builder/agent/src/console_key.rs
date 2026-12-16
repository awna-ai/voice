//! The person's pasted Console key (VF5), kept in Voice's own Keychain item because the
//! sandbox keeps the Keychain closed to Claude Code.
use std::path::Path;
use voice_core::error::{Error, Result};
#[cfg(not(feature = "test-stubs"))]
use voice_save::keychain::Keychain;
use voice_save::{keychain::TokenStore, secret::Secret};

use crate::text;

pub const SERVICE: &str = "voice.claude-console";

/// Check only the shape of a Console key, without contacting Anthropic.
pub fn valid(key: &str) -> bool {
    key.starts_with("sk-ant-")
        && !key.starts_with("sk-ant-admin")
        && (20..=256).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub(crate) fn load(home: &Path) -> Result<Option<Secret>> {
    let key = store(home)
        .load()
        .map_err(|_| invalid(text::KEY_UNREADABLE))?;
    if key.as_ref().is_some_and(|key| !valid(key.expose())) {
        return Err(invalid(text::KEY_UNREADABLE));
    }
    Ok(key)
}

pub(crate) fn save(home: &Path, key: &Secret) -> Result<()> {
    store(home)
        .save(key)
        .map_err(|_| invalid(text::KEY_NOT_KEPT))
}

pub(crate) fn forget(home: &Path) -> Result<()> {
    store(home)
        .forget()
        .map_err(|_| invalid(text::KEY_NOT_FORGOTTEN))
}

fn invalid(message: &str) -> Error {
    Error::Invalid(message.into())
}

#[cfg(not(feature = "test-stubs"))]
fn store(_home: &Path) -> impl TokenStore {
    Keychain::with_service(SERVICE).expect("the Console service name is valid")
}

#[cfg(feature = "test-stubs")]
fn store(home: &Path) -> impl TokenStore {
    crate::test_store::TestStore {
        path: home.join(".voice-test-claude-console-key"),
        unreadable: text::KEY_UNREADABLE,
        not_kept: text::KEY_NOT_KEPT,
        not_forgotten: text::KEY_NOT_FORGOTTEN,
        max_bytes: 256,
    }
}
