# RU2.6d1 fix-up 1: a capped retry, honest lines, and the failing test

From the security review and the Verifier on `lane-v1/RU2.6d-r2` at `98fe66a7` (2026-12-03). Build exactly this on top
of that commit; the parent brief is `plans/briefs/RU2.6d-apply-then-save.md`. Skills as there
(`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md`). Tests first. Leave everything
uncommitted (your sandbox can't write this worktree's git metadata); write a proposed message for the tests and one for
the code to `/tmp/ru26d1-fixup1-tests.txt` and `/tmp/ru26d1-fixup1-code.txt`, each ending
`(written by Codex; lane: V1)`.

## 1. Cap the retries of a failed apply (security review, medium)

Today a change whose apply fails after the model calls is retried every hour forever, spending the person's Claude plan
with nobody watching. In `builder/api/src/weekly.rs`:

- `FAILED_APPLY` keeps, per `(home, slug, change id)`, the time of the last failure and the number of failures.
- A change with 3 failures is never tried again in this process. On the third failure print, once, instead of
  `APPLY_FAILED`: `const APPLY_STOPPED: &str = "Voice couldn't test an approved change after three tries, so it stopped trying. Open the assistant's Review page to test it.";`
  Between failures the one-hour back-off stays as it is.
- A panic inside `apply` counts as a failure: wrap the call in `std::panic::catch_unwind(AssertUnwindSafe(..))`, as
  `builder/api/src/reader.rs` does, and treat `Err` like an apply `Err`.

## 2. A failure after the change was measured is not retried (Verifier, should-fix)

`apply::measure` saves the measurement before `apply::finish` runs, so when `finish` fails the change is no longer
waiting and "try again in an hour" is false. After an apply `Err`, read `refresh::waiting` again: when it no longer
gives this change as `(proposal, true)`, print `const APPLY_UNFINISHED: &str = "Voice tested an approved change but couldn't finish it. Open the assistant's Review page to check it.";`,
push `AfterApply::Failed`, and record nothing in `FAILED_APPLY`.

## 3. The Approved line only promises what will happen (Verifier, should-fix)

In `builder/api/src/waiting.rs` `approved_next` and `builder/api/src/dto.rs`:

- Remove `ApprovedNext::TestsOn` and its line in `builder/ui/src/screens/Assistants.vue`. A change's approval lives in
  this computer's private state, and nothing carries it to another computer, so another computer never tests it.
  Another computer, or an unreadable name here (`this_computer` `None`), gives `TestOnReview`.
- While weekly learning is paused (`crate::weekly::paused_in(home)`), give `TestOnReview`: the tick does nothing then.
- Regenerate the ts-rs exports.

## 4. The failing waiting test

`cargo test --locked -p voice-api --test waiting approved_next_tests_here_and_saves_only_repo_records` fails outside
your sandbox at `builder/api/tests/waiting.rs:383` (the answer path's `next`). Find why it passed in your sandbox and
fails outside it, and fix the test or the code, whichever is wrong; say which and why.

## Tests

- `weekly.rs`: three failures 61 minutes apart, then a fourth tick 61 minutes later calls `apply` no more (3 calls in
  total); a panicking `apply` counts as a failure and the tick returns normally; an `apply` that writes the change's
  measurement and then returns `Err` (use `Store::save_measurement` or the store's own writer) gives `Failed` and is
  not tried again an hour later.
- `waiting.rs`: other computer and `None` give `TestOnReview`; paused gives `TestOnReview`.
- `Assistants.test.ts`: drop the `testsOn` case.
- Mutation check: change the cap from 3 to 4 and confirm a test fails; restore from a `cp` backup, `cmp`.

Run at most 2 test threads. Done means `cargo fmt --check`, `cargo clippy -p voice-api --all-targets --locked -- -D
warnings`, `cargo test --locked -p voice-api --test weekly --test waiting --test save -- --test-threads=2`, and
`pnpm -C builder/ui exec vitest run --maxWorkers=2 src/screens/Assistants.test.ts` pass.

## Not in this fix-up (recorded as follow-ups)

- An Existing save runs that repo's own `pre-push` hook and pushes the whole branch: the Save button's behaviour on
  `main`, now reached unattended. A question for the owner, not a code change here.
