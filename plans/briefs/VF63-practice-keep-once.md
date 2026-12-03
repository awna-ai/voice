# VF63: a practice answer is kept once even when saving the round's progress fails

Lane V, voice repo, crate `voice-grow`. Follow-up from RU2.6f2b's security review (low). Skills, read first:
`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`. Read the repo's `AGENTS.md` (no real people, invented fixtures).

## The defect

`keep_answers_with` in `builder/grow/src/practice.rs` walks an answered round's questions. For each question not yet
in `kept` or `refused` it calls `keep` (which appends one signal and one case to the assistant's growth folder), then
pushes the question number to `r.kept` and calls `write(store, &r)` to save the round's progress. When `keep`
succeeds and that `write` fails, the round file still lacks the question in `kept`. The next call (the weekly check
retries every 300 seconds, or the person answers again with the same answers) keeps the same answer again: a second
signal and a second case for one question. `keep` cannot catch it: it removes duplicates only by new id.

## The fix (decided; build exactly this)

Before calling `keep` for a question, skip it when this round already produced its case. "Already produced" means:
there is a signal `s` in `store.signals()` and a case `c` in `store.case_lines()` such that

- `s.source.as_deref() == Some("practice-round")`,
- `s.area == q.kind`, `s.situation == q.question`, and `s.wanted == wanted` (the same `wanted` string the loop is
  about to send: the words, or the pick's `label` / `label: description`),
- `schedule::parse_stamp(&s.at)` and `schedule::parse_stamp(&r.drafted)` both parse and `s.at`'s time is at or after
  the round's `drafted` time, and
- `c.from_signals` contains `s.id`.

When it matches, push `q.n` to `r.kept`, add 1 to `result.kept`, and `write(store, &r)?` exactly as the `Ok(_)` arm
does today; do not call `keep`. When it does not match, behave exactly as today.

Why this rule, so you don't "improve" it:

- Kinds are unique within a round (`valid_questions`), so `area` names one question of the round.
- The time window keeps an earlier round that asked the same question and got the same answer from hiding this round's
  answer: a repeat answer in a later week is a real signal and must be kept again. Only one round is open at a time,
  so an earlier round's signals are older than this round's `drafted`.
- Every production caller passes UTC stamps (`store::utc_now`, `store::utc_stamp`), which `parse_stamp` reads. When a
  stamp does not parse, there is no match and the answer is kept as today: a rare duplicate is acceptable, a dropped
  answer never is.
- A signal saved without its case (the case append failed) is no match, so the answer is kept again: one case per
  question is the rule, not one signal.
- Do not change the signal's `source` text, the round file's schema, `keep.rs`, or any public signature. Do not
  write the progress before `keep` (a crash or a failed rollback would drop the answer).

Read the signals and case lines once per `keep_answers_with` call, lazily, only when at least one question is left to
keep (so a closed or unanswered round reads nothing more than today). Put the match in a small private helper in
`practice.rs`. Use `crate::schedule::parse_stamp`; add no dependency.

## Tests first (red, then green)

In the `#[cfg(test)] mod tests` of `builder/grow/src/practice.rs` (it can reach the private `keep_answers_with`
seam), with the existing invented fixture (`fixture::Fixture`, `NOW`):

1. **`a_kept_answer_whose_progress_write_fails_is_not_kept_again`.** Open a round with the two questions the existing
   unit test uses; answer both with `answer` through a keep closure that always fails with `Error::Io` so nothing is
   kept, then confirm the file holds the answer and `kept` is empty (or write the answered round directly with
   `write`; either is fine). Then call `keep_answers_with` with a closure that calls `keep::keep_locked` and, on the
   first call only, after the keep succeeds, sets the growth folder (`f.growth()`) to mode `0o500` so the round's
   atomic write cannot create its temporary file. Assert the call returns `Error::Io`, that the round file's `kept`
   is still empty, and that there is exactly one case. Restore the folder to `0o700` (also in a guard or before any
   assert that can fail, so the fixture's cleanup works), then call `keep_answers_locked` (or `keep_answers`). Assert
   `kept == [1, 2]`, the round is closed, there are exactly 2 cases and exactly one case per question
   (`situation`), and the result counts 2 kept.
2. **`a_later_round_with_the_same_question_and_answer_is_kept_again`.** Open a round at `NOW` and answer both
   questions through `answer` at `NOW` (it keeps both and closes the round). Then open a second round with the same draft at
   `"2026-03-11T15:20:00Z"` and answer it with the same picks at that stamp through `answer`. Assert the second
   round's `kept` lists every answered question and that each question now has 2 cases.

Mutations, each run once and seen failing, then restored (`cp` a backup and `cmp` it back; never `git checkout`):

- the skip removed (always call `keep`): test 1 fails;
- the time condition removed: test 2 fails.

Run the existing suites too; nothing else may change behaviour.

## Done means

`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
`cargo test --locked -p voice-grow --lib -- --test-threads=2` and
`cargo test --locked -p voice-grow --test practice -- --test-threads=2` green. Say which mutations you ran and what
failed. Don't commit.
