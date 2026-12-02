# Brief: RU2.6b fix-up 2, a trip west across Monday 09:30 still counts the week; an unsaved log holds the rest of the week

You are Codex. Worktree: the voice repo checkout you were started in (`-C`), branch `lane-v1/RU2.6b` at `0d89e0c1`
(after `plans/briefs/RU2.6b-weekly-schedule.md` and `plans/briefs/RU2.6b-fixup-1.md`). **Write the code and tests
only; leave everything uncommitted.** Same skills and repo rules as those briefs.

## The defects (repeat Verifier, confirmed by arithmetic)

1. **The ±84 h window misses a trip west across the slot.** Slot W, line written at W+5 min with `week` = W. The
   computer then moves Δ ≤ 26 hours west less than Δ hours after W, so local time reads before Monday 09:30 again and
   `week_start` returns last week's slot S = W + Δ − 168 h. The line's week is 168 − Δ ≥ 142 h after S: outside 84 h,
   so `due` is true and the drafter runs a second time. Example: W = 2026-03-02T09:30Z, wall in UTC; the zone becomes
   UTC−8 at W+2 h, wall Monday 03:30.
2. **The unsaved-log hold has no weekly cap.** When the append keeps failing, the drafter runs once an hour, 24 a day.

## The fix (decided; do not re-decide)

1. In `builder/grow/src/schedule.rs` add `pub fn same_week(week: SystemTime, slot: SystemTime) -> bool`: true when
   `week − slot` is greater than −84 hours and less than 168 hours (strict on both ends; signed difference, so a week
   later than the slot by up to a week counts). Use it in `due` in place of the current absolute-difference filter.
   Doc comment: a line counts for the current week when its week is up to three and a half days before the current
   slot (a clock change or a move east) or up to a week after it (a move west that takes local time back across Monday
   09:30); the next week's slot is always at least 141 hours after it, so the next week is never blocked.
2. `ScheduleLine::check()` refuses an `at` or `week` that `parse_stamp` can't turn into a time (for example
   `2026-02-30T…`), with the same damaged-log sentence, so a hand-edited impossible date fails closed.
3. In `builder/api/src/weekly.rs` change `UNSAVED` to hold the **slot** (`week_start`) the failed append belonged to,
   keyed as now by `(home, slug)`. Before calling the drafter, skip it (same `failed` line and `UNSAVED_LOG` detail,
   reworded to `Voice couldn't save this assistant's weekly learning log, so it won't draft again this week.`) when
   the map holds a slot for that key and `schedule::same_week(stored_slot, current_slot)` is true. Drop the
   one-hour comparison. A poisoned mutex still skips the drafter.
4. `docs/spec/growth-loop.md`:
   - the week rule: say a line counts when its week is up to three and a half days before the current Monday 09:30 or
     up to a week after it, so a clock change or a trip to another time zone can't cause a second run;
   - a future-stamped `at` holds a retry until an hour after that time (not "until that time");
   - pause: a pause stops the assistants not yet checked; a draft already running finishes and writes its line;
   - add the unsaved-log rule: when Voice can't save a line after drafting, it doesn't draft for that assistant again
     that week while it keeps running.

## Tests (red first)

- `schedule.rs`: the Verifier's case: line `week` = W, `at` = W + 5 min, `drafted`; check at W + 2 h with
  `wall(1, 3, 30, 0)` (the zone is now UTC−8; `week_start` returns W − 160 h; assert that too): not due. `same_week` boundary cases: −84 h + 1 s true,
  −84 h false, +168 h − 1 s true, +168 h false. The next week (slot + 168 h) and the late catch-up (week = last
  week's slot, checked at this week's slot) stay due (existing tests must stay green). `check()` refuses
  `week: "2026-02-30T09:30:00Z"`.
- `builder/api/tests/weekly.rs`: extend the unsaved-log test: with the log still unwritable, checks at minute 5,
  minute 61 and day 3 of the same week do not call the drafter; at the next week's slot (log writable again) it runs.
  Keep a unique slug.

## Before you finish

`cargo fmt`, `cargo clippy --all-targets --locked --jobs 2 -- -D warnings`, and
`RUST_TEST_THREADS=2 cargo test --locked --jobs 2 -p voice-grow -p voice-api` (sandbox socket denials elsewhere are
expected; report only failures in `schedule`, `weekly` and what you touched). Report files changed, tests seen red
first, gate results.
