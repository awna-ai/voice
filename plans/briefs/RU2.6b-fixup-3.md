# Brief: RU2.6b fix-up 3, a computer clock set back across Monday 09:30 still finds the week done

You are Codex. Worktree: the voice repo checkout you were started in (`-C`), branch `lane-v1/RU2.6b` at `8ee0f3e7`.
**Write the code and tests only; leave everything uncommitted.** Same skills and repo rules as the earlier RU2.6b
briefs. Small change: touch only the lines named here.

## The defect (third Verifier pass, should-fix)

If the computer's own clock is set back across Monday 09:30 with the time zone unchanged (line `week` W, `at`
W + 5 min, clock stepped back to W − 1 min), the slot becomes W − 168 h, so `week − slot` is exactly 168 h and
`schedule::same_week`'s upper bound (`< 168 h`) no longer counts the line: a second run in the same real week.

## The fix (decided)

1. `builder/grow/src/schedule.rs` `same_week`: the upper bound becomes **less than 336 hours (two weeks)**; the lower
   bound stays greater than −84 hours. The upper bound only matters when local time has gone back, so it never blocks
   a forward week. Update its doc comment: a line counts when its week is up to three and a half days before the
   current slot or up to two weeks after it (time zone moved west or the clock was set back); the next week's slot is
   always at least 142 hours after it, so the next week is never blocked.
2. Tests in `schedule.rs`: the boundary cases move to +336 h − 1 s true and +336 h false (−84 h + 1 s true and −84 h
   false stay); add `clock_set_back_across_monday_slot_does_not_repeat_a_finished_week`: line week W, at W + 5 min,
   `drafted`; now = W − 60 s with `wall(1, 9, 29, 0)`; assert `week_start` returns W − 168 h and `due` is false.
3. `builder/api/tests/weekly.rs`, the unsaved-log test: add a second scenario with a fresh unique slug where the failed
   save happens on the Sunday before the next slot (slot + 6 days + 14 h, wall `(0, 23, 30, 0)` style matching that
   instant), then at the next week's slot with the log writable again the drafter runs. This pins that the hold stores
   the slot, not the time of the failure.
4. `docs/spec/growth-loop.md`, the weekly rule sentence: "a line counts for the current week when its week is up to
   three and a half days before the current Monday 09:30 slot or up to two weeks after it, so a daylight-saving
   change, a trip to another time zone or setting the computer's clock back can't cause a second run in one week."

## Before you finish

`cargo fmt`, `cargo clippy --all-targets --locked --jobs 2 -- -D warnings`,
`RUST_TEST_THREADS=2 cargo test --locked --jobs 2 -p voice-grow schedule` and
`RUST_TEST_THREADS=2 cargo test --locked --jobs 2 -p voice-api --test weekly`. Report files changed, tests seen red
first, gate results.
