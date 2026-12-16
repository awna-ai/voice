//! The tool-less interface for model providers.
use crate::{guard::Sealed, ledger::Session};
use serde_json::Value;
use voice_core::ceilings::Source;
use voice_core::error::{Error, Result};

/// Where a provider sends what it is given. Ordered from the narrowest to the widest, so VO8.2
/// can compare a provider's reach with a source's ceiling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reach {
    /// Never leaves the person's own machines (this Mac, or one on their own network).
    OwnMachines,
    /// Goes to Anthropic.
    Anthropic,
    /// Goes to a third party.
    ThirdParty,
}

/// One brief: what it is for (`step`, kept in the ledger), the instructions, the person's records,
/// the model and the shape the reply must have. It has no tools field: no provider can be handed
/// a tool.
pub struct Brief<'a> {
    pub sources: &'a [Source],
    pub step: &'a str,
    pub system: &'a str,
    pub prompt: &'a str,
    pub model: &'a str,
    pub schema: &'a Value,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_input_tokens: u64,
    pub cache_read_input_tokens: u64,
}

/// A call's answer. `output` is untrusted: the caller checks it.
#[derive(Debug)]
pub struct Reply {
    pub output: Value,
    pub usage: Usage,
    pub cost_usd: f64,
}

/// A model provider. A call is tool-less and leaves one ledger line; one that leaves the person's
/// own machines spends against the session's daily cap and stops at Claude Code's plan stop.
/// The reply's `output` is untrusted and the caller checks it.
pub trait Provider: Send + Sync {
    /// Its id, for the CLI, the app and the ledger.
    fn id(&self) -> &'static str;
    /// Its name, for people.
    fn name(&self) -> &'static str;
    /// The short name a message gives it as the one that did the work, written to sit mid-sentence:
    /// `Claude`, `your model server`. Use `text::sentence_start` at the start of a sentence.
    fn short_name(&self) -> &'static str;
    /// The model it runs when the person names none: Claude Code's default, or the model the
    /// server was set up with.
    fn default_model(&self) -> &str;
    /// Where it sends a brief.
    fn reach(&self) -> Reach;
    /// Whether the person agreed, on a recorded date, to send records to this provider.
    /// Only a third-party provider's answer matters.
    fn consented(&self) -> bool {
        false
    }
    /// The model this provider runs for a brief that asks for `asked`. Claude Code runs the one
    /// asked for; a model server runs the one it was set up with.
    fn model<'b>(&'b self, asked: &'b str) -> &'b str {
        asked
    }
    /// One call. The provider re-checks the seal before it sends anything.
    fn call(&self, session: &Session, sealed: &Sealed) -> Result<Reply>;
}

/// The largest prompt, under the CLI's 10 MB stdin cap.
pub const MAX_PROMPT: usize = 8 * 1024 * 1024;
pub const MAX_SYSTEM: usize = 32 * 1024;

/// A step's name for the ledger: a lower-case letter, then up to 39 letters, digits or dashes.
fn valid_step(step: &str) -> bool {
    let mut chars = step.chars();
    step.len() <= 40
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}
/// The checks every provider makes on a brief before it spends anything.
pub(crate) fn check_brief(brief: &Brief) -> Result<()> {
    let invalid = |message: &str| Error::Invalid(message.into());
    if !valid_step(brief.step) {
        return Err(invalid(
            "a step's name must be a lower-case letter, then up to 39 letters, digits or dashes",
        ));
    }
    if brief.prompt.trim().is_empty() || brief.prompt.len() > MAX_PROMPT {
        return Err(invalid("a step's records must be there and at most 8 MiB"));
    }
    if brief.system.trim().is_empty() || brief.system.len() > MAX_SYSTEM {
        return Err(invalid(
            "a step's instructions must be there and at most 32 KiB",
        ));
    }
    if !brief.schema.is_object() {
        return Err(invalid("a step's answer shape must be a JSON object"));
    }
    Ok(())
}

/// Model names accepted by the person's server and command providers.
pub(crate) fn valid_server_model(model: &str) -> bool {
    !model.is_empty()
        && model.len() <= 128
        && model.as_bytes()[0].is_ascii_alphanumeric()
        && model.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':' | b'/' | b'@')
        })
}

/// The dated consent shared by command and hosted providers.
pub(crate) fn valid_date(date: &str) -> bool {
    let bytes = date.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes
            .iter()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
    {
        return false;
    }
    let year = date[..4].parse::<u32>().unwrap_or(0);
    let month = date[5..7].parse::<u32>().unwrap_or(0);
    let day = date[8..].parse::<u32>().unwrap_or(0);
    let days = voice_ingest::dates::days_in_month(i64::from(year), i64::from(month));
    year >= 2000 && (1..=12).contains(&month) && day > 0 && i64::from(day) <= days
}
