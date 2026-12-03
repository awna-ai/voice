# RU2.6f2a fix-up 2: test the rollback guard's kept half on a first answer

From the repeat Verifier's pass on `e8faa717` (PASS-WITH-SHOULD-FIX). Skills as in
`plans/briefs/RU2.6f2a-practice-round-file.md`.

- **The gap:** `answer` (`builder/grow/src/practice.rs`) rolls back a failed first answer only when the re-read file
  has empty `kept` and `refused`. No test covers the `kept` half on the first-answer path: changing the guard to
  `progress.refused.is_empty()` alone passes every test. Today the kept-then-fail case is only reached through the
  resume branch, by hand-editing the file.
- **Add one test**, red first, in `builder/grow/tests/practice.rs`: a round with two answered questions, one
  `answer` call in which question 1 is kept and question 2's keep fails with an error that is not `Error::Invalid`.
  Assert the file still holds the answer with `kept == [1]`, and that answering again with the same answers keeps only
  question 2 (question 1's case appears once).
- **How to make only the second keep fail:** prefer a way that needs no production change (for example, a member
  setting or store state that lets the first keep succeed and makes the second hit an I/O error). If none exists, add
  the smallest seam: a private `answer_with(…, keep: &mut dyn FnMut(&Store, &Member, &Filters, &[u8], &str) ->
  Result<keep::Kept>)` that `answer` calls with `keep::keep_locked` (thread the same parameter through a private
  `keep_answers_with`), and a unit test inside `practice.rs` that calls `answer_with` with a keep that succeeds once,
  then returns an I/O error. No behaviour change and nothing new in the public API.
- Mutation, run once and seen failing: the guard as `progress.refused.is_empty()` alone.

Done means: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
`cargo test --locked -p voice-grow --test practice -- --test-threads=2` and `cargo test --locked -p voice-grow --lib
-- --test-threads=2` green. Don't commit.
