//! Private practice rounds and the tests kept from their answers.
use crate::{
    keep,
    record::{Case, Signal},
    schedule::parse_stamp,
    store::Store,
    text,
    waiting::Via,
};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};
use voice_core::{
    error::{Error, Result},
    member::Member,
};
use voice_ingest::{
    filters::Filters,
    private::{Strict, read_private_strict_at_max, write_private_at},
};

pub const FILE: &str = "practice-round.json";
pub const PRACTICE_V1: &str = "voice.practice-round/v1";
const MAX: u64 = 64 * 1024;
static KIND: LazyLock<Regex> = LazyLock::new(|| Regex::new(crate::record::PERSONA).unwrap());
static STAMP: LazyLock<Regex> = LazyLock::new(|| Regex::new(crate::record::TIMESTAMP).unwrap());

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Round {
    pub schema: String,
    pub round: String,
    pub member: String,
    pub drafted: String,
    pub questions: Vec<Question>,
    pub answer: Option<RoundAnswer>,
    pub kept: Vec<u8>,
    pub refused: Vec<u8>,
    pub closed: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    pub n: u8,
    pub kind: String,
    pub question: String,
    pub options: Vec<Choice>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub label: String,
    pub description: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoundAnswer {
    pub via: Via,
    pub at: String,
    pub picks: BTreeMap<u8, char>,
    pub words: BTreeMap<u8, String>,
}
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub kept: usize,
    pub refused: usize,
    pub unanswered: usize,
}

fn invalid(check: &str) -> Error {
    Error::Invalid(text::practice_refused(check))
}
fn kind(name: &str) -> bool {
    name != "other" && KIND.is_match(name)
}
fn plain(s: &str, limit: usize, multiline: bool) -> bool {
    s.chars().count() <= limit
        && !s.chars().any(|c| {
            let hidden = voice_ingest::text::hidden(c)
                || matches!(
                    c,
                    '\u{0600}'..='\u{0605}'
                        | '\u{06dd}'
                        | '\u{070f}'
                        | '\u{0890}'..='\u{0891}'
                        | '\u{08e2}'
                        | '\u{110bd}'
                        | '\u{110cd}'
                        | '\u{13430}'..='\u{13455}'
                        | '\u{1bca0}'..='\u{1bca3}'
                        | '\u{1d173}'..='\u{1d17a}'
                );
            hidden && !(multiline && matches!(c, '\n' | '\t'))
        })
}

fn valid_questions(questions: &[Question]) -> bool {
    (1..=5).contains(&questions.len())
        && questions.iter().enumerate().all(|(i, q)| {
            q.n as usize == i + 1
                && kind(&q.kind)
                && !q.question.trim().is_empty()
                && plain(&q.question, 400, false)
                && (2..=4).contains(&q.options.len())
                && q.options.iter().all(|o| {
                    !o.label.trim().is_empty()
                        && plain(&o.label, 100, false)
                        && plain(&o.description, 300, false)
                })
        })
        && questions
            .iter()
            .map(|q| &q.kind)
            .collect::<BTreeSet<_>>()
            .len()
            == questions.len()
}
fn check_answer(questions: &[Question], a: &RoundAnswer) -> bool {
    (!a.picks.is_empty() || !a.words.is_empty())
        && STAMP.is_match(&a.at)
        && a.picks.iter().all(|(n, c)| {
            questions
                .iter()
                .find(|q| q.n == *n)
                .is_some_and(|q| ('a'..char::from(b'a' + q.options.len() as u8)).contains(c))
                && !a.words.contains_key(n)
        })
        && a.words.iter().all(|(n, s)| {
            questions.iter().any(|q| q.n == *n)
                && !s.trim().is_empty()
                && s == s.trim()
                && plain(s, 2000, true)
        })
}
fn valid_round(r: &Round) -> bool {
    if r.schema != PRACTICE_V1
        || !STAMP.is_match(&r.drafted)
        || r.round != format!("practice-{}", &r.drafted[..10])
        || !valid_questions(&r.questions)
    {
        return false;
    }
    let Some(a) = &r.answer else {
        return r.kept.is_empty() && r.refused.is_empty() && r.closed.is_none();
    };
    let mut seen = BTreeSet::new();
    check_answer(&r.questions, a)
        && r.kept
            .iter()
            .chain(&r.refused)
            .all(|n| (a.picks.contains_key(n) || a.words.contains_key(n)) && seen.insert(n))
        && r.closed
            .as_ref()
            .is_none_or(|s| STAMP.is_match(s) && seen.len() == a.picks.len() + a.words.len())
}
fn write(store: &Store, round: &Round) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(round).expect("practice round serializes");
    if bytes.len() as u64 > MAX {
        return Err(invalid(text::PRACTICE_BIG));
    }
    write_private_at(store.home(), store.slug(), Some("growth"), FILE, &bytes).map(|_| ())
}
pub fn read(store: &Store) -> Result<Option<Round>> {
    let bytes =
        match read_private_strict_at_max(store.home(), store.slug(), Some("growth"), FILE, MAX)
            .map_err(|_| invalid(text::PRACTICE_SHAPE))?
        {
            Strict::Missing => return Ok(None),
            Strict::Link => return Err(invalid(text::PRACTICE_LINK)),
            Strict::NotRegular => return Err(invalid(text::PRACTICE_REGULAR)),
            Strict::Mode(_) => return Err(invalid(text::PRACTICE_MODE)),
            Strict::Owner => return Err(invalid(text::PRACTICE_OWNER)),
            Strict::TooBig => return Err(invalid(text::PRACTICE_BIG)),
            Strict::Bytes(b) => b,
        };
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| invalid(text::PRACTICE_SHAPE))?;
    if !value.is_object() {
        return Err(invalid(text::PRACTICE_SHAPE));
    }
    let r: Round = serde_json::from_value(value).map_err(|_| invalid(text::PRACTICE_SHAPE))?;
    if r.member != store.slug() {
        return Err(invalid(text::PRACTICE_MEMBER));
    }
    if !valid_round(&r) {
        return Err(invalid(text::PRACTICE_SHAPE));
    }
    Ok(Some(r))
}
pub fn waiting(store: &Store) -> Result<Option<Round>> {
    Ok(read(store)?.filter(|r| r.closed.is_none()))
}

/// Near misses first, followed by the largest shares of answers in the person's own words.
pub fn kinds(decisions: &str) -> Vec<String> {
    let mut header = Vec::<String>::new();
    let mut near = Vec::new();
    let mut own = Vec::new();
    for line in decisions.lines() {
        let line = line.trim();
        if !line.starts_with('|') {
            header.clear();
            continue;
        }
        let cells: Vec<String> = line
            .trim_matches('|')
            .split('|')
            .map(|c| c.replace(['*', '`'], "").trim().to_owned())
            .collect();
        if cells.first().is_some_and(|c| c == "Category") {
            header = cells;
            continue;
        }
        if cells.len() != header.len() || cells.first().is_none_or(|c| !kind(c)) {
            continue;
        }
        let cell = |name| {
            header
                .iter()
                .position(|h| h == name)
                .and_then(|i| cells.get(i))
        };
        let count = |name| cell(name).and_then(|s| number(s));
        if let (Some(high), Some(live)) = (cell("High"), cell("Live"))
            && !["yes", "live"].iter().any(|s| live.eq_ignore_ascii_case(s))
            && let Some((h, n)) = high.split_once('/')
            && let (Some(h), Some(n)) = (number(h), number(n))
            && n >= 5
            && (h as u128 + 1) * 10 >= n as u128 * 9
        {
            near.push(cells[0].clone());
        }
        if let (Some(q), Some(w)) = (count("Questions"), count("Own words"))
            && q >= 5
            && w >= 1
        {
            own.push((cells[0].clone(), q, w));
        }
    }
    own.sort_by(|a, b| ((b.2 as u128) * (a.1 as u128)).cmp(&((a.2 as u128) * (b.1 as u128))));
    let mut seen = BTreeSet::new();
    near.into_iter()
        .chain(own.into_iter().map(|(s, _, _)| s))
        .filter(|s| seen.insert(s.clone()))
        .take(5)
        .collect()
}
fn number(s: &str) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        None
    } else {
        s.parse().ok()
    }
}

pub fn open(
    store: &Store,
    drafted: &Map<String, Value>,
    kinds: &[String],
    now: &str,
) -> Result<Round> {
    let _lock = store.lock()?;
    open_locked(store, drafted, kinds, now)
}
/// The caller holds the assistant's state lock.
pub fn open_locked(
    store: &Store,
    drafted: &Map<String, Value>,
    kinds: &[String],
    now: &str,
) -> Result<Round> {
    if waiting(store)?.is_some() {
        return Err(invalid(text::PRACTICE_OPEN));
    }
    // This is the checked interview object; only the fields used by a practice round are copied.
    let questions = drafted
        .get("questions")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid(text::PRACTICE_QUESTIONS))?;
    let mut out = Vec::new();
    for q in questions {
        let shape = || invalid(text::PRACTICE_QUESTIONS);
        let n = q
            .get("n")
            .and_then(Value::as_u64)
            .and_then(|n| u8::try_from(n).ok())
            .ok_or_else(shape)?;
        let string = |key| {
            q.get(key)
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(shape)
        };
        let options = q
            .get("options")
            .and_then(Value::as_array)
            .ok_or_else(shape)?
            .iter()
            .map(|o| {
                let label = o
                    .get("label")
                    .and_then(Value::as_str)
                    .ok_or_else(shape)?
                    .to_owned();
                let description = match o.get("description") {
                    None => String::new(),
                    Some(v) => v.as_str().ok_or_else(shape)?.to_owned(),
                };
                Ok(Choice { label, description })
            })
            .collect::<Result<_>>()?;
        out.push(Question {
            n,
            kind: string("header")?,
            question: string("question")?,
            options,
        });
    }
    if !valid_questions(&out)
        || out.iter().map(|q| &q.kind).ne(kinds.iter())
        || !STAMP.is_match(now)
    {
        return Err(invalid(text::PRACTICE_QUESTIONS));
    }
    let r = Round {
        schema: PRACTICE_V1.into(),
        round: format!("practice-{}", &now[..10]),
        member: store.slug().into(),
        drafted: now.into(),
        questions: out,
        answer: None,
        kept: vec![],
        refused: vec![],
        closed: None,
    };
    write(store, &r)?;
    Ok(r)
}

pub fn answer(
    store: &Store,
    round: &str,
    picks: BTreeMap<u8, char>,
    words: BTreeMap<u8, String>,
    via: Via,
    now: &str,
) -> Result<Round> {
    answer_with(store, round, picks, words, via, now, &mut keep::keep_locked)
}
type Keep<'a> = dyn FnMut(&Store, &Member, &Filters, &[u8], &str) -> Result<keep::Kept> + 'a;

fn answer_with(
    store: &Store,
    round: &str,
    picks: BTreeMap<u8, char>,
    words: BTreeMap<u8, String>,
    via: Via,
    now: &str,
    keep: &mut Keep<'_>,
) -> Result<Round> {
    let _lock = store.lock()?;
    let mut r = read(store)?.ok_or_else(|| invalid(text::PRACTICE_MISSING))?;
    if r.round != round {
        return Err(invalid(text::PRACTICE_OTHER));
    }
    if r.closed.is_some() {
        return Err(invalid(text::PRACTICE_CLOSED));
    }
    let a = RoundAnswer {
        via,
        at: now.into(),
        picks,
        words: words
            .into_iter()
            .map(|(n, s)| (n, s.trim().to_owned()))
            .collect(),
    };
    let filters = Filters::compile(&store.member.filters)?;
    if let Some(stored) = &r.answer {
        if stored.picks == a.picks && stored.words == a.words {
            keep_answers_with(store, &store.member, &filters, now, keep)?;
            return read(store)?.ok_or_else(|| invalid(text::PRACTICE_MISSING));
        }
        return Err(invalid(text::PRACTICE_ANSWERED));
    }
    if !check_answer(&r.questions, &a) {
        return Err(invalid(text::PRACTICE_ANSWERS));
    }
    let before = r.clone();
    r.answer = Some(a);
    write(store, &r)?;
    if let Err(error) = keep_answers_with(store, &store.member, &filters, now, keep) {
        let progress = read(store)?.ok_or_else(|| invalid(text::PRACTICE_MISSING))?;
        if progress.kept.is_empty() && progress.refused.is_empty() {
            write(store, &before)?;
        }
        return Err(error);
    }
    read(store)?.ok_or_else(|| invalid(text::PRACTICE_MISSING))
}
pub fn keep_answers(store: &Store, member: &Member, filters: &Filters, now: &str) -> Result<Kept> {
    let _lock = store.lock()?;
    keep_answers_locked(store, member, filters, now)
}
/// The caller holds the assistant's state lock.
pub fn keep_answers_locked(
    store: &Store,
    member: &Member,
    filters: &Filters,
    now: &str,
) -> Result<Kept> {
    keep_answers_with(store, member, filters, now, &mut keep::keep_locked)
}
fn already_produced_case(
    signals: &[Signal],
    cases: &[Case],
    q: &Question,
    wanted: &str,
    drafted: &str,
) -> bool {
    let Some(drafted) = parse_stamp(drafted) else {
        return false;
    };
    signals.iter().any(|s| {
        s.source.as_deref() == Some("practice-round")
            && s.area == q.kind
            && s.situation == q.question
            && s.wanted == wanted
            && parse_stamp(&s.at).is_some_and(|at| at >= drafted)
            && cases.iter().any(|c| c.from_signals.contains(&s.id))
    })
}
fn keep_answers_with(
    store: &Store,
    member: &Member,
    filters: &Filters,
    now: &str,
    keep: &mut Keep<'_>,
) -> Result<Kept> {
    let Some(mut r) = read(store)? else {
        return Ok(Kept::default());
    };
    let answered = r
        .answer
        .as_ref()
        .map_or(0, |a| a.picks.len() + a.words.len());
    let mut result = Kept {
        unanswered: r.questions.len() - answered,
        ..Kept::default()
    };
    if r.closed.is_some() || r.answer.is_none() {
        return Ok(result);
    }
    if !STAMP.is_match(now) {
        return Err(invalid(text::PRACTICE_ANSWERS));
    }
    let a = r.answer.as_ref().expect("answered round");
    let mut records: Option<(Vec<Signal>, Vec<Case>)> = None;
    for q in &r.questions {
        if r.kept.contains(&q.n) || r.refused.contains(&q.n) {
            continue;
        }
        let (kind, wanted) = if let Some(s) = a.words.get(&q.n) {
            ("instruction", s.clone())
        } else if let Some(c) = a.picks.get(&q.n) {
            let o = &q.options[(*c as u8 - b'a') as usize];
            (
                "pick",
                if o.description.is_empty() {
                    o.label.clone()
                } else {
                    format!("{}: {}", o.label, o.description)
                },
            )
        } else {
            continue;
        };
        let signal = serde_json::to_vec(&json!({"kind":kind,"area":q.kind,"situation":q.question,"wanted":wanted,"source":"practice-round"})).expect("signal serializes");
        match keep::check(store, member, filters, &signal, now) {
            Err(Error::Invalid(_)) => {
                r.refused.push(q.n);
                result.refused += 1;
                write(store, &r)?;
                continue;
            }
            Err(e) => return Err(e),
            Ok(_) => {}
        }
        let (signals, cases) = match &mut records {
            Some(records) => records,
            None => records.insert((store.signals()?, store.case_lines()?)),
        };
        if already_produced_case(signals, cases, q, &wanted, &r.drafted) {
            r.kept.push(q.n);
            result.kept += 1;
            write(store, &r)?;
            continue;
        }
        keep(store, member, filters, &signal, now)?;
        r.kept.push(q.n);
        result.kept += 1;
        write(store, &r)?;
    }
    r.closed = Some(now.into());
    write(store, &r)?;
    Ok(result)
}

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod fixture;

#[cfg(test)]
mod tests {
    use super::*;
    use fixture::{Fixture, NOW};
    use std::{fs, os::unix::fs::PermissionsExt};

    fn answered(store: &Store, picks: BTreeMap<u8, char>, words: BTreeMap<u8, String>) -> Round {
        let drafted = json!({"questions": [
            {"n": 1, "header": "scope", "question": "Choose a first step.",
             "options": [{"label": "Small"}, {"label": "Large"}]},
            {"n": 2, "header": "communication", "question": "How should the plan be shared?",
             "options": [{"label": "Brief"}, {"label": "Detailed"}]}
        ]});
        let mut round = open(
            store,
            drafted.as_object().unwrap(),
            &["scope".into(), "communication".into()],
            NOW,
        )
        .unwrap();
        round.answer = Some(RoundAnswer {
            via: Via::Command,
            at: NOW.into(),
            picks,
            words,
        });
        write(store, &round).unwrap();
        round
    }

    #[test]
    fn a_damaged_case_file_leaves_the_round_open_and_refuses_nothing() {
        let f = Fixture::new();
        let store = Store::open(&f.home, &f.member).unwrap();
        let filters = Filters::compile(&f.member.filters).unwrap();
        let round = answered(
            &store,
            BTreeMap::from([(1, 'a'), (2, 'a')]),
            BTreeMap::new(),
        );
        write_private_at(
            &f.home,
            &f.member.slug,
            Some("growth"),
            "cases.jsonl",
            b"not a case\n",
        )
        .unwrap();

        let error = keep_answers_locked(&store, &f.member, &filters, NOW).unwrap_err();
        assert!(matches!(error, Error::Invalid(_)), "{error}");
        let pending = read(&store).unwrap().unwrap();
        assert_eq!(pending.answer, round.answer);
        assert!(pending.kept.is_empty());
        assert!(pending.refused.is_empty());
        assert!(pending.closed.is_none());
        assert!(store.signals().unwrap().is_empty());

        write_private_at(&f.home, &f.member.slug, Some("growth"), "cases.jsonl", b"").unwrap();
        let result = keep_answers_locked(&store, &f.member, &filters, NOW).unwrap();
        let done = read(&store).unwrap().unwrap();
        assert_eq!(done.kept, [1, 2]);
        assert!(done.refused.is_empty());
        assert_eq!(done.closed.as_deref(), Some(NOW));
        assert_eq!(result.kept, 2);
        assert_eq!(result.refused, 0);
        assert_eq!(store.cases().unwrap().iter().count(), 2);
    }

    #[test]
    fn a_damaged_signal_file_still_refuses_a_refused_answer() {
        let f = Fixture::new();
        let store = Store::open(&f.home, &f.member).unwrap();
        let filters = Filters::compile(&f.member.filters).unwrap();
        let round = answered(
            &store,
            BTreeMap::from([(2, 'a')]),
            BTreeMap::from([(1, "My password is a secret.".into())]),
        );
        write_private_at(
            &f.home,
            &f.member.slug,
            Some("growth"),
            "signals.jsonl",
            b"not a signal\n",
        )
        .unwrap();

        let error = keep_answers_locked(&store, &f.member, &filters, NOW).unwrap_err();
        assert!(matches!(error, Error::Invalid(_)), "{error}");
        let pending = read(&store).unwrap().unwrap();
        assert_eq!(pending.answer, round.answer);
        assert_eq!(pending.refused, [1]);
        assert!(pending.kept.is_empty());
        assert!(pending.closed.is_none());

        write_private_at(
            &f.home,
            &f.member.slug,
            Some("growth"),
            "signals.jsonl",
            b"",
        )
        .unwrap();
        let result = keep_answers_locked(&store, &f.member, &filters, NOW).unwrap();
        let done = read(&store).unwrap().unwrap();
        assert_eq!(done.refused, [1]);
        assert_eq!(done.kept, [2]);
        assert_eq!(done.closed.as_deref(), Some(NOW));
        assert_eq!(result.kept, 1);
        assert_eq!(result.refused, 0);
    }

    #[test]
    fn a_store_error_from_keep_is_returned_not_refused() {
        let f = Fixture::new();
        let store = Store::open(&f.home, &f.member).unwrap();
        let filters = Filters::compile(&f.member.filters).unwrap();
        let round = answered(
            &store,
            BTreeMap::from([(1, 'a'), (2, 'a')]),
            BTreeMap::new(),
        );

        let error = keep_answers_with(&store, &f.member, &filters, NOW, &mut |_, _, _, _, _| {
            Err(Error::Invalid(text::already_kept("sig-2026-03-04-001")))
        })
        .unwrap_err();
        assert!(matches!(error, Error::Invalid(_)), "{error}");
        let pending = read(&store).unwrap().unwrap();
        assert_eq!(pending.answer, round.answer);
        assert!(pending.kept.is_empty());
        assert!(pending.refused.is_empty());
        assert!(pending.closed.is_none());

        let result = keep_answers_locked(&store, &f.member, &filters, NOW).unwrap();
        let done = read(&store).unwrap().unwrap();
        assert_eq!(done.kept, [1, 2]);
        assert!(done.refused.is_empty());
        assert_eq!(done.closed.as_deref(), Some(NOW));
        assert_eq!(result.kept, 2);
        assert_eq!(result.refused, 0);
    }

    #[test]
    fn a_kept_answer_whose_progress_write_fails_is_not_kept_again() {
        let f = Fixture::new();
        let store = Store::open(&f.home, &f.member).unwrap();
        let filters = Filters::compile(&f.member.filters).unwrap();
        let drafted = json!({"questions": [
            {"n": 1, "header": "scope", "question": "Choose a first step.",
             "options": [{"label": "Small"}, {"label": "Large"}]},
            {"n": 2, "header": "communication", "question": "How should the plan be shared?",
             "options": [{"label": "Brief"}, {"label": "Detailed"}]}
        ]});
        let mut round = open(
            &store,
            drafted.as_object().unwrap(),
            &["scope".into(), "communication".into()],
            NOW,
        )
        .unwrap();
        round.answer = Some(RoundAnswer {
            via: Via::Command,
            at: NOW.into(),
            picks: BTreeMap::from([(1, 'a'), (2, 'a')]),
            words: BTreeMap::new(),
        });
        write(&store, &round).unwrap();
        let pending = read(&store).unwrap().unwrap();
        assert_eq!(pending.answer, round.answer);
        assert!(pending.kept.is_empty());

        let mut calls = 0;
        let outcome = keep_answers_with(
            &store,
            &f.member,
            &filters,
            NOW,
            &mut |store, member, filters, signal, now| {
                let kept = keep::keep_locked(store, member, filters, signal, now)?;
                calls += 1;
                if calls == 1 {
                    fs::set_permissions(f.growth(), fs::Permissions::from_mode(0o500)).unwrap();
                }
                Ok(kept)
            },
        );
        fs::set_permissions(f.growth(), fs::Permissions::from_mode(0o700)).unwrap();
        let error = outcome.unwrap_err();
        assert!(matches!(error, Error::Io { .. }), "{error}");
        assert!(read(&store).unwrap().unwrap().kept.is_empty());
        assert_eq!(store.cases().unwrap().iter().count(), 1);

        let result = keep_answers_locked(&store, &f.member, &filters, NOW).unwrap();
        let done = read(&store).unwrap().unwrap();
        assert_eq!(done.kept, [1, 2]);
        assert_eq!(done.closed.as_deref(), Some(NOW));
        assert_eq!(result.kept, 2);
        let cases = store.cases().unwrap();
        assert_eq!(cases.iter().count(), 2);
        for question in &round.questions {
            assert_eq!(
                cases
                    .iter()
                    .filter(|c| c.situation == question.question)
                    .count(),
                1
            );
        }
    }

    #[test]
    fn a_later_round_with_the_same_question_and_answer_is_kept_again() {
        let f = Fixture::new();
        let store = Store::open(&f.home, &f.member).unwrap();
        let drafted = json!({"questions": [
            {"n": 1, "header": "scope", "question": "Choose a first step.",
             "options": [{"label": "Small"}, {"label": "Large"}]},
            {"n": 2, "header": "communication", "question": "How should the plan be shared?",
             "options": [{"label": "Brief"}, {"label": "Detailed"}]}
        ]});
        for now in [NOW, "2026-03-11T15:20:00Z"] {
            let round = open(
                &store,
                drafted.as_object().unwrap(),
                &["scope".into(), "communication".into()],
                now,
            )
            .unwrap();
            let done = answer(
                &store,
                &round.round,
                BTreeMap::from([(1, 'a'), (2, 'a')]),
                BTreeMap::new(),
                Via::Command,
                now,
            )
            .unwrap();
            assert_eq!(done.kept, [1, 2]);
            assert_eq!(done.closed.as_deref(), Some(now));
        }
        let cases = store.cases().unwrap();
        assert_eq!(cases.iter().count(), 4);
        for situation in ["Choose a first step.", "How should the plan be shared?"] {
            assert_eq!(cases.iter().filter(|c| c.situation == situation).count(), 2);
        }
    }

    #[test]
    fn first_answer_preserves_kept_progress_on_second_keep_io_failure() {
        let f = Fixture::new();
        let store = Store::open(&f.home, &f.member).unwrap();
        let drafted = json!({"questions": [
            {"n": 1, "header": "scope", "question": "Choose a first step.",
             "options": [{"label": "Small"}, {"label": "Large"}]},
            {"n": 2, "header": "communication", "question": "How should the plan be shared?",
             "options": [{"label": "Brief"}, {"label": "Detailed"}]}
        ]});
        let round = open(
            &store,
            drafted.as_object().unwrap(),
            &["scope".into(), "communication".into()],
            NOW,
        )
        .unwrap();
        let picks = BTreeMap::from([(1, 'a'), (2, 'a')]);
        let mut calls = 0;
        let error = answer_with(
            &store,
            &round.round,
            picks.clone(),
            BTreeMap::new(),
            Via::Command,
            NOW,
            &mut |store, member, filters, signal, now| {
                calls += 1;
                if calls == 2 {
                    return Err(Error::Io {
                        path: f.growth().join("signals.jsonl"),
                        source: std::io::Error::other("The second keep failed."),
                    });
                }
                keep::keep_locked(store, member, filters, signal, now)
            },
        )
        .unwrap_err();
        assert!(matches!(error, Error::Io { .. }), "{error}");
        assert_eq!(calls, 2);
        let pending = read(&store).unwrap().unwrap();
        assert_eq!(pending.kept, [1]);
        assert!(pending.refused.is_empty());
        assert!(pending.closed.is_none());
        let saved_answer = pending.answer.as_ref().expect("The answer must be saved.");
        assert_eq!(saved_answer.picks, picks);
        assert!(saved_answer.words.is_empty());
        assert_eq!(store.cases().unwrap().iter().count(), 1);

        let done = answer(
            &store,
            &round.round,
            picks,
            BTreeMap::new(),
            Via::Command,
            NOW,
        )
        .unwrap();
        assert_eq!(done.kept, [1, 2]);
        assert!(done.refused.is_empty());
        assert_eq!(done.closed.as_deref(), Some(NOW));
        assert_eq!(done.answer, pending.answer);
        let cases = store.cases().unwrap();
        assert_eq!(cases.iter().count(), 2);
        for question in &round.questions {
            assert_eq!(
                cases
                    .iter()
                    .filter(|c| c.situation == question.question)
                    .count(),
                1
            );
        }
        assert_eq!(store.signals().unwrap().len(), 2);
    }
}
