# RU2.6f1: Voice's weekly tick runs the monthly backtest

V1 wrote this brief on 2026-12-03 from the card and plan RU's step RU2.6. It is decision-complete: build exactly
this, nothing more. It covers the Voice repo only. The member repo's script that backtests today is changed by a
later card outside this repo; nothing here depends on it.

Read first: `AGENTS.md`, `.ai/PROJECT.md`, `CONTRIBUTING.md`. Skills: `~/.codex/skills/tdd-skill/SKILL.md`,
`~/.codex/skills/plain-language/SKILL.md` (every user-facing sentence),
`~/.codex/skills/security-and-hardening/SKILL.md`.

## Where things stand on `main` (read 2026-12-03, `origin/main` `3924c77e`)

- The weekly loop (`builder/api/src/weekly.rs`) calls `run_due` every 300 seconds. `run_due_in(home, now, wall,
  this_computer, draft)` writes one `ScheduleLine` per assistant per week, and `decide` picks its outcome:
  a change waits (`refresh::waiting` is `Some`, which covers a change waiting for an answer and an approved change not
  yet applied) gives `Waiting`; fewer than `schedule::MIN_NEW_CASES` new cases gives `TooFew`; otherwise it calls
  `draft(slug)`, giving `Drafted` with the change id or `NothingNew`, and an error gives `Failed` with the error's
  sentence in `detail`. `schedule::due` lets a `Failed` week try again after an hour, three times at most.
- `run_due` passes `draft` as `review::draft_refresh_in(...)` (`builder/api/src/review.rs`), which checks Claude Code,
  consent and settings, refuses when a change waits, and calls `refresh::propose`.
- Voice already has the backtest: `voice_grow::backtest::backtest(guard, session, home, store, member, member_dir,
  filters, model, now, progress) -> Result<Backtested>` (`builder/grow/src/backtest.rs`). It re-measures the
  Calibration section on the tests since the last kept change. `Backtested::Drafted(proposal)` saves the proposal
  through `refresh::save_draft`, which already writes the waiting file (`waiting::draft_locked`), so a backtested change
  waits for an answer exactly as a proposed one does. `TooFew(n)`, `NoneRight`, `Unchanged` and `Declined` draft
  nothing. The command line reaches it as `voice refresh backtest` (`builder/cli/src/main.rs` `refresh_backtest`);
  the app has no way to call it.
- The member repo's script backtests once a calendar month (UTC): it writes the month to a private record before the
  backtest, so a failed or skipped backtest is not tried again that month and the next run proposes instead, and the
  backtest takes the place of proposing in the run where it happens.

## Decisions (settled; don't revisit)

- **When:** in `decide`, after the waiting check and before the case count: if this assistant's month record is not
  the current UTC month (`utc_stamp(now)[..7]`, `YYYY-MM`), Voice backtests instead of proposing for that run.
- **What "the last change has landed" means inside Voice:** only the existing waiting check. A change waiting for an
  answer, or approved and not yet applied, already gives `Waiting` before the backtest is considered. A change that
  was applied is in the assistant's folder, so the backtest measures it; whether it is saved yet does not matter here.
  Add no other check.
- **The month record** is a private file in the assistant's growth folder, `backtest-month.json`, written with
  `voice_ingest::private::write_private_at(store.home(), store.slug(), Some("growth"), "backtest-month.json", ..)`
  and read with `read_private_strict_at_max(.., Some("growth"), "backtest-month.json", 4096)`, as `waiting.rs` `read`
  does. Its content is `{"schema":"voice.weekly-backtest/v1","month":"YYYY-MM"}` (`deny_unknown_fields`; `month`
  must match `^[0-9]{4}-(0[1-9]|1[0-2])$`; the schema string must match). Missing means "not backtested yet".
- **Write before the backtest.** Write the record for the current month first, then call the backtest. If the write
  fails, the line is `Failed` with the detail "Voice couldn't save the assistant's monthly backtest record, so it
  didn't backtest." and nothing is called. A link, a non-regular file, a wrong mode or owner, a file over 4096 bytes
  or a damaged one is never overwritten: the line is `Failed` with "Voice couldn't read the assistant's monthly
  backtest record, so it didn't backtest or draft this time." and neither the backtest nor the draft is called.
- **Outcomes:** add two `schedule::Outcome` variants (snake_case on disk, like the others): `Backtested` (the backtest
  drafted a change; `change` holds its id, `new_cases` the count as `Drafted` does) and `BacktestedNothing` (it ran
  and drafted nothing). Keep `schedule::SCHEMA` at `v1`: adding values to an enum the same binary reads is fine.
  A backtest error gives `Failed` with the error's sentence in `detail`, as a draft error does. Because the month is
  already recorded, the retry an hour later proposes (or says too few), as the script does.
- **The closure:** `run_due_in` gains one parameter after `draft`:
  `backtest: &mut dyn FnMut(&str) -> Result<Option<String>, Failure>` (the drafted change's id, or `None`). Wrap it in
  the same `UNSAVED` guard as `draft` (it sets `called_drafter`), so a week whose log line could not be saved never
  backtests twice.
- **The app side:** add `pub fn backtest_refresh_in(home, path, fallbacks, request: SlugRequest) ->
  Result<RefreshDrafted>` in `review.rs`, a copy of `draft_refresh_in`'s checks (readable member, filters, Claude
  Code found and checked, guard, session, consent, store, assistant folder, refuse with `ALREADY_OPEN` when a change
  waits) that calls `backtest::backtest(&guard, &session, home, &store, &member, &dir, &filters,
  claude::DEFAULT_MODEL, &store::utc_now(), &mut |_| {})` instead of `refresh::propose`, maps errors with the same
  `call_failure(e, &session, REFRESH_FAILED)`, and returns `change: Some(change(p, false))` for `Drafted(p)` and
  `None` for the other four. Factor the shared checks into one private helper only if it stays readable; no
  behaviour change to `draft_refresh_in`. `run_due` passes it as the new closure, mapped to the change id as the
  draft closure is.
- No new Tauri command, no UI change, no change to `voice refresh backtest` on the command line.

## Tests first (red, then green)

In `builder/api/tests/weekly.rs` (the fake clock seam), invented assistant `wren` as the harness already uses:

1. Keep every existing test's assertions unchanged: give the harness's `Home` a helper that writes this month's
   record (the month of `slot()`), call it from `Home::new` (or the constructor the tests use), and pass a backtest
   closure that panics if called. Existing tests then still exercise proposing.
2. A fresh assistant with no month record and 20 new cases: the backtest closure is called once, the draft closure
   never; the line is `Backtested` with the id; the record now holds the month.
3. The backtest drafts nothing: `BacktestedNothing`, draft not called.
4. Fewer than 20 new cases and no record: the backtest still runs (it doesn't need 20).
5. A change waits: `Waiting`; neither closure is called and no record is written.
6. The backtest errors: `Failed` with its sentence; the record holds the month; one hour later the next check calls
   the draft closure, not the backtest.
7. A record for last month: backtests. A record for this month: proposes.
8. A linked, group-readable, oversized or damaged record: `Failed` with the read sentence, no closure called, the file
   byte-for-byte unchanged.
9. The record can't be written (make the growth folder read-only for the test, restore it after): `Failed` with the
   save sentence, no closure called.
10. The month is UTC: a `now` one minute before 00:00 UTC on the first of a month is still the old month.

In `builder/grow` (wherever the month record helpers live; put them in `schedule.rs` as
`pub fn backtested_month(store: &Store) -> Result<Option<String>, String>` and
`pub fn record_backtested_month(store: &Store, month: &str) -> Result<()>`): round trip, schema mismatch, bad month.

Run each mutation once and see a test fail: drop the write-before-backtest order; drop the waiting check before the
backtest; compare the month in local time.

## Never

- Never call a model in a test; the closures stand in for it.
- No new dependency. No change to the waiting file, the apply step or the save step.
- No Flightdeck term, no real person, no fixed path anywhere in code, tests, comments or the brief's outputs.
- Never write the month record anywhere but the assistant's private growth folder.

## Done means

- The ten tests above and the grow tests pass; the existing weekly, waiting and review tests pass unchanged except
  for the harness helper in step 1 and the new parameter.
- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and
  `cargo test --locked -p voice-api -p voice-grow` are green (run tests with `--test-threads=2`; the computer is busy).
- One commit for the tests and one for the code, each message in a file (`git commit -F`), each ending
  `(written by Codex; lane: V1)`.

## Gates

The runner runs the security review and the Verifier after you finish. Don't push.
