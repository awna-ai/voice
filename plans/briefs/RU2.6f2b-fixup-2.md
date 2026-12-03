# RU2.6f2b fix-up 2: from the Verifier (FAIL) and the security review

Skills as in `plans/briefs/RU2.6f2b-weekly-practice.md`. Test-first: each change gets its test, seen red first.

1. **Must-fix: "drafted this week" is wrong.** `practise` (`builder/api/src/weekly.rs`) skips the draft when
   `schedule::same_week(drafted, slot)`, which is also true when `drafted` is less than 84 hours *before* the slot, so
   a round drafted on a Friday blocks the next week's round. Replace the rule: skip the closure (fields empty) only
   when **either** a line already in this assistant's schedule log for this week (`schedule::same_week(<line.week
   parsed>, slot)`, the way `due` matches a week) has `practice == Some(Practice::Drafted)`, **or** the round's
   `drafted` stamp parses and is at or after `slot`. Pass the `lines` `run_due_in` already read into `practise`.
   Tests in `builder/api/tests/weekly.rs`: a closed round drafted 3 days before the slot (closure called); a closed
   round drafted 5 days after the slot, on a retry an hour after a `Failed` change line (closure not called); a closed
   round drafted before the slot but a same-week line already says `practice: drafted` (closure not called).
2. **Should-fix: pause between the change step and the practice step.** After `decide` and before `practise`, if
   `paused_in(home)`, don't call `practise` (fields empty). Test: the draft closure pauses the folder; the practice
   closure is not called.
3. **Should-fix: the sentences after the model call.** In `review::practice_draft_in`, map `practice::open_locked`'s
   error: `Error::Invalid(m)` where `m == text::PRACTICE_OPEN` (use the constant `practice.rs` uses) → `PRACTICE_OPEN`;
   any other `Error::Invalid` → `PRACTICE_FAILED`; anything else → a new `PRACTICE_SAVE`: "Voice couldn't save the new
   practice round, so none is waiting." Change `PRACTICE_FAILED` to "Claude's practice questions didn't fit, twice, so
   no round was saved." (drop "Voice tries again next week."). A missing `decisions.md` gives a new
   `PRACTICE_NOT_BUILT`: "Build the assistant first: there's nothing to practise yet." instead of `NOT_BUILT_YET`.
4. **Security low: make the order check real.** Before `open_locked`, check that `order` is a permutation of `kinds`
   (same length, and sorted copies equal); otherwise return `PRACTICE_FAILED` with no file written. The `expect`s stay.
   Test with the stub's `bad` switch or a new switch that repeats a kind, if `interview::check` lets one through;
   if `check` already refuses every such draft, say so in your report and add no test.
5. **Nit: the keep step's stderr sentence** becomes "Voice couldn't read or keep an assistant's practice round. It
   tries again at the next check."
6. **Doc** (`docs/spec/growth-loop.md`, the practice paragraph): "at most one round a week" means at most one drafted
   per weekly slot; an absent `practice` field means the assistant's weekly learning runs on another computer, or a
   round was already drafted this week.

Not in this fix-up (recorded for later): a keep whose round write fails after the case was saved keeps the same
answer again at the next check.

Done means: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
`cargo test --locked -p voice-grow --test practice -- --test-threads=2`. Your sandbox can't run the `voice-api`
weekly and review suites (they bind sockets); write those tests anyway, make them compile
(`cargo test --locked -p voice-api --no-run`), and the runner runs them. Don't commit.
