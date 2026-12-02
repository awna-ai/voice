//! A private question that waits for the person's answer.
use crate::{
    record::{Decision, Proposal},
    store::Store,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use voice_core::error::Result;
pub const WAITING_V1: &str = "voice.waiting-change/v1";
pub const FILE: &str = "waiting-change.json";
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitingChange {
    pub schema: String,
    pub change: String,
    pub member: String,
    pub drafted: String,
    pub summary: String,
    pub proposal: PathBuf,
    pub base: String,
    pub answers: Vec<Answer>,
    pub closed: Option<Closed>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub answer: Choice,
    pub via: Via,
    pub at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Closed {
    #[serde(rename = "as")]
    pub r#as: ClosedAs,
    pub at: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Approve,
    Decline,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Via {
    Voice,
    Command,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClosedAs {
    Approved,
    Declined,
    Superseded,
}
#[derive(Debug)]
pub enum Outcome {
    NoFile,
    Open { change: String },
    Waits { reason: String },
    Settled { change: String, decision: Decision },
    Superseded { change: String },
    AlreadyClosed { change: String, closed: ClosedAs },
}
const MAX: u64 = 64 * 1024;

fn write(store: &Store, file: &WaitingChange) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(file).expect("waiting change serializes");
    voice_ingest::private::write_private_at(
        store.home(),
        store.slug(),
        Some("growth"),
        FILE,
        &bytes,
    )
    .map(|_| ())
}

/// The caller holds the assistant's state lock.
pub fn draft_locked(store: &Store, proposal: &Proposal) -> Result<()> {
    write(
        store,
        &WaitingChange {
            schema: WAITING_V1.into(),
            change: proposal.id.clone(),
            member: store.slug().into(),
            drafted: proposal.created.clone(),
            summary: proposal.summary.clone(),
            proposal: store.proposal_path(&proposal.id)?,
            base: proposal.base.clone(),
            answers: vec![],
            closed: None,
        },
    )
}

fn read(store: &Store) -> std::result::Result<Option<WaitingChange>, String> {
    use voice_ingest::private::{Strict, read_private_strict_at_max};
    let refused = |check| crate::text::waiting_refused(check);
    let bytes =
        match read_private_strict_at_max(store.home(), store.slug(), Some("growth"), FILE, MAX)
            .map_err(|_| refused(crate::text::WAITING_UNREADABLE))?
        {
            Strict::Missing => return Ok(None),
            Strict::Link => return Err(refused(crate::text::WAITING_LINK)),
            Strict::NotRegular => return Err(refused(crate::text::WAITING_REGULAR)),
            Strict::Mode(_) => return Err(refused(crate::text::WAITING_MODE)),
            Strict::Owner => return Err(refused(crate::text::WAITING_OWNER)),
            Strict::TooBig => return Err(refused(crate::text::WAITING_BIG)),
            Strict::Bytes(bytes) => bytes,
        };
    let unreadable = || refused(crate::text::WAITING_UNREADABLE);
    let input = std::str::from_utf8(&bytes).map_err(|_| unreadable())?;
    if !input.trim_start().starts_with('{') {
        return Err(unreadable());
    }
    let file: WaitingChange = serde_json::from_str(input).map_err(|_| unreadable())?;
    if file.schema != WAITING_V1 {
        return Err(unreadable());
    }
    if file.member != store.slug() {
        return Err(refused(crate::text::WAITING_MEMBER));
    }
    Ok(Some(file))
}

fn valid_note(note: Option<&str>) -> bool {
    note.is_none_or(|note| {
        !note.trim().is_empty()
            && note.chars().count() <= 2000
            && !note
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    })
}
fn waits(check: &str) -> Outcome {
    Outcome::Waits {
        reason: crate::text::waiting_refused(check),
    }
}
fn closed_as(decision: Decision) -> ClosedAs {
    match decision {
        Decision::Approved => ClosedAs::Approved,
        Decision::Rejected => ClosedAs::Declined,
    }
}
fn close(store: &Store, file: &mut WaitingChange, closed: ClosedAs, now: &str) -> Result<()> {
    file.closed = Some(Closed {
        r#as: closed,
        at: now.into(),
    });
    write(store, file)
}
fn moved(member_dir: &Path, proposal: &Proposal) -> Result<bool> {
    Ok(crate::version::version(crate::refresh::decisions(member_dir)?.as_bytes()) != proposal.base)
}

pub fn settle(store: &Store, member_dir: &Path, now: &str) -> Result<Outcome> {
    let _lock = store.lock()?;
    settle_locked(store, member_dir, now)
}

/// The caller holds the assistant's state lock.
pub fn settle_locked(store: &Store, member_dir: &Path, now: &str) -> Result<Outcome> {
    use crate::{refresh, text};
    let mut file = match read(store) {
        Ok(None) => return Ok(Outcome::NoFile),
        Ok(Some(file)) => file,
        Err(reason) => return Ok(Outcome::Waits { reason }),
    };
    if let Some(closed) = &file.closed {
        return Ok(Outcome::AlreadyClosed {
            change: file.change,
            closed: closed.r#as,
        });
    }
    if file.answers.len() > 1 {
        return Ok(waits(text::WAITING_MANY));
    }
    if !valid_note(file.answers.first().and_then(|a| a.note.as_deref())) {
        return Ok(waits(text::WAITING_NOTE));
    }
    let proposal = match store.proposal(&file.change) {
        Ok(Some(proposal)) => proposal,
        Ok(None) => return Ok(waits(text::WAITING_UNKNOWN)),
        Err(_) => return Ok(waits(text::WAITING_UNKNOWN)),
    };
    if proposal.base != file.base
        || proposal.summary != file.summary
        || proposal.created != file.drafted
        || store.proposal_path(&proposal.id)? != file.proposal
    {
        return Ok(waits(text::WAITING_MATCH));
    }
    if let Some(approval) = store
        .approvals()?
        .iter()
        .find(|a| a.proposal == file.change)
    {
        close(store, &mut file, closed_as(approval.decision), now)?;
        return Ok(Outcome::Settled {
            change: file.change,
            decision: approval.decision,
        });
    }
    if moved(member_dir, &proposal)? {
        close(store, &mut file, ClosedAs::Superseded, now)?;
        return Ok(Outcome::Superseded {
            change: file.change,
        });
    }
    // An unanswered file still closes above when the change was answered another way or no longer applies.
    let Some(answer) = file.answers.first() else {
        return Ok(Outcome::Open {
            change: file.change,
        });
    };
    let pending = refresh::waiting(store, member_dir)?;
    if !matches!(&pending, Some((p, false)) if p.id == file.change) {
        let waiting = pending.as_ref().map(|(p, _)| p.id.as_str());
        return Ok(Outcome::Waits {
            reason: text::waiting_other(&file.change, waiting),
        });
    }
    let decision = match answer.answer {
        Choice::Approve => Decision::Approved,
        Choice::Decline => Decision::Rejected,
    };
    if refresh::answer_locked(
        store,
        member_dir,
        &file.change,
        decision,
        answer.note.as_deref(),
        now,
    )
    .is_err()
    {
        if moved(member_dir, &proposal)? {
            close(store, &mut file, ClosedAs::Superseded, now)?;
            return Ok(Outcome::Superseded {
                change: file.change,
            });
        }
        return Ok(waits(text::WAITING_RECORD));
    }
    close(store, &mut file, closed_as(decision), now)?;
    Ok(Outcome::Settled {
        change: file.change,
        decision,
    })
}

pub fn show(
    store: &Store,
    member_dir: &Path,
    now: &str,
) -> Result<(Outcome, Option<WaitingChange>)> {
    let _lock = store.lock()?;
    let mut outcome = settle_locked(store, member_dir, now)?;
    // A refused file must never be repaired or replaced by showing the question.
    if matches!(outcome, Outcome::Waits { .. }) {
        return Ok((outcome, None));
    }
    let mut file = read(store).map_err(voice_core::error::Error::Invalid)?;
    if let Some((proposal, false)) = crate::refresh::waiting(store, member_dir)?
        && file.as_ref().is_none_or(|f| f.closed.is_some())
    {
        draft_locked(store, &proposal)?;
        file = read(store).map_err(voice_core::error::Error::Invalid)?;
        if matches!(outcome, Outcome::NoFile) {
            outcome = Outcome::Open {
                change: proposal.id,
            };
        }
    }
    Ok((outcome, file))
}

#[allow(clippy::too_many_arguments)]
pub fn answer(
    store: &Store,
    member_dir: &Path,
    change: &str,
    choice: Choice,
    via: Via,
    note: Option<&str>,
    now: &str,
) -> Result<Outcome> {
    use crate::text;
    use voice_core::error::Error;
    let _lock = store.lock()?;
    let invalid = |check| Error::Invalid(text::waiting_refused(check));
    let mut file = read(store)
        .map_err(Error::Invalid)?
        .ok_or_else(|| invalid(text::WAITING_MISSING))?;
    if file.change != change {
        return Err(invalid(&text::waiting_answered_other(change, &file.change)));
    }
    if let Some(closed) = &file.closed {
        return Err(invalid(&text::waiting_closed(closed.r#as)));
    }
    if !file.answers.is_empty() {
        return Err(invalid(text::WAITING_ANSWERED));
    }
    if !valid_note(note) {
        return Err(invalid(text::WAITING_NOTE));
    }
    let before = file.clone();
    file.answers.push(Answer {
        answer: choice,
        via,
        at: now.into(),
        note: note.map(str::to_owned),
    });
    write(store, &file)?;
    let outcome = settle_locked(store, member_dir, now);
    // An answer settle refuses or fails on is taken back, so nothing changes and the person can answer again.
    if !matches!(
        outcome,
        Ok(Outcome::Settled { .. } | Outcome::Superseded { .. })
    ) {
        write(store, &before)?;
    }
    outcome
}
