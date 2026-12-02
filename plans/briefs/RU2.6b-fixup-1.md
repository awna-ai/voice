# Brief: RU2.6b fix-up 1, a clock change or a trip west can't make a second weekly run

You are Codex. Worktree: the voice repo checkout you were started in (`-C`), branch `lane-v1/RU2.6b` at `87b0c523`
(the slice from `plans/briefs/RU2.6b-weekly-schedule.md`, already committed). **Write the code and tests only; leave
everything uncommitted.** Same skills and repo rules as that brief.

## The defect (found by two reviews; confirmed by arithmetic)

`schedule::week_start` rebuilds the slot from the current wall clock on every check. When local time moves back
(the autumn clock change, or the computer moving to a time zone further west), the computed slot moves to a later
instant, so a line written in the first hour(s) after the real slot falls before it and `due` returns true: a second
run in the same week. Example: slot Mon 2026-10-26 09:30 EDT = 13:30Z, line at 13:30:05Z; on Sun 2026-11-01 12:00
EST the wall offset gives a slot of 14:30Z, after the line. `docs/spec/growth-loop.md` says this can't happen.

## The fix (decided; do not re-decide)

1. **Each line records its week.** Add `pub week: String` to `ScheduleLine` (required; the schema is unreleased, keep
   `voice.weekly-learning/v1`), the UTC stamp (`utc_stamp`) of the slot `week_start` returned when the line was
   written. `check()` applies the same UTC stamp pattern to `week`. `run_due_in` fills it.
2. **A line belongs to the current week when its `week` is within 84 hours (3.5 days) of the current slot**, in
   either direction: `|parse(line.week) - slot| < 84 h`. This replaces the `line.at >= slot` filter in `due`, for
   both the "finished" check and the failure count. 84 hours absorbs any clock change or time zone move (at most
   26 hours) and is far from the next week's slot (168 hours). Add a small private parser for the fixed stamp
   format (`YYYY-MM-DDTHH:MM:SSZ` → `SystemTime`, days from civil date, the inverse of `utc_from_seconds`); a stamp
   that fails to parse never matches (the line was already refused by `check()` on read, so this is belt and braces).
3. **Retry timing still uses `at`:** among the current week's `failed` lines, the newest `at` must be at least one
   hour before `now`; three such lines finish the week. Unchanged.
4. **Pause is re-checked for each assistant:** at the top of each loop iteration in `run_due_in`, if `paused_in(home)`
   stop the loop (no more lines, no more drafts).
5. **An unsaved line can't cause a loop:** keep a process-wide
   `static UNSAVED: Mutex<HashMap<(PathBuf, String), SystemTime>>` keyed by `(home, slug)`. When
   `append_schedule_line` fails for a line whose decision called the drafter, insert `now`. Before calling the
   drafter, if the map holds a time for that key less than one hour from `now` (absolute difference), skip the
   drafter and treat it as a `failed` decision with detail `Voice couldn't save this assistant's weekly learning log,
   so it waits an hour before trying again.` (and try to append that line as usual). A poisoned mutex: skip the
   drafter (fail closed).
6. **The background thread survives a panic:** wrap each `run_due()` call in
   `std::panic::catch_unwind(std::panic::AssertUnwindSafe(run_due))`; on a panic print
   `Voice's weekly learning stopped on an error; it tries again in five minutes.` to stderr and keep looping.
7. **Docs:** in `docs/spec/growth-loop.md` replace the claim that changing the clock or time zone does not reset a
   finished check with the true rule: each line records the week it belongs to, and a line counts for the current
   week when its week is within three and a half days of the current Monday 09:30, so a clock change or a trip to
   another time zone can't cause a second run in one week. Add `week` to the example line and its field list. Also
   say that an `at` stamped in the future (a clock set wrong, then corrected) can hold back a retry until that time.

## Tests (red first)

In `builder/grow/src/schedule.rs` tests:
- autumn clock change: a `drafted` line with `week` = the real slot and `at` = slot + 5 s; a check on the following
  Sunday whose wall clock is one hour behind (so `week_start` returns slot + 1 h) is **not due**;
- a trip west: same line, a check on Tuesday whose computed slot is 5 hours later than the line's week: not due;
- the next week: a check at the next Monday 09:30 (slot + 168 h): due;
- a late catch-up: a `drafted` line with `week` = last week's slot written on the Sunday before the next slot (at =
  next slot − 10 h): at the next slot, due;
- three `failed` lines whose `week` is the current slot: not due; whose `week` is last week's: due;
- round trip and `check()` refusing a bad `week` stamp.

In `builder/api/tests/weekly.rs`:
- two assistants, the first with a damaged log: the second still drafts (one drafter call, one line for the second);
- pause taken between assistants: a drafter that calls `pause_in(home)` while drafting the first assistant stops the
  second from drafting (one call in total);
- the unsaved-log floor: make the first assistant's `growth/schedule.jsonl` unwritable after its read (for example a
  drafter that replaces the log file with a folder of the same name), so the append fails; a second check 5 minutes
  later does not call the drafter; one 61 minutes later does. Use a unique slug per test so the process-wide map
  can't leak between tests.

In `builder/api/src/weekly.rs` unit tests: `local_wall` at two instants 24 hours apart gives weekdays one apart
(mod 7), each 0–6, and hour, minute, second in range.

## Before you finish

`cargo fmt`, `cargo clippy --all-targets --locked --jobs 2 -- -D warnings`, and
`RUST_TEST_THREADS=2 cargo test --locked --jobs 2 -p voice-grow -p voice-api` (sandbox socket denials in other
tests are expected; report only failures in `schedule`, `weekly` and anything you touched). Report files changed,
tests seen red first, gate results.
