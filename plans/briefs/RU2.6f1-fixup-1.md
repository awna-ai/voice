# RU2.6f1 fix-up 1: three tests that pass with their behaviour broken

From the Verifier's pass on `05f849aa` (PASS-WITH-SHOULD-FIX). Test-only: change only `builder/api/tests/weekly.rs`
and the `due` test in `builder/grow/src/schedule.rs`. No production code changes. Skills as in
`plans/briefs/RU2.6f1-monthly-backtest.md`.

1. **The UTC month, the other side.** `monthly_uses_utc_even_when_local_wall_is_in_the_next_month` only tests 23:59
   UTC on the last day of a month, so comparing the month in the machine's local time still passes on a computer at
   or west of UTC. Add the mirror case in the same test or a new one: `now` at 00:01 UTC on 2026-04-01 with a local
   wall still on Tuesday 2026-03-31 (for example `wall(2, 20, 1)`), and a record holding `2026-04`: the draft closure is
   called and the backtest closure is not. And with a record holding `2026-03` at that `now`: the backtest is called
   and the record becomes `2026-04`.
2. **The UNSAVED guard on the backtest closure.** Removing `called_drafter.set(true)` from the backtest wrapper in
   `run_due_in` fails no test today. Add a test modelled on the existing unsaved-log test (the one whose name starts
   `unsaved_log_holds_drafting`, or the closest existing test that makes the log line fail to save): a fresh assistant
   (no month record) whose backtest runs but whose log line can't be saved; the next check in the same week calls
   neither closure.
3. **The oversized and linked records must be valid records.** In `monthly_unsafe_records_are_never_overwritten`,
   make the `oversized` case a valid current-month record (`{"schema":"voice.weekly-backtest/v1","month":"2026-03"}`)
   padded with spaces past 4,096 bytes, and make the `link` target a valid current-month record, so only the strict
   read can refuse them. Keep every other assertion.
4. **The week-ending list.** Add `Outcome::Backtested` and `Outcome::BacktestedNothing` to the `due` test's list of
   outcomes that end the week in `builder/grow/src/schedule.rs`.

For each of 1 to 3, run the mutation once and see the new test fail: compare the month in local time (format the
wall's month instead of `line.at`), drop `called_drafter.set(true)` from the backtest wrapper, drop the 4,096 cap (pass
a larger limit) and the link refusal. Put the code back after each and confirm it with `git diff` on the source file.

Done means: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and
`cargo test --locked -p voice-api --test weekly -- --test-threads=2` and `cargo test --locked -p voice-grow --lib --
--test-threads=2` are green. Don't commit; the runner commits.
