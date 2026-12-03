# RU2.6f2b fix-up 3: match practice refusals the way practice.rs words them

Found by the runner running `builder/api/tests/review.rs`: `practice_maps_round_errors_after_the_model_call` fails
for its `waiting` case. `practice.rs` wraps every refusal as `Error::Invalid(text::practice_refused(<check>))`
(`invalid()` at the top of the file), so `review::practice_draft_in`'s `message == text::PRACTICE_OPEN` never matches.
The same test's `invalid` case also shows a wrong sentence: a round file damaged by someone else during the model call
is reported as "Claude's practice questions didn't fit", which blames Claude for a file problem.

- In `practice_draft_in`, map `practice::open_locked`'s error as:
  `Error::Invalid(m)` with `m == text::practice_refused(text::PRACTICE_OPEN)` → `PRACTICE_OPEN`;
  `Error::Invalid(m)` with `m == text::practice_refused(text::PRACTICE_QUESTIONS)` → `PRACTICE_FAILED`;
  anything else → `PRACTICE_SAVE`.
- In the test, the `invalid` case expects `PRACTICE_SAVE` ("Voice couldn't save the new practice round, so none is
  waiting."); rename that mode `damaged`. Nothing else in the test changes.
- Done means `cargo fmt --check` and `cargo test --locked -p voice-api --no-run`; the runner runs the suite. Don't commit.

## Also, from the repeat Verifier (PASS-WITH-SHOULD-FIX)

- In `practise` (`builder/api/src/weekly.rs`), the round rule `drafted >= slot` has no upper bound: a round stamped
  while the clock ran ahead, then corrected, would block every weekly draft until real time passed the stamp. Bound it
  like `same_week`'s window: skip only when `drafted.duration_since(slot)` is `Ok(d)` with
  `d < Duration::from_secs(336 * 3600)`. Add one test in `builder/api/tests/weekly.rs` next to
  `practice_drafted_five_days_after_the_slot_blocks_a_change_retry`: a closed round drafted 15 days after the slot,
  and the practice closure **is** called. Run `cargo test --locked -p voice-api --test weekly practice_ --
  --test-threads=2` (the weekly suite runs in your sandbox).
- `docs/spec/growth-loop.md`: the absent-field sentence also names weekly learning paused before the practice step
  and an invalid computer name.

## And the mapping test's setup

`practice_maps_round_errors_after_the_model_call` fails at `fs::set_permissions(h.state("growth"), ..)` with
NotFound for the `damaged` and `save` cases: nothing creates the assistant's growth folder before the model call, so
the stub's write (and chmod) fails and the call never reaches `open_locked`. Before `h.practice()`, in every case,
create `h.state("growth")` if it is missing (`fs::create_dir_all`) and set it to 0700. Change nothing else.
`cargo test --locked -p voice-api --no-run` must pass; the runner runs the suite.
