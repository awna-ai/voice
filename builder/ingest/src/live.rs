use crate::filters::Filters;
use serde_json::{Map, Value};
use std::{collections::HashSet, path::Path};
use voice_core::{error::Result, member::Member};

pub const MAX_LIVE_BYTES: u64 = 64 * 1024 * 1024;
#[derive(Debug, Default, PartialEq)]
pub struct LiveMined {
    pub records: Vec<Map<String, Value>>,
    pub no_answer: usize,
    pub known: usize,
    pub unreadable: usize,
    pub personal: usize,
    pub secret: usize,
}

use crate::{
    claudeai::utc,
    filters::Kind,
    mine::{fence_folder, outcome, record_id, to_jsonl},
    privacy::privacy,
    private::{list_private, read_private, read_private_optional_at_max, write_private},
    python::py_space,
};
use serde_json::json;
use voice_core::error::Error;

pub fn asked(text: &str) -> String {
    // Lowercase differs from Python casefold for a few letters like ß, so some repeats go unrecognised.
    text.split(py_space)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn history(name: &str) -> bool {
    name.starts_with("decisions-") && name.ends_with(".jsonl") && name != "decisions-live.jsonl"
}

pub fn history_questions(files: &[(String, Vec<u8>)]) -> Result<HashSet<String>> {
    let mut known = HashSet::new();
    for (name, data) in files {
        if !history(name) {
            continue;
        }
        for (i, line) in String::from_utf8_lossy(data).split('\n').enumerate() {
            if line.trim_matches(py_space).is_empty() {
                continue;
            }
            let row: Value = serde_json::from_str(line)
                .map_err(|_| Error::Invalid(format!("{name}: line {} is not JSON", i + 1)))?;
            if row["kind"] == "question"
                && let Some(q) = row["question"].as_str()
            {
                known.insert(asked(q));
            }
        }
    }
    Ok(known)
}

enum Skip {
    NoAnswer,
    Unreadable,
}

fn live_record(
    member: &Member,
    home: &Path,
    line: &Value,
) -> std::result::Result<Map<String, Value>, Skip> {
    let fields = line.as_object().ok_or(Skip::Unreadable)?;
    let string = |key: &str| fields.get(key)?.as_str().filter(|s| !s.is_empty());
    let folder = |key: &str| {
        string(key).filter(|s| {
            s.starts_with('-')
                && s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
    };
    let spelling = folder("fence_folder")
        .map(str::to_owned)
        .or_else(|| fence_folder(string("work")?, home, None));
    let present = |key: &str| string(key).filter(|s| !s.trim_matches(py_space).is_empty());
    let answer = present(&member.answer_field())
        .ok_or(Skip::NoAnswer)?
        .trim_matches(py_space);
    let question = present("question").ok_or(Skip::Unreadable)?;
    let pick_key = member.pick_field();
    let pick = present(&pick_key)
        .ok_or(Skip::Unreadable)?
        .trim_matches(py_space);
    let when = string("timestamp").and_then(utc).ok_or(Skip::Unreadable)?;
    let label = format!("{pick} (Recommended)");
    let (picks, own) = if answer == pick {
        (vec![label.clone()], "")
    } else {
        (vec![], answer)
    };
    let mut r = Map::new();
    r.insert(
        "id".into(),
        record_id("question", "live", &when, question).into(),
    );
    r.insert("kind".into(), "question".into());
    r.insert("timestamp".into(), when.into());
    r.insert("project".into(), "live".into());
    if let Some(s) = spelling {
        r.insert("fence_folder".into(), s.into());
    }
    if let Some(s) = folder("fence_folder_resolved") {
        r.insert("fence_folder_resolved".into(), s.into());
    }
    if let Some(s) = string("compartment") {
        r.insert("compartment".into(), s.into());
    }
    r.insert("header".into(), "".into());
    r.insert("question".into(), question.into());
    r.insert("multiSelect".into(), false.into());
    r.insert("options".into(), json!([{"label":label,"description":""}]));
    r.insert("recommended".into(), label.clone().into());
    r.insert("picks".into(), json!(picks));
    r.insert("own_words".into(), own.into());
    r.insert("notes".into(), "".into());
    r.insert("outcome".into(), outcome(&picks, own, Some(&label)).into());
    r.insert("split".into(), "train".into());
    r.insert(pick_key, label.into());
    Ok(r)
}

pub fn mine_live(
    member: &Member,
    filters: &Filters,
    home: &Path,
    log: &[u8],
    known: &HashSet<String>,
) -> LiveMined {
    let mut m = LiveMined::default();
    for line in String::from_utf8_lossy(log).split('\n') {
        if line.trim_matches(py_space).is_empty() {
            continue;
        }
        let result = serde_json::from_str(line)
            .map_err(|_| Skip::Unreadable)
            .and_then(|v| live_record(member, home, &v));
        match result {
            Err(Skip::NoAnswer) => m.no_answer += 1,
            Err(Skip::Unreadable) => m.unreadable += 1,
            Ok(r)
                if r["question"]
                    .as_str()
                    .is_some_and(|q| known.contains(&asked(q))) =>
            {
                m.known += 1
            }
            Ok(r) => match privacy(filters, &Value::Object(r.clone())) {
                Ok(Some(Kind::Secret)) => m.secret += 1,
                Ok(Some(Kind::Personal)) => m.personal += 1,
                Ok(None) => m.records.push(r),
                Err(_) => m.unreadable += 1,
            },
        }
    }
    fn key(r: &Map<String, Value>) -> (Option<&str>, Option<&str>) {
        (r["timestamp"].as_str(), r["id"].as_str())
    }
    m.records.sort_by(|a, b| key(a).cmp(&key(b)));
    m
}

pub fn live_summary(name: &str, m: &LiveMined) -> String {
    format!(
        "{name}: kept {} answers; skipped {} with no answer from you, {} already in the history, {} unreadable lines\n{name}: dropped {} personal records, {} secret records\n",
        m.records.len(),
        m.no_answer,
        m.known,
        m.unreadable,
        m.personal,
        m.secret
    )
}

pub fn mine_live_state(
    member: &Member,
    filters: &Filters,
    home: &Path,
    name: &str,
) -> Result<Option<LiveMined>> {
    if member.extra.contains_key("compartments") {
        return Err(Error::Invalid(format!(
            "{} keeps history by compartment, and Voice can't read its recorded answers yet.",
            member.name
        )));
    }
    let slug = &member.slug;
    let log = match read_private_optional_at_max(home, slug, None, "live.jsonl", MAX_LIVE_BYTES) {
        Err(Error::Invalid(msg))
            if msg
                == format!(
                    "live.jsonl is too big to read (over {} KiB)",
                    MAX_LIVE_BYTES / 1024
                ) =>
        {
            return Err(Error::Invalid(format!("{name}: the log is over 64 MiB")));
        }
        Ok(None) => return Ok(None),
        Ok(Some(data)) => data,
        Err(e) => return Err(e),
    };
    let mut known = HashSet::new();
    for file in list_private(home, slug)?.into_iter().filter(|s| history(s)) {
        let bytes = read_private(home, slug, &file)?;
        known.extend(history_questions(&[(file, bytes)])?);
    }
    let mined = mine_live(member, filters, home, &log, &known);
    write_private(
        home,
        slug,
        "decisions-live.jsonl",
        to_jsonl(&mined.records).as_bytes(),
    )?;
    Ok(Some(mined))
}
