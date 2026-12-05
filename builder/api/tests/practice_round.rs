//! Practice rounds use only invented assistants in a disposable home.
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};
use voice_api::{dto::*, *};
use voice_grow::{practice, store::Store, text};
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Home(PathBuf);
impl Home {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "voice-api-practice-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        let path = path.canonicalize().unwrap();
        new_assistant_in(
            &path,
            &path.join(".claude"),
            NewAssistantRequest {
                name: "Wren".into(),
                pronouns: "she/her".into(),
                principal: "Robin".into(),
                principal_pronouns: "they/them".into(),
            },
        )
        .unwrap();
        agree_consent_in(&path, slug()).unwrap();
        fs::write(path.join(".claude/crew/wren/decisions.md"), "# Decisions\n\n## By kind of question\n\n### scope\n\n- Keep each step reversible.\n\n### sequencing\n\n- Start with a small task.\n").unwrap();
        Self(path)
    }
    fn store(&self) -> Store {
        Store::open(
            &self.0,
            &voice_core::member::read_member(&self.0.join(".claude/crew/wren/member.json"))
                .unwrap(),
        )
        .unwrap()
    }
    fn file(&self) -> PathBuf {
        self.0.join(".claude/state/wren/growth/practice-round.json")
    }
    fn open(&self) -> practice::Round {
        let draft = serde_json::json!({"questions": [
            {"n":1,"header":"scope","question":"Choose a first step.","options":[{"label":"Small","description":"Try a quiet exercise."},{"label":"Large","description":"Try the whole plan."}]},
            {"n":2,"header":"sequencing","question":"What comes next?","options":[{"label":"Pause","description":"Check the result."},{"label":"Continue","description":"Try another step."}]}
        ]});
        practice::open(
            &self.store(),
            draft.as_object().unwrap(),
            &["scope".into(), "sequencing".into()],
            "2026-12-03T12:00:00Z",
        )
        .unwrap()
    }
    fn show(&self) -> PracticeRoundView {
        practice_round_in(&self.0, slug()).unwrap()
    }
    fn answer(
        &self,
        round: &str,
        picks: Vec<PracticePick>,
        words: Vec<PracticeWords>,
    ) -> Result<PracticeAnswered, Failure> {
        answer_practice_round_in(
            &self.0,
            PracticeAnswerRequest {
                slug: "wren".into(),
                round: round.into(),
                picks,
                words,
            },
        )
    }
}
impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn slug() -> SlugRequest {
    SlugRequest {
        slug: "wren".into(),
    }
}
fn pick(n: u8, letter: &str) -> PracticePick {
    PracticePick {
        n,
        letter: letter.into(),
    }
}
fn words(n: u8) -> PracticeWords {
    PracticeWords {
        n,
        text: "Keep it short.".into(),
    }
}
#[test]
fn no_round_is_an_empty_view() {
    assert_eq!(
        Home::new().show(),
        PracticeRoundView {
            round: None,
            refused: None
        }
    );
}
#[test]
fn waiting_round_maps_date_questions_and_lettered_options() {
    let h = Home::new();
    let round = h.open();
    let view = h.show();
    assert_eq!(view.refused, None);
    let shown = view.round.unwrap();
    assert_eq!(shown.id, round.round);
    assert_eq!(shown.drafted, "2026-12-03");
    assert_eq!(shown.questions.len(), 2);
    for (shown, original) in shown.questions.iter().zip(&round.questions) {
        assert_eq!(
            (shown.n, &shown.kind, &shown.question),
            (original.n, &original.kind, &original.question)
        );
        assert_eq!(
            shown
                .options
                .iter()
                .map(|o| o.letter.as_str())
                .collect::<Vec<_>>(),
            ["a", "b"]
        );
        for (option, original) in shown.options.iter().zip(&original.options) {
            assert_eq!(
                (&option.label, &option.description),
                (&original.label, &original.description)
            );
        }
    }
}
#[test]
fn public_round_is_refused_with_no_form() {
    let h = Home::new();
    h.open();
    fs::set_permissions(h.file(), fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(
        h.show(),
        PracticeRoundView {
            round: None,
            refused: Some(text::practice_refused(text::PRACTICE_MODE))
        }
    );
}
#[test]
fn unknown_slug_matches_waiting_change_failure() {
    let h = Home::new();
    let request = || SlugRequest {
        slug: "missing".into(),
    };
    assert_eq!(
        practice_round_in(&h.0, request()).unwrap_err(),
        waiting_change_in(&h.0, request(), None).unwrap_err()
    );
}
#[test]
fn answers_keep_both_questions_and_close_the_round() {
    let h = Home::new();
    let r = h.open();
    assert_eq!(
        h.answer(&r.round, vec![pick(1, "a")], vec![words(2)])
            .unwrap(),
        PracticeAnswered {
            kept: 2,
            refused: 0,
            unanswered: 0,
            line: text::practice_kept(2, 0, 0)
        }
    );
    let saved = practice::read(&h.store()).unwrap().unwrap();
    assert!(saved.closed.is_some());
    assert_eq!(saved.answer.unwrap().via, voice_grow::waiting::Via::Voice);
    assert_eq!(h.show().round, None);
}
#[test]
fn skipped_question_is_unanswered() {
    let h = Home::new();
    let r = h.open();
    assert_eq!(
        h.answer(&r.round, vec![pick(1, "a")], vec![]).unwrap(),
        PracticeAnswered {
            kept: 1,
            refused: 0,
            unanswered: 1,
            line: text::practice_kept(1, 0, 1)
        }
    );
}
#[test]
fn malformed_answers_are_refused_without_changing_bytes() {
    for (picks, words) in [
        (vec![pick(1, "a"), pick(1, "b")], vec![]),
        (vec![pick(1, "a")], vec![words(1)]),
        (vec![], vec![words(1), words(1)]),
        (vec![pick(1, "ab")], vec![]),
        (vec![pick(1, "")], vec![]),
        (vec![pick(1, "A")], vec![]),
        (vec![pick(1, "é")], vec![]),
        ((1..=6).map(|n| pick(n, "a")).collect(), vec![]),
        (vec![], (1..=6).map(words).collect()),
    ] {
        let h = Home::new();
        let r = h.open();
        let before = fs::read(h.file()).unwrap();
        assert_eq!(
            h.answer(&r.round, picks, words).unwrap_err().message,
            text::practice_refused(text::PRACTICE_ANSWERS)
        );
        assert_eq!(fs::read(h.file()).unwrap(), before);
    }
}
#[test]
fn wrong_round_id_is_refused() {
    let h = Home::new();
    h.open();
    assert_eq!(
        h.answer("practice-other", vec![pick(1, "a")], vec![])
            .unwrap_err()
            .message,
        text::practice_refused(text::PRACTICE_OTHER)
    );
}
#[test]
fn answer_dtos_deny_unknown_fields() {
    assert!(serde_json::from_value::<PracticeAnswerRequest>(serde_json::json!({"slug":"wren","round":"practice-one","picks":[],"words":[],"extra":true})).is_err());
    assert!(
        serde_json::from_value::<PracticePick>(
            serde_json::json!({"n":1,"letter":"a","extra":true})
        )
        .is_err()
    );
    assert!(
        serde_json::from_value::<PracticeWords>(
            serde_json::json!({"n":1,"text":"Brief","extra":true})
        )
        .is_err()
    );
}
