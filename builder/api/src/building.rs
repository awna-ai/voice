//! Building, spending and the interview at the app boundary. Raw errors never cross it.
use crate::{
    assistants::{claude_message, home},
    chosen,
    dto::*,
    history::{BUSY, FIND, PERMISSION, busy, count, failure, locked, readable},
};
use serde_json::{Map, Value, json};
use std::{
    collections::{HashMap, HashSet},
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::SystemTime,
};
use voice_agent::{
    claude,
    guard::Guard,
    ledger::{Cap, Session, local_day},
    text as agent_text,
};
use voice_build::{build, interview, report, run, text};
use voice_core::ceilings::Ceilings;
use voice_core::{
    assistants,
    error::Error,
    member::{Member, ProviderChoice, provider_choice},
};
use voice_ingest::{corpus::read_records, filters::Filters, mine::to_jsonl, private};
use voice_steps::{book::book, input::pretty, round};

type Result<T> = std::result::Result<T, Failure>;
const STOPPED: &str = "Stopped. Your assistant is as it was before this build. What was already finished is kept, so running the build again carries on from there.";
const NOTHING_YET: &str = "There's nothing to build from yet. Read your history and put it together first, in Your history.";
pub(crate) const SETTINGS: &str =
    "Something in this assistant's settings stops the build. Use the voice command to see what.";
const BUILD_FAILED: &str = "The build stopped before it finished, so your assistant is as it was. What it already finished is kept: run the build again to carry on.";
const PRIVATE: &str = "The new version had something in it that looked personal or secret, so nothing was saved and your assistant is as it was. Run the build again to try once more.";
const LIMIT_DAMAGED: &str = "Voice can't read the daily limit saved for this assistant, so it won't spend anything. Set the limit again on Connect Claude.";
const LIMIT_BAD: &str = "Each amount is 0 for no limit, or from $0.01 to $1,000 in whole cents, like 2.50. When both are set, the most one step may use can't be more than the daily limit.";
const LIMIT_SAVE: &str =
    "Voice couldn't save the limit. Check there's space on this computer, then try again.";
const LEDGER: &str = "Voice's record of what this assistant has spent can't be read, so it won't spend anything more. Use the voice command to see what's wrong.";
const BUILD_SAVE: &str =
    "Voice couldn't save your assistant. Check there's space on this computer, then try again.";
const ENOUGH: &str =
    "Your history already holds enough answers to build from, and no kind of decision is thin.";
const ALREADY_DRAFTED: &str =
    "Your questions are already drafted. Answer them, or draft different ones.";
fn draft_failed(who: &str) -> String {
    format!(
        "{} drafted questions that didn't fit, twice, so none were saved. Try again.",
        voice_agent::text::sentence_start(who)
    )
}
const NO_QUESTIONS: &str = "Draft the questions first.";
const ANSWER_BAD: &str = "Voice couldn't keep that answer. Close it and open it again.";
const NO_ANSWERS: &str = "Answer at least one question first.";
const ALL_LEFT_OUT: &str = "Every answer looked personal or secret, so none was kept. Answer without names or private details, then try again.";
const ANSWERS_SAVE: &str =
    "Voice couldn't save your answers. Check there's space on this computer, then try again.";
const CORPUS: &str = "decisions.jsonl";
const LETTERS: [&str; 4] = ["A", "B", "C", "D"];
fn cap_reached(spent: f64, cap: f64) -> String {
    format!(
        "Today's spending limit for this assistant is reached: about ${spent:.2} of ${cap:.2}, as Claude Code estimates it. Run the build again tomorrow to carry on."
    )
}

#[derive(Default)]
pub struct Builds {
    running: Mutex<HashMap<String, Arc<AtomicBool>>>,
}
impl Builds {
    pub fn new() -> Self {
        Self::default()
    }
    fn register(&self, slug: &str) -> Result<Running<'_>> {
        let mut running = self.running.lock().unwrap_or_else(|p| p.into_inner());
        if running.contains_key(slug) {
            return Err(failure(BUSY));
        }
        let stop = Arc::new(AtomicBool::new(false));
        running.insert(slug.into(), Arc::clone(&stop));
        Ok(Running {
            builds: self,
            slug: slug.into(),
            stop,
        })
    }
}
pub fn builds() -> &'static Builds {
    static BUILDS: OnceLock<Builds> = OnceLock::new();
    BUILDS.get_or_init(Builds::new)
}
struct Running<'a> {
    builds: &'a Builds,
    slug: String,
    stop: Arc<AtomicBool>,
}
impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.builds
            .running
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&self.slug);
    }
}
pub(crate) fn open(home: &Path, slug: &str, subscription: bool) -> Result<Session> {
    let cap = Cap::load(home, slug)
        .map_err(|_| failure(LIMIT_DAMAGED))?
        .for_sign_in(subscription);
    open_with(home, slug, cap)
}
fn open_with(home: &Path, slug: &str, cap: Cap) -> Result<Session> {
    Session::open_existing(home, slug, cap).map_err(|e| match e {
        Error::Invalid(message) if message == private::BUSY => busy(home, slug),
        Error::Io { source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
            failure(PERMISSION)
        }
        _ => failure(BUILD_SAVE),
    })
}
pub(crate) fn spend(session: &Session, subscription: bool) -> Result<Spend> {
    Ok(Spend {
        usage: if subscription {
            Some(agent_text::usage(
                session.used_today().map_err(|_| failure(LEDGER))?,
            ))
        } else {
            None
        },
        spent_usd: session.spent_today().map_err(|_| failure(LEDGER))?,
        daily_cap_usd: session.cap().daily_usd(),
    })
}
/// Own-machines errors pass through because those calls run past Claude Code's spending limit.
pub(crate) fn call_failure(error: Error, session: &Session, fallback: &str) -> Failure {
    match session.spent_today() {
        Ok(spent)
            if !session.last_call_on_own_machines() && session.cap().budget_for(spent).is_err() =>
        {
            failure(&cap_reached(spent, session.cap().daily_usd()))
        }
        Err(_) => failure(LEDGER),
        _ => {
            if let Error::Invalid(message) = &error
                && text::is_misfit(message)
            {
                return failure(message);
            }
            let message = claude_message(error);
            if message == agent_text::FAILED {
                failure(fallback)
            } else {
                failure(&message)
            }
        }
    }
}
pub fn build_assistant_in(
    builds: &Builds,
    home: &Path,
    path: Option<&OsStr>,
    fallbacks: &[PathBuf],
    request: BuildRequest,
    progress: &mut dyn FnMut(BuildProgress),
) -> Result<BuildDone> {
    let dir = assistants::assistant_dir(home, &request.slug).map_err(|_| failure(FIND))?;
    let running = builds.register(&request.slug)?;
    let member = readable(home, &request.slug)?;
    if private::read_private_optional(home, &request.slug, CORPUS)
        .map_err(|_| failure(SETTINGS))?
        .is_none()
    {
        return Err(failure(NOTHING_YET));
    }
    let prepared = run::prepare(&member, &dir, home, CORPUS).map_err(|_| failure(SETTINGS))?;
    let found = chosen::find(home, path, fallbacks, &member, SETTINGS)?
        .with_stop(Arc::clone(&running.stop));
    let subscription = found
        .check(home)
        .map_err(|error| chosen::problem(error, SETTINGS))?;
    let guard = Guard::new(
        found.providers(),
        Ceilings::for_member(&member).map_err(|_| failure(SETTINGS))?,
    );
    let session = if request.no_limit {
        open_with(
            home,
            &request.slug,
            Cap::new(0.0, 0.0).map_err(|_| failure(LIMIT_BAD))?,
        )?
    } else {
        open(home, &request.slug, subscription)?
    };
    if !crate::read_consent(home, &request.slug).agreed {
        return Err(failure(PERMISSION));
    }
    let mut last_spend = Spend {
        usage: None,
        spent_usd: 0.0,
        daily_cap_usd: session.cap().daily_usd(),
    };
    let mut last_steps = ReadProgress { done: 0, total: 0 };
    let built = {
        let mut send = |p: build::Progress<'_>| {
            last_steps = ReadProgress {
                done: count(p.done),
                total: count(p.total),
            };
            if let Ok(now) = spend(&session, subscription) {
                last_spend = now;
            }
            progress(BuildProgress {
                line: p.line.into(),
                spend: last_spend.clone(),
                steps: Some(last_steps.clone()),
            });
        };
        build::build(
            &guard,
            &session,
            home,
            &prepared.inputs(&member, CORPUS, found.default_model()),
            &mut send,
        )
    }
    .map_err(|error| {
        if running.stop.load(Ordering::SeqCst) {
            failure(STOPPED)
        } else if matches!(&error, Error::Invalid(message) if message == text::NOTHING_TO_BUILD) {
            failure(NOTHING_YET)
        } else {
            call_failure(error, &session, BUILD_FAILED)
        }
    })?;
    progress(BuildProgress {
        line: text::CHECKING.into(),
        spend: last_spend.clone(),
        steps: Some(last_steps),
    });
    let checked = run::check(&member, &prepared, &built, found.default_model())
        .map_err(|_| failure(PRIVATE))?;
    if running.stop.load(Ordering::SeqCst) {
        return Err(failure(STOPPED));
    }
    run::save(&member, &dir, home, checked).map_err(|_| failure(BUILD_SAVE))?;
    Ok(BuildDone {
        answered: count(prepared.answered),
        held_out: count(built.held),
        tested: built.backtest.is_some(),
        spend: spend(&session, subscription).unwrap_or(last_spend),
    })
}
pub fn stop_build_in(builds: &Builds, request: SlugRequest) -> Result<()> {
    if let Some(stop) = builds
        .running
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&request.slug)
    {
        stop.store(true, Ordering::SeqCst);
    }
    Ok(())
}
pub fn spend_today_in(
    home: &Path,
    path: Option<&OsStr>,
    fallbacks: &[PathBuf],
    request: SlugRequest,
) -> Result<Spend> {
    let member = readable(home, &request.slug)?;
    let subscription = matches!(
        provider_choice(&member),
        None | Some(ProviderChoice::ClaudeCode)
    ) && claude::SUBSCRIPTION_OFFERED
        && claude::find_in(home, path, fallbacks)
            .and_then(|claude| claude.status(home))
            .is_ok_and(|status| status.subscription);
    spend(&open(home, &request.slug, subscription)?, subscription)
}
fn object(home: &Path, slug: &str, name: &str) -> Option<Map<String, Value>> {
    let bytes = private::read_private_optional(home, slug, name).ok()??;
    serde_json::from_slice::<Value>(&bytes)
        .ok()?
        .as_object()
        .cloned()
}
fn questions(home: &Path, slug: &str, form: interview::Form) -> Option<Map<String, Value>> {
    object(home, slug, form.questions_file()).filter(|q| round::check_questions(q).is_ok())
}
fn answers(home: &Path, slug: &str, form: interview::Form) -> Option<Map<String, Value>> {
    let file = object(home, slug, form.answers_file())?;
    let rows = file.get("answers")?.as_object()?;
    for (n, row) in rows {
        n.parse::<u32>().ok()?;
        row.as_object()?;
        if let Some(pick) = row.get("pick")
            && !pick.is_string()
            && !pick
                .as_array()
                .is_some_and(|a| a.iter().all(Value::is_string))
        {
            return None;
        }
        if row.get("own_words").is_some_and(|w| !w.is_string()) {
            return None;
        }
    }
    Some(file)
}
fn answered(home: &Path, slug: &str) -> Result<usize> {
    private::read_private_optional(home, slug, CORPUS)
        .map_err(|_| failure(SETTINGS))?
        .map(|bytes| {
            read_records(CORPUS, &bytes)
                .map(|r| interview::answered(&r))
                .map_err(|_| failure(SETTINGS))
        })
        .unwrap_or(Ok(0))
}
fn form(home: &Path, slug: &str) -> Result<interview::Form> {
    Ok(interview::Form::for_answered(answered(home, slug)?))
}
fn interview_weights(
    home: &Path,
    member: &Member,
    form: interview::Form,
) -> Result<Vec<(String, Option<usize>)>> {
    let book = book(member).map_err(|_| failure(SETTINGS))?;
    let report = report::read(home, &member.slug).ok().flatten();
    let weights =
        interview::weights_from_report(&book, report.as_ref()).map_err(|_| failure(SETTINGS))?;
    Ok(if form == interview::Form::Short {
        interview::thin_kinds(&weights)
    } else {
        weights
    })
}
fn status(home: &Path, member: &Member) -> Result<InterviewStatus> {
    let slug = &member.slug;
    let form = form(home, slug)?;
    let questions = questions(home, slug, form)
        .map(|file| {
            file["questions"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|q| InterviewQuestion {
                    n: count(
                        q["n"]
                            .as_u64()
                            .unwrap_or(0)
                            .try_into()
                            .unwrap_or(usize::MAX),
                    ),
                    kind: q["header"].as_str().unwrap_or("").into(),
                    question: q["question"].as_str().unwrap_or("").into(),
                    multi_select: q["multiSelect"].as_bool().unwrap_or(false),
                    recommended: q["recommended"].as_str().map(str::to_owned),
                    options: q["options"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .zip(LETTERS)
                        .map(|(o, letter)| InterviewOption {
                            letter: letter.into(),
                            label: o["label"].as_str().unwrap_or("").into(),
                            description: o["description"].as_str().unwrap_or("").into(),
                        })
                        .collect(),
                })
                .collect()
        })
        .unwrap_or_default();
    let mut answers: Vec<_> = answers(home, slug, form)
        .map(|file| {
            file["answers"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(n, a)| InterviewAnswer {
                    n: n.parse().unwrap_or(0),
                    picks: match &a["pick"] {
                        Value::String(s) => vec![s.clone()],
                        Value::Array(a) => a
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect(),
                        _ => vec![],
                    },
                    own_words: a["own_words"].as_str().unwrap_or("").into(),
                })
                .collect()
        })
        .unwrap_or_default();
    answers.sort_by_key(|a| a.n);
    Ok(InterviewStatus {
        thin_kinds: if form == interview::Form::Short {
            interview_weights(home, member, form)?
                .into_iter()
                .map(|(kind, _)| kind)
                .collect()
        } else {
            vec![]
        },
        answered: count(answered(home, slug)?),
        thin_below: count(interview::THIN_BELOW),
        questions,
        answers,
        kept: private::read_private_optional(home, slug, form.out())
            .map_err(|_| failure(SETTINGS))?
            .is_some(),
    })
}
pub fn interview_status_in(home: &Path, request: SlugRequest) -> Result<InterviewStatus> {
    status(home, &readable(home, &request.slug)?)
}
fn can_draft(home: &Path, member: &Member, replace: bool) -> Result<()> {
    let slug = &member.slug;
    let form = form(home, slug)?;
    if form == interview::Form::Short && interview_weights(home, member, form)?.is_empty() {
        return Err(failure(ENOUGH));
    }
    if !replace && questions(home, slug, form).is_some() {
        return Err(failure(ALREADY_DRAFTED));
    }
    Ok(())
}
pub fn draft_interview_in(
    home: &Path,
    path: Option<&OsStr>,
    fallbacks: &[PathBuf],
    request: DraftInterviewRequest,
) -> Result<InterviewStatus> {
    let member = readable(home, &request.slug)?;
    can_draft(home, &member, request.replace)?;
    let book = book(&member).map_err(|_| failure(SETTINGS))?;
    let chosen = chosen::choose(home, path, fallbacks, &member, SETTINGS)?;
    let guard = Guard::new(
        chosen.providers(),
        Ceilings::for_member(&member).map_err(|_| failure(SETTINGS))?,
    );
    let session = open(home, &request.slug, chosen.subscription)?;
    if !crate::read_consent(home, &request.slug).agreed {
        return Err(failure(PERMISSION));
    }
    can_draft(home, &member, request.replace)?;
    let form = form(home, &request.slug)?;
    let weights = interview_weights(home, &member, form)?;
    let drafted = interview::draft(
        form,
        &guard,
        &session,
        chosen.default_model(),
        &book,
        &weights,
    )
    .map_err(|e| {
        let who = guard
            .route(interview::SOURCES)
            .map_or(voice_agent::claude::SHORT_NAME, |p| p.short_name());
        call_failure(e, &session, &draft_failed(who))
    })?;
    if request.replace {
        private::remove_private(home, &request.slug, form.answers_file())
            .map_err(|_| failure(ANSWERS_SAVE))?;
    }
    private::write_private(
        home,
        &request.slug,
        form.questions_file(),
        pretty(&Value::Object(drafted)).as_bytes(),
    )
    .map_err(|_| failure(ANSWERS_SAVE))?;
    status(home, &member)
}
pub fn save_interview_answers_in(
    home: &Path,
    request: InterviewAnswersRequest,
) -> Result<InterviewStatus> {
    if request.answers.len() > interview::COUNT
        || request.answers.iter().any(|answer| answer.picks.len() > 4)
    {
        return Err(failure(ANSWER_BAD));
    }
    let (member, _lock) = locked(home, &request.slug)?;
    let form = form(home, &request.slug)?;
    let questions = questions(home, &request.slug, form).ok_or_else(|| failure(NO_QUESTIONS))?;
    let mut seen = HashSet::new();
    let mut kept = Map::new();
    for answer in request.answers {
        let q = questions["questions"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|q| q["n"].as_u64() == Some(u64::from(answer.n)))
            .ok_or_else(|| failure(ANSWER_BAD))?;
        let options = q["options"].as_array().map_or(0, Vec::len);
        let multi = q["multiSelect"].as_bool().unwrap_or(false);
        if !seen.insert(answer.n)
            || answer.own_words.chars().count() > 2000
            || answer.picks.len() > options
            || answer.picks.iter().collect::<HashSet<_>>().len() != answer.picks.len()
            || (!multi && answer.picks.len() > 1)
            || answer
                .picks
                .iter()
                .any(|p| !LETTERS[..options].contains(&p.as_str()))
        {
            return Err(failure(ANSWER_BAD));
        }
        if answer.picks.is_empty() && answer.own_words.trim().is_empty() {
            continue;
        }
        let pick = if multi {
            json!(answer.picks)
        } else {
            answer.picks.first().map_or(Value::Null, |p| json!(p))
        };
        let mut row = json!({"own_words": answer.own_words});
        if !pick.is_null() {
            row["pick"] = pick;
        }
        kept.insert(answer.n.to_string(), row);
    }
    let file = json!({"answered": local_day(SystemTime::now()), "answers": kept});
    let filters = Filters::compile(&member.filters).map_err(|_| failure(SETTINGS))?;
    round::round(
        &member,
        &filters,
        form.step(),
        &questions,
        file.as_object().expect("object"),
        false,
    )
    .map_err(|_| failure(ANSWER_BAD))?;
    private::write_private(
        home,
        &request.slug,
        form.answers_file(),
        pretty(&file).as_bytes(),
    )
    .map_err(|_| failure(ANSWERS_SAVE))?;
    status(home, &member)
}
pub fn keep_interview_answers_in(home: &Path, request: SlugRequest) -> Result<InterviewKept> {
    let (member, _lock) = locked(home, &request.slug)?;
    let form = form(home, &request.slug)?;
    let questions = questions(home, &request.slug, form).ok_or_else(|| failure(NO_QUESTIONS))?;
    let answers = answers(home, &request.slug, form)
        .filter(|a| a["answers"].as_object().is_some_and(|a| !a.is_empty()))
        .ok_or_else(|| failure(NO_ANSWERS))?;
    let filters = Filters::compile(&member.filters).map_err(|_| failure(SETTINGS))?;
    let kept =
        interview::answer(form, &member, &filters, &questions, &answers).map_err(|e| match e {
            Error::Invalid(message) if message == text::NO_ANSWERS => failure(NO_ANSWERS),
            Error::Invalid(message) if message == text::ALL_LEFT_OUT => failure(ALL_LEFT_OUT),
            _ => failure(ANSWER_BAD),
        })?;
    private::write_private(
        home,
        &request.slug,
        form.out(),
        to_jsonl(&kept.records).as_bytes(),
    )
    .map_err(|_| failure(ANSWERS_SAVE))?;
    Ok(InterviewKept {
        kept: count(kept.records.len()),
        unanswered: count(kept.unanswered),
        private_left_out: count(kept.personal.saturating_add(kept.secret)),
    })
}
pub fn build_assistant(
    request: BuildRequest,
    progress: &mut dyn FnMut(BuildProgress),
) -> Result<BuildDone> {
    let home = home(FIND)?;
    build_assistant_in(
        builds(),
        &home,
        std::env::var_os("PATH").as_deref(),
        &claude::fallbacks(&home),
        request,
        progress,
    )
}
pub fn stop_build(request: SlugRequest) -> Result<()> {
    stop_build_in(builds(), request)
}
pub fn spend_today(request: SlugRequest) -> Result<Spend> {
    let home = home(FIND)?;
    spend_today_in(
        &home,
        std::env::var_os("PATH").as_deref(),
        &claude::fallbacks(&home),
        request,
    )
}
pub fn interview_status(request: SlugRequest) -> Result<InterviewStatus> {
    interview_status_in(&home(FIND)?, request)
}
pub fn draft_interview(request: DraftInterviewRequest) -> Result<InterviewStatus> {
    let home = home(FIND)?;
    draft_interview_in(
        &home,
        std::env::var_os("PATH").as_deref(),
        &claude::fallbacks(&home),
        request,
    )
}
pub fn save_interview_answers(request: InterviewAnswersRequest) -> Result<InterviewStatus> {
    save_interview_answers_in(&home(FIND)?, request)
}
pub fn keep_interview_answers(request: SlugRequest) -> Result<InterviewKept> {
    keep_interview_answers_in(&home(FIND)?, request)
}

pub fn spending_limit_in(home: &Path, request: SlugRequest) -> Result<SpendingLimit> {
    readable(home, &request.slug)?;
    let cap = Cap::load(home, &request.slug).map_err(|_| failure(LIMIT_DAMAGED))?;
    Ok(SpendingLimit {
        daily_usd: cap.daily_usd(),
        call_usd: cap.call_usd(),
    })
}
pub fn set_spending_limit_in(home: &Path, request: SpendingLimitRequest) -> Result<SpendingLimit> {
    set_spending_limit_after(home, request, &mut || {})
}
fn set_spending_limit_after(
    home: &Path,
    request: SpendingLimitRequest,
    between: &mut dyn FnMut(),
) -> Result<SpendingLimit> {
    readable(home, &request.slug)?;
    let cap = Cap::new(request.daily_usd, request.call_usd).map_err(|_| failure(LIMIT_BAD))?;
    between();
    let _lock = private::lock_existing_state(home, &request.slug).map_err(|e| match e {
        Error::Invalid(message) if message == private::BUSY => busy(home, &request.slug),
        Error::Io { source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
            failure(PERMISSION)
        }
        _ => failure(LIMIT_SAVE),
    })?;
    if !crate::read_consent(home, &request.slug).agreed {
        return Err(failure(PERMISSION));
    }
    cap.save(home, &request.slug)
        .map_err(|_| failure(LIMIT_SAVE))?;
    Ok(SpendingLimit {
        daily_usd: cap.daily_usd(),
        call_usd: cap.call_usd(),
    })
}
pub fn spending_limit(request: SlugRequest) -> Result<SpendingLimit> {
    spending_limit_in(&home(FIND)?, request)
}
pub fn set_spending_limit(request: SpendingLimitRequest) -> Result<SpendingLimit> {
    set_spending_limit_in(&home(FIND)?, request)
}

#[cfg(test)]
mod limit_tests {
    use super::*;
    use std::fs;
    use voice_agent::{
        guard::Sealed,
        provider::{Brief, Provider, Reach, Reply},
    };
    use voice_core::ceilings::Source;

    #[test]
    fn call_failure_shows_an_own_machines_error_past_the_daily_limit() {
        struct Fake(Reach);
        impl Provider for Fake {
            fn id(&self) -> &'static str {
                "invented"
            }
            fn name(&self) -> &'static str {
                "Invented provider"
            }
            fn short_name(&self) -> &'static str {
                "the invented provider"
            }
            fn default_model(&self) -> &str {
                "model"
            }
            fn reach(&self) -> Reach {
                self.0
            }
            fn call(&self, _: &Session, _: &Sealed) -> voice_core::error::Result<Reply> {
                Err(Error::Invalid("Invented server problem.".into()))
            }
        }

        let home = std::env::temp_dir().join(format!("pb-own-call-failure-{}", std::process::id()));
        fs::create_dir(&home).unwrap();
        let session = Session::open(&home, "wren", Cap::new(20.0, 5.0).unwrap()).unwrap();
        private::write_private(
            &home,
            "wren",
            "runs.jsonl",
            format!(
                "{}\n",
                json!({"day": local_day(SystemTime::now()), "cost_usd": 20.0})
            )
            .as_bytes(),
        )
        .unwrap();
        let schema = json!({"type": "object"});
        let brief = Brief {
            sources: &[Source::CrewFolder, Source::Typed],
            step: "ask",
            system: "Answer the question.",
            prompt: "What comes first?",
            model: "model",
            schema: &schema,
        };
        for (reach, expected) in [
            (Reach::OwnMachines, BUILD_FAILED.to_owned()),
            (Reach::Anthropic, cap_reached(20.0, 20.0)),
        ] {
            let fake = Fake(reach);
            let error = Guard::new(vec![&fake], Ceilings::defaults())
                .call(&session, &brief)
                .unwrap_err();
            assert_eq!(
                call_failure(error, &session, BUILD_FAILED).message,
                expected
            );
        }
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn call_failure_shows_only_recognized_build_misfits() {
        let home = std::env::temp_dir().join(format!("pb-misfit-failure-{}", std::process::id()));
        fs::create_dir(&home).unwrap();
        let session = Session::open(&home, "wren", Cap::default()).unwrap();
        let message = text::misfit(
            "Claude",
            &text::labelling(1, 2),
            "1 label didn't fit the codebook",
            1,
        );
        assert_eq!(
            call_failure(Error::Invalid(message.clone()), &session, BUILD_FAILED).message,
            message
        );
        for message in [
            text::misfit("Claude", &text::labelling(1, 2), "bad\nproblem", 1),
            "untrusted failure".into(),
        ] {
            assert_eq!(
                call_failure(Error::Invalid(message), &session, BUILD_FAILED).message,
                BUILD_FAILED
            );
        }
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn call_failure_checks_the_next_budget_before_reporting_the_daily_limit() {
        let home = std::env::temp_dir().join(format!("pb-call-failure-{}", std::process::id()));
        fs::create_dir(&home).unwrap();
        // Every combination of limits, including a remaining amount below one cent.
        let mut mismatches = Vec::new();
        for (daily, step, spent, reached) in [
            (20.0, 5.0, 15.0, false),
            (20.0, 5.0, 15.01, true),
            (0.0, 5.0, 1500.0, false),
            (20.0, 0.0, 12.344, false),
            (20.0, 0.0, 19.995, true),
            (20.0, 0.0, 20.0, true),
            (0.0, 0.0, 1500.0, false),
        ] {
            let session = Session::open(&home, "wren", Cap::new(daily, step).unwrap()).unwrap();
            private::write_private(
                &home,
                "wren",
                "runs.jsonl",
                format!(
                    "{}\n",
                    json!({"day": local_day(SystemTime::now()), "cost_usd": spent})
                )
                .as_bytes(),
            )
            .unwrap();
            let message = call_failure(
                Error::Invalid("untrusted failure".into()),
                &session,
                BUILD_FAILED,
            )
            .message;
            let expected = if reached {
                cap_reached(spent, daily)
            } else {
                BUILD_FAILED.into()
            };
            if message != expected {
                mismatches.push(format!(
                    "daily={daily}, step={step}, spent={spent}: {message:?} instead of {expected:?}"
                ));
            }
            let misfit = text::misfit(
                "Claude",
                &text::labelling(1, 2),
                "1 label didn't fit the codebook",
                1,
            );
            let message =
                call_failure(Error::Invalid(misfit.clone()), &session, BUILD_FAILED).message;
            let expected = if reached {
                cap_reached(spent, daily)
            } else {
                misfit
            };
            if message != expected {
                mismatches.push(format!(
                    "misfit daily={daily}, step={step}, spent={spent}: {message:?} instead of {expected:?}"
                ));
            }
        }
        fs::remove_dir_all(home).unwrap();
        assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
    }

    fn race(remove_folder: bool) {
        let home = std::env::temp_dir().join(format!(
            "pb-limit-race-{}-{remove_folder}",
            std::process::id()
        ));
        fs::create_dir(&home).unwrap();
        crate::new_assistant_in(
            &home,
            &home.join(".claude"),
            NewAssistantRequest {
                name: "Wren".into(),
                pronouns: "she/her".into(),
                principal: "Robin".into(),
                principal_pronouns: "they/them".into(),
            },
        )
        .unwrap();
        let slug = || SlugRequest {
            slug: "wren".into(),
        };
        crate::agree_consent_in(&home, slug()).unwrap();
        let state = home.join(".claude/state/wren");
        let result = set_spending_limit_after(
            &home,
            SpendingLimitRequest {
                slug: "wren".into(),
                daily_usd: 20.0,
                call_usd: 2.5,
            },
            &mut || {
                if remove_folder {
                    let preview = crate::forget_preview_in(&home, slug()).unwrap();
                    crate::forget_in(
                        &home,
                        ForgetRequest {
                            slug: "wren".into(),
                            files: preview.files,
                        },
                    )
                    .unwrap();
                } else {
                    fs::remove_file(state.join("consent.json")).unwrap();
                }
            },
        );
        let state_exists = state.exists();
        let limit_exists = state.join("limit.json").exists();
        fs::remove_dir_all(home).unwrap();
        assert_eq!(result.unwrap_err().message, PERMISSION);
        assert!(!limit_exists);
        assert_eq!(state_exists, !remove_folder);
    }
    #[test]
    fn limit_refuses_forgetting_between_check_and_lock_without_recreating_state() {
        race(true);
    }
    #[test]
    fn limit_rechecks_consent_under_the_lock() {
        race(false);
    }
}
