#[path = "common/waiting_fixture.rs"]
mod fixture;
use fixture::*;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
};
use voice_grow::{practice, waiting::Via};
use voice_ingest::{filters::Filters, private::write_private_at};

fn draft() -> Value {
    json!({"questions":[
        {"n":1,"header":"scope","question":"Choose a first step.","options":[{"label":"Small","description":"Try a quiet exercise."},{"label":"Large"}]},
        {"n":2,"header":"communication","question":"How should the plan be shared?","options":[{"label":"Brief"},{"label":"Detailed"}]}]})
}
fn open(f: &Fixture) -> practice::Round {
    practice::open(
        &f.store(),
        draft().as_object().unwrap(),
        &["scope".into(), "communication".into()],
        NOW,
    )
    .unwrap()
}
fn path(f: &Fixture) -> std::path::PathBuf {
    f.path().with_file_name(practice::FILE)
}
fn write(f: &Fixture, v: &Value) {
    write_private_at(
        &f.home,
        &f.member.slug,
        Some("growth"),
        practice::FILE,
        &serde_json::to_vec(v).unwrap(),
    )
    .unwrap();
}
fn keep(f: &Fixture) -> practice::Kept {
    practice::keep_answers(
        &f.store(),
        &f.member,
        &Filters::compile(&f.member.filters).unwrap(),
        NOW,
    )
    .unwrap()
}
#[test]
fn kinds_respect_edges_live_names_order_and_decoration() {
    let tables = "| Category | High | Medium | Low | Live |\n|---|---|---|---|---|\n| **edge** | `8/10` | — | — | no |\n| below | 7/10 | — | — | no |\n| tiny | 4/4 | — | — | no |\n| yes-row | 9/10 | — | — | YES |\n| live-row | 9/10 | — | — | Live |\n| other | 9/10 | — | — | no |\n| Bad_name | 9/10 | — | — | no |\n\n| Category | Questions | Took rec | Own words |\n|---|---|---|---|\n| slow | 10 | 0 | 2 |\n| **fast** | `5` | 0 | **3** |\n| tie | 10 | 0 | 6 |\n| edge | 5 | 0 | 5 |\n| tiny | 4 | 0 | 4 |\n| none | 5 | 0 | 0 |\n";
    assert_eq!(practice::kinds(tables), ["edge", "fast", "tie", "slow"]);
}
#[test]
fn kinds_cap_five_and_drop_malformed_counts() {
    let mut s = "| Category | High | Medium | Low | Live |\n".to_owned();
    for n in 0..7 {
        s.push_str(&format!("| kind-{n} | 8/10 | — | — | no |\n"));
    }
    assert_eq!(
        practice::kinds(&s),
        ["kind-0", "kind-1", "kind-2", "kind-3", "kind-4"]
    );
    assert!(
        practice::kinds(
            "| Category | Questions | Own words |\n| bad | 5.0 | 1 |\n| nope | 5 | -1 |\n"
        )
        .is_empty()
    );
}
#[test]
fn open_private_and_no_second_open() {
    let f = Fixture::new();
    let round = open(&f);
    assert_eq!(round.round, "practice-2026-03-04");
    assert_eq!(round.questions[1].options[0].description, "");
    assert_eq!(
        fs::metadata(path(&f)).unwrap().permissions().mode() & 0o7777,
        0o600
    );
    let before = fs::read(path(&f)).unwrap();
    assert!(
        practice::open(
            &f.store(),
            draft().as_object().unwrap(),
            &["scope".into(), "communication".into()],
            NOW
        )
        .is_err()
    );
    assert_eq!(fs::read(path(&f)).unwrap(), before);
}
#[test]
fn open_checks_question_set_and_text() {
    for problem in [
        "header",
        "number",
        "missing",
        "options",
        "question-long",
        "label-long",
        "description-long",
        "control",
        "label-control",
        "format",
        "empty",
        "kinds",
    ] {
        let f = Fixture::new();
        let mut d = draft();
        match problem {
            "header" => d["questions"][0]["header"] = "other".into(),
            "number" => d["questions"][1]["n"] = 1.into(),
            "missing" => {
                d["questions"].as_array_mut().unwrap().pop();
            }
            "options" => d["questions"][0]["options"] = json!([]),
            "question-long" => d["questions"][0]["question"] = "x".repeat(401).into(),
            "label-long" => d["questions"][0]["options"][0]["label"] = "x".repeat(101).into(),
            "description-long" => {
                d["questions"][0]["options"][0]["description"] = "x".repeat(301).into()
            }
            "label-control" => d["questions"][0]["options"][0]["label"] = "bad\u{0007}".into(),
            "control" => d["questions"][0]["question"] = "hello\nthere".into(),
            "format" => {
                d["questions"][0]["options"][0]["description"] = "hello\u{200b}there".into()
            }
            "empty" => d["questions"][0]["question"] = " ".into(),
            _ => {}
        }
        let kinds = if problem == "kinds" {
            vec!["other".into(), "communication".into()]
        } else {
            vec!["scope".into(), "communication".into()]
        };
        assert!(
            practice::open(&f.store(), d.as_object().unwrap(), &kinds, NOW).is_err(),
            "{problem}"
        );
        assert!(!path(&f).exists(), "{problem}");
    }
}
#[test]
fn strict_read_leaves_bad_files_unchanged() {
    for problem in [
        "link",
        "mode",
        "round",
        "unknown",
        "big",
        "member",
        "schema",
        "regular",
        "answer-number",
        "question-extra",
        "choice-extra",
        "answer-extra",
        "duplicate",
        "closed",
    ] {
        let f = Fixture::new();
        let mut v = serde_json::to_value(open(&f)).unwrap();
        match problem {
            "round" => v["round"] = "practice-2026-03-05".into(),
            "unknown" => v["extra"] = true.into(),
            "question-extra" => v["questions"][0]["extra"] = true.into(),
            "choice-extra" => v["questions"][0]["options"][0]["extra"] = true.into(),
            "answer-extra" => {
                v["answer"] =
                    json!({"via":"command","at":NOW,"picks":{"1":"a"},"words":{},"extra":true})
            }
            "member" => v["member"] = "other".into(),
            "schema" => v["schema"] = "future".into(),
            "answer-number" => {
                v["answer"] = json!({"via":"command","at":NOW,"picks":{"9":"a"},"words":{}})
            }
            "duplicate" => {
                v["answer"] = json!({"via":"command","at":NOW,"picks":{"1":"a"},"words":{}});
                v["kept"] = json!([1]);
                v["refused"] = json!([1]);
            }
            "closed" => v["closed"] = NOW.into(),
            _ => {}
        }
        write(&f, &v);
        if problem == "link" {
            let target = path(&f).with_file_name("target.json");
            fs::rename(path(&f), &target).unwrap();
            symlink(target, path(&f)).unwrap();
        }
        if problem == "mode" {
            fs::set_permissions(path(&f), fs::Permissions::from_mode(0o640)).unwrap();
        }
        if problem == "big" {
            let mut bytes = fs::read(path(&f)).unwrap();
            bytes.resize(65537, b' ');
            fs::write(path(&f), bytes).unwrap();
        }
        if problem == "regular" {
            fs::remove_file(path(&f)).unwrap();
            fs::create_dir(path(&f)).unwrap();
        }
        let before = fs::read(path(&f)).ok();
        let error = practice::read(&f.store()).unwrap_err().to_string();
        assert!(
            error.contains("left the file as it is"),
            "{problem}: {error}"
        );
        let reason = match problem {
            "link" => "link",
            "mode" => "0600",
            "big" => "64 KiB",
            "regular" => "regular file",
            "member" => "another assistant",
            _ => "expected shape",
        };
        assert!(error.contains(reason), "{problem}: {error}");
        assert_eq!(fs::read(path(&f)).ok(), before);
    }
}
#[test]
fn answer_refuses_bad_inputs_without_changing_file() {
    for problem in [
        "missing",
        "closed",
        "answered",
        "other",
        "letter",
        "number",
        "words-number",
        "empty",
        "long",
        "both",
        "none",
        "control",
        "format",
    ] {
        let f = Fixture::new();
        let r = open(&f);
        let mut v = serde_json::to_value(&r).unwrap();
        let mut picks = BTreeMap::from([(1, 'a')]);
        let mut words = BTreeMap::new();
        match problem {
            "closed" => {
                v["answer"] = json!({"via":"command","at":NOW,"picks":{"1":"a"},"words":{}});
                v["kept"] = json!([1]);
                v["closed"] = NOW.into();
            }
            "answered" => {
                picks.insert(1, 'b');
                v["answer"] = json!({"via":"command","at":NOW,"picks":{"1":"a"},"words":{}})
            }
            "letter" => {
                picks.insert(1, 'c');
            }
            "number" => {
                picks.insert(3, 'a');
            }
            "words-number" => {
                words.insert(3, "A small step.".into());
            }
            "empty" => {
                words.insert(2, "  ".into());
            }
            "long" => {
                words.insert(2, "x".repeat(2001));
            }
            "both" => {
                words.insert(1, "Use a small step.".into());
            }
            "none" => picks.clear(),
            "control" => {
                words.insert(2, "bad\u{0007}".into());
            }
            "format" => {
                words.insert(2, "bad\u{200b}".into());
            }
            _ => {}
        }
        write(&f, &v);
        if problem == "missing" {
            fs::remove_file(path(&f)).unwrap();
        }
        let before = fs::read(path(&f)).ok();
        let error = practice::answer(
            &f.store(),
            if problem == "other" {
                "practice-2026-03-05"
            } else {
                &r.round
            },
            picks,
            words,
            Via::Command,
            NOW,
        )
        .expect_err(problem);
        if problem == "closed" {
            assert!(error.to_string().contains("already closed"), "{error}");
        }
        assert_eq!(fs::read(path(&f)).ok(), before, "{problem}");
    }
}
#[test]
fn answers_keep_correct_signals_close_and_never_repeat() {
    let f = Fixture::new();
    let r = open(&f);
    let r = practice::answer(
        &f.store(),
        &r.round,
        BTreeMap::from([(1, 'a')]),
        BTreeMap::from([(2, "  Share a short note.\nThen ask.\t  ".into())]),
        Via::Command,
        NOW,
    )
    .unwrap();
    assert_eq!(r.kept, [1, 2]);
    assert!(r.refused.is_empty());
    assert_eq!(r.closed.as_deref(), Some(NOW));
    let signals = f.store().signals().unwrap();
    assert_eq!(signals.len(), 3);
    let v = serde_json::to_value(&signals[1]).unwrap();
    assert_eq!(v["kind"], "pick");
    assert_eq!(v["area"], "scope");
    assert_eq!(v["situation"], "Choose a first step.");
    assert_eq!(v["wanted"], "Small: Try a quiet exercise.");
    assert_eq!(v["source"], "practice-round");
    let v = serde_json::to_value(&signals[2]).unwrap();
    assert_eq!(v["kind"], "instruction");
    assert_eq!(v["wanted"], "Share a short note.\nThen ask.");
    let cases = f.store().cases().unwrap();
    assert_eq!(cases.iter().count(), 3);
    assert!(
        cases
            .iter()
            .any(|c| c.expected == "Small: Try a quiet exercise.")
    );
    assert!(practice::waiting(&f.store()).unwrap().is_none());
    let k = keep(&f);
    assert_eq!((k.kept, k.refused, k.unanswered), (0, 0, 0));
    assert_eq!(f.store().signals().unwrap().len(), 3);
    practice::open(
        &f.store(),
        draft().as_object().unwrap(),
        &["scope".into(), "communication".into()],
        "2026-03-05T10:00:00Z",
    )
    .unwrap();
}
#[test]
fn refusal_does_not_stop_other_answers_and_unanswered_is_counted() {
    let f = Fixture::new();
    let r = open(&f);
    let r = practice::answer(
        &f.store(),
        &r.round,
        BTreeMap::from([(2, 'a')]),
        BTreeMap::from([(1, "My password is a secret.".into())]),
        Via::Command,
        NOW,
    )
    .unwrap();
    assert_eq!(r.refused, [1]);
    assert_eq!(r.kept, [2]);
    assert!(r.closed.is_some());
    assert_eq!(f.store().signals().unwrap().last().unwrap().wanted, "Brief");
    let f = Fixture::new();
    let r = open(&f);
    let r = practice::answer(
        &f.store(),
        &r.round,
        BTreeMap::from([(1, 'a')]),
        BTreeMap::new(),
        Via::Command,
        NOW,
    )
    .unwrap();
    assert_eq!(r.kept, [1]);
    assert_eq!(keep(&f).unanswered, 1);
}
#[test]
fn keep_resumes_progress_and_io_failure_takes_answer_back() {
    let f = Fixture::new();
    let r = open(&f);
    let mut v = serde_json::to_value(&r).unwrap();
    v["answer"] = json!({"via":"voice","at":NOW,"picks":{"1":"a","2":"b"},"words":{}});
    v["refused"] = json!([1]);
    write(&f, &v);
    let k = keep(&f);
    assert_eq!((k.kept, k.refused, k.unanswered), (1, 0, 0));
    assert_eq!(f.store().signals().unwrap().len(), 2);
    assert_eq!(
        practice::read(&f.store())
            .unwrap()
            .unwrap()
            .closed
            .as_deref(),
        Some(NOW)
    );
    let f = Fixture::new();
    let r = open(&f);
    let before = fs::read(path(&f)).unwrap();
    let signals = f.path().with_file_name("signals.jsonl");
    fs::set_permissions(&signals, fs::Permissions::from_mode(0o000)).unwrap();
    assert!(
        practice::answer(
            &f.store(),
            &r.round,
            BTreeMap::from([(1, 'a')]),
            BTreeMap::new(),
            Via::Command,
            NOW
        )
        .is_err()
    );
    assert_eq!(fs::read(path(&f)).unwrap(), before);
}

#[test]
fn question_counts_options_and_exact_character_limits() {
    for (questions, options, expected) in [
        (0, 2, false),
        (1, 1, false),
        (1, 2, true),
        (1, 4, true),
        (1, 5, false),
        (5, 2, true),
        (6, 2, false),
    ] {
        let f = Fixture::new();
        let kinds: Vec<String> = (0..questions).map(|i| format!("kind-{i}")).collect();
        let qs: Vec<Value> = kinds.iter().enumerate().map(|(i,k)| json!({"n":i+1,"header":k,"question":"é".repeat(400),"options":(0..options).map(|_| json!({"label":"é".repeat(100),"description":"é".repeat(300)})).collect::<Vec<_>>()})).collect();
        let d = json!({"questions":qs});
        assert_eq!(
            practice::open(&f.store(), d.as_object().unwrap(), &kinds, NOW).is_ok(),
            expected,
            "{questions} questions, {options} options"
        );
    }
    let f = Fixture::new();
    let r = open(&f);
    let r = practice::answer(
        &f.store(),
        &r.round,
        BTreeMap::new(),
        BTreeMap::from([(1, "é".repeat(2000))]),
        Via::Voice,
        NOW,
    )
    .unwrap();
    assert_eq!(r.kept, [1]);
}

#[test]
fn missing_round_and_unanswered_keep_are_harmless() {
    let f = Fixture::new();
    assert!(practice::read(&f.store()).unwrap().is_none());
    assert!(practice::waiting(&f.store()).unwrap().is_none());
    assert_eq!(keep(&f), practice::Kept::default());
    open(&f);
    let before = fs::read(path(&f)).unwrap();
    let k = keep(&f);
    assert_eq!((k.kept, k.refused, k.unanswered), (0, 0, 2));
    assert_eq!(fs::read(path(&f)).unwrap(), before);
}

#[test]
fn answer_uses_the_stores_member_filters() {
    let mut f = Fixture::new();
    f.member.filters.personal = "quiet exercise".into();
    let r = open(&f);
    let r = practice::answer(
        &f.store(),
        &r.round,
        BTreeMap::from([(1, 'a')]),
        BTreeMap::new(),
        Via::Command,
        NOW,
    )
    .unwrap();
    assert_eq!(r.refused, [1]);
    assert!(r.kept.is_empty());
    assert_eq!(f.store().signals().unwrap().len(), 1);
}

#[test]
fn kinds_counts_a_near_miss_with_exactly_five_questions() {
    assert_eq!(
        practice::kinds("| Category | High | Medium | Low | Live |\n| edge | 4/5 | — | — | no |\n"),
        ["edge"]
    );
}

#[test]
fn answer_preserves_partial_refusals_on_io_failure() {
    let f = Fixture::new();
    let r = open(&f);
    let signals = f.path().with_file_name("signals.jsonl");
    fs::set_permissions(&signals, fs::Permissions::from_mode(0o000)).unwrap();
    let error = practice::answer(
        &f.store(),
        &r.round,
        BTreeMap::from([(2, 'a')]),
        BTreeMap::from([(1, "My password is secret.".into())]),
        Via::Command,
        NOW,
    )
    .unwrap_err();
    assert!(
        matches!(error, voice_core::error::Error::Io { .. }),
        "{error}"
    );
    let r = practice::read(&f.store()).unwrap().unwrap();
    assert!(r.answer.is_some());
    assert_eq!(r.refused, [1]);
    assert!(r.closed.is_none());
}

#[test]
fn same_answer_resumes_partial_keep_after_io_failure_without_duplicates() {
    let f = Fixture::new();
    let r = open(&f);
    let r = practice::answer(
        &f.store(),
        &r.round,
        BTreeMap::from([(1, 'a')]),
        BTreeMap::new(),
        Via::Command,
        NOW,
    )
    .unwrap();
    // The first case is already kept. Resume an answered round with a second answer pending.
    let mut v = serde_json::to_value(&r).unwrap();
    v["closed"] = Value::Null;
    v["answer"]["words"] = json!({"2":"Share a short note."});
    write(&f, &v);
    let signals = f.path().with_file_name("signals.jsonl");
    fs::set_permissions(&signals, fs::Permissions::from_mode(0o000)).unwrap();
    let picks = BTreeMap::from([(1, 'a')]);
    let words = BTreeMap::from([(2, "  Share a short note.  ".into())]);
    let error = practice::answer(
        &f.store(),
        &r.round,
        picks.clone(),
        words.clone(),
        Via::Voice,
        "2026-03-04T15:21:00Z",
    )
    .unwrap_err();
    assert!(
        matches!(error, voice_core::error::Error::Io { .. }),
        "{error}"
    );
    let pending = practice::read(&f.store()).unwrap().unwrap();
    assert_eq!(pending.kept, [1]);
    assert!(pending.answer.is_some());
    assert!(pending.closed.is_none());
    fs::set_permissions(&signals, fs::Permissions::from_mode(0o600)).unwrap();
    let done = practice::answer(
        &f.store(),
        &r.round,
        picks,
        words,
        Via::Voice,
        "2026-03-04T15:21:00Z",
    )
    .unwrap();
    assert_eq!(done.kept, [1, 2]);
    assert_eq!(done.closed.as_deref(), Some("2026-03-04T15:21:00Z"));
    assert_eq!(done.answer, pending.answer);
    let signals = f.store().signals().unwrap();
    assert_eq!(signals.len(), 3);
    assert_eq!(
        signals
            .iter()
            .filter(|s| s.situation == "Choose a first step.")
            .count(),
        1
    );
    let cases = f.store().cases().unwrap();
    assert_eq!(cases.iter().count(), 3);
    assert_eq!(
        cases
            .iter()
            .filter(|c| c.situation == "Choose a first step.")
            .count(),
        1
    );
}
