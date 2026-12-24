//! Panels from before they ran on Radio, kept whole in their own folder. Read only.
use crate::{
    room::Room,
    run::{Convened, answer, asked},
    saved::{Detail, RoundDetail, Status, Summary},
    text,
    turns::TurnUsage,
};
use radio_panels::RoundReport;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A saved round with its timings.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimedRound {
    #[serde(flatten)]
    pub report: RoundReport,
    pub duration_s: f64,
    pub elapsed_s: f64,
}

/// A post or a direction kept in the private transcript.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum Entry {
    Post {
        round: u32,
        seat: String,
        text: String,
        block: Option<Box<radio_panels::Block>>,
        malformed: bool,
        error: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        withheld: Vec<String>,
        usage: Option<TurnUsage>,
        at: String,
    },
    Steer {
        round: u32,
        author: String,
        text: String,
        at: String,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedTrajectory {
    #[serde(rename = "D")]
    d: Vec<f64>,
    rounds: u32,
    elapsed_s: f64,
    usage: BTreeMap<String, TurnUsage>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedResult {
    id: String,
    label: String,
    outcome: String,
    kind: String,
    answer: Option<radio_panels::Answer>,
    groups: Vec<radio_panels::Group>,
    dissent: Vec<SavedDissent>,
    trajectory: SavedTrajectory,
}

#[derive(Serialize, Deserialize)]
struct SavedDissent {
    // Panels closed before the protocol moved to radio-panels saved this as `crewmate`.
    #[serde(alias = "crewmate")]
    member: String,
    holdout: bool,
    objections: String,
}

pub(crate) fn status(room: &Room, metadata: &Convened) -> Result<Status, String> {
    room.load_state(metadata)?;
    let saved: Status = room.read_json("status.json")?;
    if !["closed", "paused", "stopped", "failed", "running"].contains(&saved.status.as_str()) {
        return Err(text::READ_STATE.into());
    }
    Ok(saved)
}

pub(crate) fn detail(room: &Room, metadata: Convened) -> Result<Detail, String> {
    let status = status(room, &metadata)?;
    let entries: Vec<Entry> = room.lines("transcript.jsonl")?;
    let timed: Vec<TimedRound> = room.lines("rounds.jsonl")?;
    let mut rounds = Vec::new();
    for TimedRound { report, .. } in timed {
        let mut withheld = BTreeMap::new();
        let mut failed = Vec::new();
        for entry in &entries {
            if let Entry::Post {
                round,
                seat,
                withheld: findings,
                error,
                ..
            } = entry
                && *round == report.round
            {
                if !findings.is_empty() {
                    withheld.insert(seat.clone(), findings.clone());
                }
                if error.is_some() {
                    failed.push(seat.clone());
                }
            }
        }
        rounds.push(RoundDetail {
            round: report.round,
            d: report.d,
            withheld,
            failed,
        });
    }
    let (result, markdown) = if room.exists("result.json")? {
        let result: SavedResult = room.read_json("result.json")?;
        (
            Some(serde_json::to_value(result).map_err(|_| text::READ_STATE)?),
            Some(String::from_utf8(room.read("result.md")?).map_err(|_| text::READ_STATE)?),
        )
    } else {
        (None, None)
    };
    Ok(Detail {
        summary: Summary {
            id: room.id.clone(),
            question: metadata.input.question.clone(),
            read_only: true,
            status,
        },
        convene: metadata,
        rounds,
        left_out: None,
        asked: asked(room)? && answer(room)?.is_none(),
        result,
        markdown,
    })
}
