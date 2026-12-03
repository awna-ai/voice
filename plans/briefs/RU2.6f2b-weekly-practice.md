# RU2.6f2b: Voice's weekly tick drafts one practice round a week and keeps its answers

V1 wrote this brief on 2026-12-03 from the card and plan RU's step RU2.6. It is decision-complete: build exactly
this, nothing more. It covers the Voice repo only.

Read first: `AGENTS.md`, `.ai/PROJECT.md`, `CONTRIBUTING.md`, and the two briefs this one builds on:
`plans/briefs/RU2.6f1-monthly-backtest.md` (the same pattern for the monthly backtest) and
`plans/briefs/RU2.6f2a-practice-round-file.md` (the practice round file). Skills:
`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md` (every user-facing sentence),
`~/.codex/skills/security-and-hardening/SKILL.md`.

## Where things stand on `main` (read 2026-12-03, `origin/main` `007e4d4f`)

- The weekly loop (`builder/api/src/weekly.rs`) calls `run_due` every 300 seconds. `run_due_in(home, now, wall,
  this_computer, draft, backtest)` skips everything while paused, takes a directory lock, and for each assistant whose
  `weekly_learning_computer` is set opens its `Store`, reads its schedule lines, and when `schedule::due` says so
  writes one `ScheduleLine`. On the assigned computer `decide` picks the change outcome (`Waiting`, the monthly
  backtest, `TooFew`, `Drafted`/`NothingNew`, `Failed`). Each closure is wrapped in the `UNSAVED` guard, which sets
  `called_drafter`, so a week whose log line could not be saved never calls a drafter twice.
- `voice_grow::practice` (RU2.6f2a) holds one practice round in the private file `growth/practice-round.json`:
  `read(store)` (strict: link, non-regular, mode, owner, size and shape refusals, each `Error::Invalid`),
  `waiting(store)` (a round that is not `closed`), `kinds(decisions_md)` (at most five kinds, never `other`),
  `open(store, drafted, kinds, now)` (takes the store lock, refuses while a round waits, and requires the drafted
  questions' `header`s to equal `kinds` **in the same order**), `answer(..)` (the command line; it keeps at once), and
  `keep_answers(store, member, filters, now)` (keeps an answered round's answers as tests, records progress in the
  file, closes the round when every answer is kept or refused). A round answered by another app (the Assistants page,
  later) has `answer` set and `closed` empty until something calls `keep_answers`.
- Voice drafts practice questions through `voice_build::interview::draft(Form::Practice { per_kind }, guard, session,
  model, book, weights)`. With `per_kind: 1` and `weights` = the kinds with `None` counts, `interview::check`
  guarantees exactly one question per kind, numbered 1..n, but **not in the order of `weights`**. The command line
  (`builder/cli/src/main.rs` `draft_plan`) refuses a kind that is `other` or not in `book.categories`.
- The app already has one entry point per model step with the same checks: `review::draft_refresh_in` and
  `review::backtest_refresh_in` (`builder/api/src/review.rs`): readable member, filters, Claude Code found and checked,
  self-hosted settings, guard with the member's ceilings, session, consent, store, assistant folder, and
  `call_failure(e, &session, <sentence>)` for model errors. `building.rs` `draft_interview_in` shows `book(&member)`
  and `interview::draft` from the app. `refresh.rs` reads `decisions.md` with `read_text(&member_dir.join(
  "decisions.md"), DECISIONS_MOST)`.
- The log format is described in `docs/spec/growth-loop.md` (the `voice.weekly-learning/v1` paragraph). It doesn't
  list `backtested` and `backtested_nothing` yet.

## Decisions (settled; don't revisit)

1. **The app entry point.** Add `pub fn practice_draft_in(home: &Path, path: Option<&OsStr>, fallbacks: &[PathBuf],
   request: SlugRequest) -> Result<Option<String>>` in `review.rs`. It makes the same checks as
   `backtest_refresh_in`, in the same order, plus `book(&member)` (mapped to `REVIEW_SETTINGS`). Then, in order:
   - if `practice::waiting(&store)` is `Some`, refuse with a new sentence `PRACTICE_OPEN`:
     "A practice round is already waiting for answers, so Voice didn't draft another." (`practice::waiting` errors go
     through `growth_error`);
   - read `decisions.md` from the assistant folder exactly as `refresh.rs` does (same helper, same `DECISIONS_MOST`
     cap; make the helper `pub(crate)` or `pub` only if it isn't reachable, no copy);
   - `kinds = practice::kinds(&text)`, keeping only kinds in `book.categories` (order kept);
   - **empty kinds: return `Ok(None)` before any model call;**
   - `interview::draft(Form::Practice { per_kind: 1 }, &guard, &session, claude::DEFAULT_MODEL, &book, &weights)`
     with `weights` = each kind with `None`, mapped with `call_failure(e, &session, PRACTICE_FAILED)`, a new sentence:
     "Claude's practice questions didn't fit, twice, so no round was saved. Voice tries again next week.";
   - `order` = the drafted questions' `header` strings in the order drafted (a permutation of `kinds`, which `check`
     guarantees), then `practice::open(&store, &drafted, &order, &store::utc_now())` (errors through `growth_error`),
     returning `Ok(Some(round.round))`.
   No change to `draft_refresh_in`, `backtest_refresh_in` or `draft_interview_in`. No new Tauri command, no UI.
2. **Keeping answers, every tick.** In `run_due_in`, for each listed assistant whose weekly-learning computer is a
   valid name equal to `this_computer`, right after `Store::open` and **before** the schedule-lines read and the
   `due` check: if `practice::read(&store)` gives `Some(r)` with `r.answer.is_some() && r.closed.is_none()`, call
   `practice::keep_answers(&store, &listed.member, &filters, &utc_stamp(now))` with
   `filters = Filters::compile(&listed.member.filters)`. No model call. Any error (the read, the filters, the keep)
   prints one sentence to standard error, "Voice couldn't keep the answers to an assistant's practice round. It tries
   again at the next check.", and the loop carries on with that assistant as usual. Nothing is written to the
   schedule log for a keep. Never on another computer, never while paused (the existing early return covers it).
3. **Drafting a round, once a week.** `run_due_in` gains one parameter after `backtest`:
   `practice: &mut dyn FnMut(&str) -> Result<Option<String>, Failure>` (the round id, or `None` when there's nothing
   to practise). Wrap it in the same `UNSAVED` guard as the other two (it sets `called_drafter`). On the assigned
   computer, **after** `decide`, call a new private `practise(store, slot, line, practice)`:
   - `practice::read(store)` fails: `line.practice = Some(Practice::Failed)`, `line.practice_detail =` "Voice
     couldn't read the assistant's practice round, so it didn't draft a new one." No closure call; the file is never
     touched.
   - a round with `closed` empty: `Practice::Waiting`, `line.practice_round = Some(r.round)`. No closure call.
   - a closed round whose `drafted` stamp falls in this week (`schedule::same_week(slot, <drafted as SystemTime>)`):
     leave the three practice fields empty and don't call the closure. This is what stops a second round in a week
     when the change outcome was `Failed` and the line runs again an hour later. Use `schedule`'s existing stamp
     parser (make `parse_stamp` `pub` rather than writing another); an unparsable `drafted` counts as not this week.
   - otherwise call the closure: `Ok(Some(id))` gives `Practice::Drafted` with `practice_round = Some(id)`;
     `Ok(None)` gives `Practice::NothingToPractise`; `Err(f)` gives `Practice::Failed` with `practice_detail =
     Some(f.message)`.
   The practice result **never changes `line.outcome`**, and `decide` is unchanged. `practise` is not called for
   `OtherComputer` or an invalid computer name.
4. **The log line.** `schedule::ScheduleLine` gains three optional fields, each `#[serde(default,
   skip_serializing_if = "Option::is_none")]`, after `detail`: `practice: Option<Practice>`, `practice_round:
   Option<String>`, `practice_detail: Option<String>`. Add `pub enum Practice { Drafted, NothingToPractise, Waiting,
   Failed }` in `schedule.rs`, `snake_case` on disk like `Outcome`. Keep `SCHEMA` at `v1` (the same binary reads it;
   a line without the fields still reads).
5. **`run_due`** passes `review::practice_draft_in(&home, std::env::var_os("PATH").as_deref(),
   &claude::fallbacks(&home), SlugRequest { slug: slug.into() })` as the new closure.
6. **The doc.** In `docs/spec/growth-loop.md`'s weekly-learning paragraph add `backtested` and `backtested_nothing`
   to the outcome list (with `change`/`new_cases` as for `drafted`), and one paragraph for the practice fields: what
   each value means, that a round is drafted at most once a week and never while one waits, that answers given
   anywhere are kept at the next check on the assigned computer, and that a practice failure doesn't make the week's
   line `failed`. Plain words, no Flightdeck terms.

## Tests first (red, then green)

In `builder/api/tests/weekly.rs` (the fake clock seam; invented assistant `wren`, as the harness has):

0. Keep every existing assertion. Existing calls pass a practice closure that returns `Ok(None)`; where a test
   compares a whole `ScheduleLine`, add the practice fields that rule 3 gives and nothing else.
1. A due week with no round file: the practice closure is called once with `wren`; the line has `practice: drafted`
   and the id; the change outcome is what it would have been without practice (assert one `TooFew` case and one
   `Drafted` case).
2. The closure returns `Ok(None)`: `nothing_to_practise`.
3. The closure errors: `practice: failed` with its sentence; `line.outcome` is not `Failed` because of it.
4. A waiting, unanswered round (made with `practice::open`): `waiting` with its id, closure not called.
5. A closed round drafted this week, and the week runs again (a `Failed` change line, one hour later): the practice
   fields are empty and the closure is not called. A closed round drafted last week: the closure is called.
6. A linked, group-readable, oversized or damaged round file: `practice: failed` with the read sentence, closure not
   called, the file byte-for-byte unchanged.
7. An answered, unkept round (write the file with `answer` set and `closed` empty through
   `voice_ingest::private::write_private_at`, 0600): on a tick that is **not** due (the week's line already written),
   the answers are kept (cases added, `kept` filled, the round closed) and no closure is called; on next week's due
   tick a new round is drafted.
8. Another computer, an invalid computer name, and a paused folder: nothing is kept and the closure is not called.
9. The line can't be saved after the practice closure ran (as the existing `UNSAVED` test does): the next tick that
   week calls no closure.

In `builder/api/tests/review.rs` (its isolated Claude Code stubs; write a small practice stub next to
`builder/grow/tests/fixtures/refresh_stub.py` if none fits, invented content only):

10. `practice_draft_in` without consent, with a waiting round, and with an invalid slug: the right sentence, no stub
    call, no file written.
11. `decisions.md` whose calibration tables give no kinds: `Ok(None)` and the stub is never called.
12. Two kinds, the stub answering with the questions in the **reverse** order of `kinds`: a round is opened with both
    questions, and its id is returned.
13. The stub answers with a draft that fails `check` twice: `PRACTICE_FAILED`, no round file.

Mutations, each run once and seen failing: drop the "drafted this week" check; drop the keep step's
`closed.is_none()` condition; pass `kinds` instead of `order` to `open`; let a practice failure set
`line.outcome = Failed`; skip the empty-kinds early return.

## Never

- Never call a model in a test; closures and stubs stand in.
- Never let the assistant answer a round; only the person does (nothing here writes an `answer`).
- No new dependency. No change to the waiting change file, the apply or save steps, or `practice.rs`'s checks.
- No Flightdeck term, no real person, no fixed path anywhere in code, tests, comments or docs.
- Never write the round file anywhere but the assistant's private growth folder, and never overwrite one `read`
  refused.

## Done means

- The tests above pass; the existing weekly, review, waiting and practice tests pass with only the changes in step 0.
- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and
  `cargo test --locked -p voice-api -p voice-grow -- --test-threads=2` are green (the computer is busy).
- One commit for the tests and one for the code and doc, each message in a file (`git commit -F`), each ending
  `(written by Codex; lane: V1)`.

## Gates

The runner runs the security review and the Verifier after you finish. Don't push.
