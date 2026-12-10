//! `voice interview draft|answer` against a stub `claude` on `PATH`, on an invented member.
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};
use voice_core::crew::{NewMember, new_member};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    home: PathBuf,
    member: PathBuf,
    bin: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let home = std::env::temp_dir().join(format!(
            "pb-interview-cli-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&home).unwrap();
        let home = home.canonicalize().unwrap();
        let member = home.join("crew/wren");
        new_member(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../crew/_template"),
            &member,
            &NewMember {
                decisions: voice_core::crew::Decisions::Python,
                name: "Wren",
                pronouns: "she/her",
                principal: "Robin",
                principal_pronouns: "they/them",
                repo_shown: "~/ai",
                date: "2026-10-24",
            },
        )
        .unwrap();
        let bin = home.join("bin");
        fs::create_dir(&bin).unwrap();
        Self { home, member, bin }
    }
    /// A signed-in Claude Code whose model calls print `reply` and count themselves.
    fn signed_in(&self, reply: &str) {
        fs::write(self.bin.join("reply"), reply).unwrap();
        self.stub(
            "here=\"$(cd \"$(dirname \"$0\")\" && pwd -P)\"\ncase \"$1\" in --version) echo '2.1.292 (Claude Code)';; auth) echo '{\"loggedIn\":true,\"authMethod\":\"api_key\"}';; *) cat > \"$here/stdin\"; echo x >> \"$here/calls\"; cat \"$here/reply\";; esac",
        );
    }
    fn stub(&self, body: &str) {
        let program = self.bin.join("claude");
        fs::write(&program, format!("#!/bin/sh\nshift 2\n{body}\n")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fn calls(&self) -> usize {
        fs::read_to_string(self.bin.join("calls"))
            .map(|text| text.lines().count())
            .unwrap_or(0)
    }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_voice"))
            .env("HOME", &self.home)
            .env("PATH", format!("{}:/usr/bin:/bin", self.bin.display()))
            .env_remove("ANTHROPIC_API_KEY")
            .args(args)
            .output()
            .unwrap()
    }
    fn member(&self) -> String {
        self.member.to_str().unwrap().to_owned()
    }
    fn state(&self) -> PathBuf {
        self.home.join(".claude/state/wren")
    }
    fn write_state(&self, name: &str, text: &str) {
        fs::create_dir_all(self.state()).unwrap();
        fs::set_permissions(self.state(), fs::Permissions::from_mode(0o700)).unwrap();
        let path = self.state().join(name);
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.home);
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Twenty questions over the template's kinds of decision.
fn draft() -> Value {
    let kinds = ["scope", "sequencing", "methods", "verification", "go-no-go"];
    let questions: Vec<Value> = (1..=20)
        .map(|n| {
            json!({"n": n, "header": kinds[(n - 1) % kinds.len()], "question": format!("Situation {n}: what first?"),
                   "multiSelect": false, "recommended": "A",
                   "options": [{"label": "Cut it", "description": "Less work"},
                               {"label": "Keep it", "description": "More work"}]})
        })
        .collect();
    json!({"questions": questions})
}

fn ok_reply(output: &Value) -> String {
    json!({"type": "result", "subtype": "success", "is_error": false, "result": "",
           "total_cost_usd": 0.02, "usage": {"input_tokens": 900, "output_tokens": 2000},
           "structured_output": output})
    .to_string()
}

fn corpus(questions: usize) -> String {
    (0..questions)
        .map(|n| {
            format!(
                "{}\n",
                json!({"id": format!("question:{n}"), "kind": "question", "timestamp": "2026-09-01T10:00:00.000Z",
                       "project": "kit", "header": "Scope", "question": "Keep the queue?", "multiSelect": false,
                       "options": [{"label": "Yes", "description": ""}, {"label": "No", "description": ""}],
                       "recommended": null, "picks": ["Yes"], "own_words": "", "notes": "",
                       "outcome": "no_rec", "split": "train", "wren_pick": null})
            )
        })
        .collect()
}

#[test]
fn draft_asks_nothing_when_the_history_is_not_thin() {
    let f = Fixture::new();
    f.signed_in(&ok_reply(&draft()));
    f.write_state("decisions.jsonl", &corpus(150));
    f.write_state("report.json", &long_history_report(false));
    f.write_state("interview-short-questions.json", &short_draft().to_string());
    let out = f.run(&["interview", "draft", &f.member()]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(
        text(&out.stdout),
        "Your history already holds 150 answered questions, enough to build from, and no kind of decision is thin.\n"
    );
    assert_eq!(f.calls(), 0);
    assert!(!f.state().join("runs.jsonl").exists());
    assert!(!f.state().join("interview-questions.json").exists());
}

#[test]
fn draft_saves_twenty_questions_for_a_thin_history() {
    let f = Fixture::new();
    f.signed_in(&ok_reply(&draft()));
    f.write_state("decisions.jsonl", &corpus(3));
    let out = f.run(&["interview", "draft", &f.member()]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(f.calls(), 1);
    let saved = f.state().join("interview-questions.json");
    assert_eq!(
        fs::metadata(&saved).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let file: Value = serde_json::from_str(&fs::read_to_string(&saved).unwrap()).unwrap();
    assert_eq!(file["questions"].as_array().unwrap().len(), 20);
    assert_eq!(file["questions"][0]["header"], "scope");
    let member = f.member();
    assert_eq!(
        text(&out.stdout),
        format!(
            "{}\nsaved to ~/.claude/state/wren/interview-questions.json\n{}\n{}\n",
            voice_build::text::drafted(20, false),
            voice_build::text::swap(&member),
            voice_agent::text::spend(0.02, 50.0)
        )
    );
}

#[test]
fn draft_never_replaces_waiting_questions_unless_asked() {
    let f = Fixture::new();
    f.signed_in(&ok_reply(&draft()));
    f.write_state("interview-questions.json", "{\"questions\": []}\n");
    let out = f.run(&["interview", "draft", &f.member()]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        format!("voice: {}\n", voice_build::text::ALREADY_DRAFTED)
    );
    assert_eq!(f.calls(), 0);
    let out = f.run(&["interview", "draft", &f.member(), "--replace"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(f.calls(), 1);
}

#[test]
fn draft_says_how_to_sign_in_and_spends_nothing() {
    let f = Fixture::new();
    f.stub("case \"$1\" in --version) echo '2.1.292 (Claude Code)';; auth) echo '{\"loggedIn\":false}';; *) echo x >> \"$(dirname \"$0\")/calls\";; esac");
    let out = f.run(&["interview", "draft", &f.member()]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        format!("voice: {}\n", voice_agent::text::SIGNED_OUT)
    );
    assert_eq!(f.calls(), 0);
    assert!(!f.state().join("interview-questions.json").exists());
}

#[test]
fn draft_weights_by_an_earlier_builds_labels() {
    let f = Fixture::new();
    f.signed_in(&ok_reply(&draft()));
    f.write_state("decisions.jsonl", &corpus(2));
    f.write_state(
        "labels.json",
        "{\"question:0\": {\"category\": \"scope\"}, \"question:1\": {\"category\": \"scope\"}}",
    );
    let out = f.run(&["interview", "draft", &f.member(), "--labels", "labels.json"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(
        text(&out.stdout).starts_with(&voice_build::text::drafted(20, true)),
        "{}",
        text(&out.stdout)
    );
    let asked = fs::read_to_string(f.bin.join("stdin")).unwrap();
    assert!(
        asked.contains("- sequencing: 0 past decisions\n"),
        "{asked}"
    );
    assert!(asked.contains("- scope: 2 past decisions\n"), "{asked}");
}

#[test]
fn answer_keeps_the_answers_as_training_and_merge_picks_them_up() {
    let f = Fixture::new();
    f.signed_in(&ok_reply(&draft()));
    let out = f.run(&["interview", "draft", &f.member()]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    f.write_state(
        "interview-answers.json",
        "{\"answered\": \"2026-10-24\", \"answers\": {\"1\": {\"pick\": \"A\"}, \"2\": {\"own_words\": \"Wait a week\"}}}",
    );
    let out = f.run(&[
        "interview",
        "answer",
        &f.member(),
        "--answers",
        "interview-answers.json",
    ]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let member = f.member();
    assert_eq!(
        text(&out.stdout),
        format!(
            "kept 2 interview answers, always for training; 18 unanswered\nleft out 0 that looked personal and 0 that looked secret\nsaved to ~/.claude/state/wren/decisions-interview.jsonl\n{}\n",
            voice_build::text::merge_next(&member)
        )
    );
    let saved = f.state().join("decisions-interview.jsonl");
    assert_eq!(
        fs::metadata(&saved).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let lines: Vec<Value> = fs::read_to_string(&saved)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["id"], "question:interview-01");
    assert_eq!(lines[0]["project"], "interview");
    assert_eq!(lines[0]["outcome"], "took_rec");
    assert_eq!(lines[1]["outcome"], "own_words");

    let again = [
        "interview",
        "answer",
        &member,
        "--answers",
        "interview-answers.json",
    ];
    let out = f.run(&again);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        format!("voice: {}\n", voice_build::text::ALREADY_ANSWERED)
    );
    let out = f.run(&[&again[..], &["--replace"]].concat());
    assert!(out.status.success(), "{}", text(&out.stderr));

    let out = f.run(&["merge", &f.member()]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(
        text(&out.stdout).starts_with("merging: decisions-interview.jsonl (always training)\n"),
        "{}",
        text(&out.stdout)
    );
}

#[test]
fn answer_with_nothing_answered_writes_nothing() {
    let f = Fixture::new();
    f.signed_in(&ok_reply(&draft()));
    assert!(f.run(&["interview", "draft", &f.member()]).status.success());
    f.write_state(
        "interview-answers.json",
        "{\"answered\": \"2026-10-24\", \"answers\": {}}",
    );
    let out = f.run(&[
        "interview",
        "answer",
        &f.member(),
        "--answers",
        "interview-answers.json",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        format!("voice: {}\n", voice_build::text::NO_ANSWERS)
    );
    assert!(!f.state().join("decisions-interview.jsonl").exists());
}

#[test]
fn draft_weights_by_the_last_report_without_labels() {
    let f = Fixture::new();
    f.signed_in(&ok_reply(&draft()));
    f.write_state("report.json", r#"{"schema":"voice/report/1","built":"2026-10-24","overall":"thin","answered":3,"held":0,"test":null,"areas":[{"area":"scope","level":"thin","examples":3,"strengthen":[]}]}"#);
    let out = f.run(&["interview", "draft", &f.member()]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let asked = fs::read_to_string(f.bin.join("stdin")).unwrap();
    assert!(asked.contains("- scope: 3 past decisions\n"), "{asked}");
    assert!(
        asked.contains("- sequencing: 0 past decisions\n"),
        "{asked}"
    );
    assert!(text(&out.stdout).starts_with(&voice_build::text::drafted(20, true)));
}

fn long_history_report(thin: bool) -> String {
    let kinds = [
        "scope",
        "sequencing",
        "methods",
        "framing",
        "writing-voice",
        "communication",
        "collaboration",
        "compliance-ethics",
        "tooling",
        "verification",
        "placement-naming",
        "go-no-go",
    ];
    let report = json!({"schema":"voice/report/1","built":"2026-10-24","overall":"thin","answered":150,"held":0,"test":null,
        "areas":kinds.iter().enumerate().map(|(n, kind)|json!({"area":kind,"level":if thin && n < 2 {"thin"} else {"strong"},"examples":if thin && n < 2 {n * 3} else {40},"strengthen":[]})).collect::<Vec<_>>()}).to_string();
    serde_json::from_str::<voice_build::report::Report>(&report).unwrap();
    report
}

fn short_draft() -> Value {
    let mut output = draft();
    let questions = output["questions"].as_array_mut().unwrap();
    questions.truncate(8);
    for (at, q) in questions.iter_mut().enumerate() {
        q["header"] = json!(["scope", "sequencing"][at % 2]);
    }
    output
}

#[test]
fn long_history_drafts_only_the_thin_kinds() {
    let f = Fixture::new();
    f.signed_in(&ok_reply(&short_draft()));
    f.write_state("decisions.jsonl", &corpus(150));
    f.write_state("report.json", &long_history_report(true));
    let out = f.run(&["interview", "draft", &f.member()]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(f.calls(), 1);
    let saved: Value = serde_json::from_slice(
        &fs::read(f.state().join("interview-short-questions.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(saved["questions"].as_array().unwrap().len(), 8);
    assert!(!f.state().join("interview-questions.json").exists());
    assert!(text(&out.stdout).starts_with("Drafted 8 questions on the kinds of decision your history holds the fewest examples of: scope, sequencing.\nsaved to ~/.claude/state/wren/interview-short-questions.json\n"), "{}", text(&out.stdout));
    let ledger = fs::read_to_string(f.state().join("runs.jsonl")).unwrap();
    assert!(
        ledger
            .lines()
            .all(|line| serde_json::from_str::<Value>(line).unwrap()["step"] == "interview-short")
    );
}

#[test]
fn long_history_answers_use_the_short_round_without_replacing_full_answers() {
    let f = Fixture::new();
    f.write_state("decisions.jsonl", &corpus(150));
    f.write_state("interview-short-questions.json", &short_draft().to_string());
    let full = corpus(2);
    f.write_state("decisions-interview.jsonl", &full);
    f.write_state(
        "interview-short-answers.json",
        r#"{"answered":"2026-10-24","answers":{"1":{"pick":"A"},"2":{"own_words":"Wait a week"}}}"#,
    );
    let out = f.run(&[
        "interview",
        "answer",
        &f.member(),
        "--answers",
        "interview-short-answers.json",
        "--replace",
    ]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(
        fs::read(f.state().join("decisions-interview.jsonl")).unwrap(),
        full.as_bytes()
    );
    let kept: Vec<Value> = fs::read_to_string(f.state().join("decisions-interview-short.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(kept.len(), 2);
    for (at, record) in kept.iter().enumerate() {
        assert_eq!(
            record["id"],
            format!("question:interview-short-{:02}", at + 1)
        );
        assert_eq!(record["project"], "interview");
        assert_eq!(record["split"], "train");
    }
    assert_eq!(
        fs::read(f.state().join("decisions-interview.jsonl")).unwrap(),
        full.as_bytes()
    );
    let out = f.run(&[
        "interview",
        "answer",
        &f.member(),
        "--answers",
        "interview-short-answers.json",
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out.stderr).contains(voice_build::text::ALREADY_ANSWERED));
    let out = f.run(&[
        "interview",
        "answer",
        &f.member(),
        "--answers",
        "interview-short-answers.json",
        "--replace",
    ]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(
        fs::read(f.state().join("decisions-interview.jsonl")).unwrap(),
        full.as_bytes()
    );
}

#[test]
fn answer_uses_the_short_form_from_a_custom_corpus() {
    let f = Fixture::new();
    f.write_state("other.jsonl", &corpus(150));
    assert!(!f.state().join("decisions.jsonl").exists());
    f.write_state("interview-short-questions.json", &short_draft().to_string());
    f.write_state(
        "interview-short-answers.json",
        r#"{"answered":"2026-10-24","answers":{"1":{"pick":"A"}}}"#,
    );
    let out = f.run(&[
        "interview",
        "answer",
        &f.member(),
        "--corpus",
        "other.jsonl",
        "--answers",
        "interview-short-answers.json",
    ]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let kept: Value = serde_json::from_str(
        fs::read_to_string(f.state().join("decisions-interview-short.jsonl"))
            .unwrap()
            .trim(),
    )
    .unwrap();
    assert_eq!(kept["id"], "question:interview-short-01");
    assert_eq!(kept["project"], "interview");
    assert_eq!(kept["split"], "train");
    assert!(!f.state().join("decisions-interview.jsonl").exists());
    assert_eq!(f.calls(), 0);
}

const FOLDER_KEPT_HOME: &str = "Nothing was sent. This step uses your assistant's own folder, which you keep on your own machines, and the provider for this step, Claude, through your own Claude Code, sends what it's given to Anthropic. To let it go there, run: voice ceilings set <assistant folder> crew-folder anthropic To run it without the data leaving your machines, set up a model server with `voice self-hosted set`.";

fn keep_folder_local(member: &std::path::Path) {
    let path = member.join("member.json");
    let mut settings: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    settings["ceilings"] = json!({"crew-folder": "local-only"});
    fs::write(path, serde_json::to_vec(&settings).unwrap()).unwrap();
}

#[test]
fn interview_draft_honors_the_members_local_folder_ceiling() {
    let f = Fixture::new();
    f.signed_in(&ok_reply(&draft()));
    f.write_state("decisions.jsonl", &corpus(3));
    keep_folder_local(&f.member);
    let out = f.run(&["interview", "draft", &f.member()]);
    assert!(!out.status.success());
    assert_eq!(text(&out.stderr), format!("voice: {FOLDER_KEPT_HOME}\n"));
    assert_eq!(f.calls(), 0);
    assert!(!f.state().join("runs.jsonl").exists());
}

/// A practice question on each given header, with no recommended answer.
fn practice_draft(headers: &[&str]) -> Value {
    let questions: Vec<Value> = headers
        .iter()
        .enumerate()
        .map(|(at, header)| {
            let n = at + 1;
            json!({"n": n, "header": header, "question": format!("Situation {n}: what first?"),
                   "multiSelect": false, "recommended": null,
                   "options": [{"label": "Cut it", "description": "Less work"},
                               {"label": "Keep it", "description": "More work"}]})
        })
        .collect();
    json!({"questions": questions})
}

#[test]
fn practice_drafts_two_named_kinds_and_names_only_them_in_the_prompt() {
    let f = Fixture::new();
    f.signed_in(&ok_reply(&practice_draft(&["methods", "framing"])));
    f.write_state("decisions.jsonl", &corpus(2));
    let out = f.run(&[
        "interview",
        "draft",
        &f.member(),
        "--kind",
        "methods",
        "--kind",
        "framing",
        "--per-kind",
        "1",
    ]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(f.calls(), 1);
    let saved: Value = serde_json::from_slice(
        &fs::read(f.state().join("interview-practice-questions.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(saved["questions"].as_array().unwrap().len(), 2);
    assert_eq!(saved["questions"][0]["header"], "methods");
    assert_eq!(saved["questions"][1]["header"], "framing");
    assert!(!f.state().join("interview-questions.json").exists());
    assert!(!f.state().join("interview-short-questions.json").exists());
    assert!(
        text(&out.stdout).starts_with(&format!(
            "Drafted 2 practice questions on: methods, framing.\nsaved to ~/.claude/state/wren/interview-practice-questions.json\nKeep each answer as a test for your assistant: voice keep {} --signal <a file in its private folder>\n",
            f.member()
        )),
        "{}",
        text(&out.stdout)
    );
    let ledger = fs::read_to_string(f.state().join("runs.jsonl")).unwrap();
    assert!(!ledger.is_empty());
    assert!(ledger.lines().all(|line| {
        serde_json::from_str::<Value>(line).unwrap()["step"] == "interview-practice"
    }));
    let asked = fs::read_to_string(f.bin.join("stdin")).unwrap();
    assert!(
        asked.contains("The kinds of decision to ask about (the ones to practise):"),
        "{asked}"
    );
    assert!(asked.contains("- methods\n"), "{asked}");
    assert!(asked.contains("- framing\n"), "{asked}");
    assert!(
        asked.contains("Exactly 1 question on each kind of decision listed above."),
        "{asked}"
    );
    assert!(!asked.contains("- scope\n"), "{asked}");
    assert!(!asked.contains("- sequencing\n"), "{asked}");
}

#[test]
fn practice_defaults_to_four_questions_per_kind() {
    let f = Fixture::new();
    f.signed_in(&ok_reply(&practice_draft(&["tooling"; 4])));
    let out = f.run(&["interview", "draft", &f.member(), "--kind", "tooling"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let saved: Value = serde_json::from_slice(
        &fs::read(f.state().join("interview-practice-questions.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(saved["questions"].as_array().unwrap().len(), 4);
    let asked = fs::read_to_string(f.bin.join("stdin")).unwrap();
    assert!(
        asked.contains("Exactly 4 questions on each kind"),
        "{asked}"
    );
}

#[test]
fn practice_refusals_make_no_call_and_write_nothing() {
    let cases: &[(&[&str], i32, Option<&str>)] = &[
        (
            &["--kind", "other"],
            1,
            Some("\"other\" isn't one of the kinds of decision"),
        ),
        (
            &["--kind", "nope"],
            1,
            Some("\"nope\" isn't one of the kinds of decision"),
        ),
        (
            &["--kind", "no\"pe"],
            1,
            Some("\"no\\\"pe\" isn't one of the kinds of decision"),
        ),
        (
            &["--kind", "nope", "--kind", "nope"],
            1,
            Some("\"nope\" isn't one of the kinds of decision"),
        ),
        (
            &["--kind", "scope", "--kind", "scope"],
            1,
            Some("\"scope\" is named twice."),
        ),
        (
            &[
                "--kind",
                "scope",
                "--kind",
                "sequencing",
                "--kind",
                "methods",
                "--kind",
                "framing",
                "--kind",
                "writing-voice",
                "--kind",
                "communication",
            ],
            1,
            Some("Name at most 5 kinds of decision."),
        ),
        (&["--kind", "scope", "--per-kind", "0"], 2, None),
        (&["--kind", "scope", "--per-kind", "5"], 2, None),
        (&["--per-kind", "2"], 2, None),
    ];
    for &(flags, code, message) in cases {
        let f = Fixture::new();
        f.signed_in(&ok_reply(&practice_draft(&["scope"])));
        let member = f.member();
        let args = [&["interview", "draft", member.as_str()][..], flags].concat();
        let out = f.run(&args);
        assert!(!out.status.success(), "{flags:?}");
        assert_eq!(f.calls(), 0, "{flags:?}");
        assert!(
            !f.state().join("interview-practice-questions.json").exists(),
            "{flags:?}"
        );
        assert!(!f.state().join("runs.jsonl").exists(), "{flags:?}");
        assert_eq!(
            out.status.code(),
            Some(code),
            "{flags:?}: {}",
            text(&out.stderr)
        );
        if flags == ["--kind", "nope", "--kind", "nope"] {
            assert!(
                !text(&out.stderr).contains("is named twice"),
                "{flags:?}: {}",
                text(&out.stderr)
            );
        }
        if let Some(message) = message {
            assert!(
                text(&out.stderr).contains(message),
                "{flags:?}: {}",
                text(&out.stderr)
            );
        }
    }
}

#[test]
fn practice_retries_a_missing_kind_then_refuses_the_draft() {
    let f = Fixture::new();
    f.signed_in(&ok_reply(&practice_draft(&["methods", "methods"])));
    let out = f.run(&[
        "interview",
        "draft",
        &f.member(),
        "--kind",
        "methods",
        "--kind",
        "framing",
        "--per-kind",
        "1",
    ]);
    assert!(!out.status.success());
    assert_eq!(f.calls(), 2, "{}", text(&out.stderr));
    assert!(!f.state().join("interview-practice-questions.json").exists());
}

#[test]
fn practice_stays_apart_from_waiting_interview_questions_and_replaces_only_itself() {
    let f = Fixture::new();
    f.signed_in(&ok_reply(&practice_draft(&["methods", "framing"])));
    let short = short_draft().to_string();
    f.write_state("interview-short-questions.json", &short);
    let member = f.member();
    let args = [
        "interview",
        "draft",
        &member,
        "--kind",
        "methods",
        "--kind",
        "framing",
        "--per-kind",
        "1",
    ];
    let out = f.run(&args);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(f.calls(), 1);
    let short_path = f.state().join("interview-short-questions.json");
    assert_eq!(fs::read(&short_path).unwrap(), short.as_bytes());
    assert!(!f.state().join("interview-questions.json").exists());
    let practice_path = f.state().join("interview-practice-questions.json");
    let original = fs::read(&practice_path).unwrap();

    let out = f.run(&args);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
    assert!(
        text(&out.stderr).contains(voice_build::text::ALREADY_DRAFTED),
        "{}",
        text(&out.stderr)
    );
    assert_eq!(f.calls(), 1);
    assert_eq!(fs::read(&practice_path).unwrap(), original);
    assert_eq!(fs::read(&short_path).unwrap(), short.as_bytes());

    let mut replacement = practice_draft(&["methods", "framing"]);
    replacement["questions"][0]["question"] = json!("A task is blocked: what first?");
    f.signed_in(&ok_reply(&replacement));
    let out = f.run(&[&args[..], &["--replace"]].concat());
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(f.calls(), 2);
    let replaced = fs::read(&practice_path).unwrap();
    assert_ne!(replaced, original);
    assert_eq!(
        serde_json::from_slice::<Value>(&replaced).unwrap(),
        replacement
    );
    assert_eq!(fs::read(&short_path).unwrap(), short.as_bytes());
    assert!(!f.state().join("interview-questions.json").exists());
}

#[path = "../../test-support/model_server.rs"]
mod model_server;

#[test]
fn chosen_server_drafts_interview_without_claude() {
    let f = Fixture::new();
    f.write_state("decisions.jsonl", &corpus(3));
    model_server::set_provider(&f.member, Some("self-hosted"));
    let server = model_server::FakeServer::new(&f.home, "wren", |_| draft());
    let out = Command::new(env!("CARGO_BIN_EXE_voice"))
        .env("HOME", &f.home)
        .env("PATH", &f.bin)
        .env_remove("ANTHROPIC_API_KEY")
        .args(["interview", "draft", &f.member()])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out.stderr));
    let saved: Value =
        serde_json::from_slice(&fs::read(f.state().join("interview-questions.json")).unwrap())
            .unwrap();
    assert_eq!(saved["questions"].as_array().unwrap().len(), 20);
    assert_eq!(server.calls(), 1);
}
