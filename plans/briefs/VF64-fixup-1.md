# VF64 fix-up 1: a store error from `keep` itself is not a refusal

Follow-up to `plans/briefs/VF64-store-failure-not-refusal.md`, in the same worktree, on top of your uncommitted
change (keep it as it is). Same skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`.

## Why

Your mutation report showed a gap in the brief: restoring the old `Err(Error::Invalid(_)) => refused` arm after
`keep(..)` survives, because a damaged file is now caught by the up-front `store.signals()?` / `store.case_lines()?`
read before `keep` runs. The arm still matters: `keep::save` can return `Error::Invalid` with a store that reads fine
(`CaseBook::new` on clashing case lines, `already_kept`, a file damaged between the read and the save). Nothing tests
that it is returned rather than recorded as a refusal.

## What to build (tests only; no production change)

In `builder/grow/src/practice.rs` `mod tests`:

1. Add a small private helper that opens the two-question round the new tests share and writes it answered, for
   example `fn answered(store: &Store, picks: BTreeMap<u8, char>, words: BTreeMap<u8, String>) -> Round`, and use it in
   `a_damaged_case_file_leaves_the_round_open_and_refuses_nothing`, `a_damaged_signal_file_still_refuses_a_refused_answer`
   and the new test. Leave the VF63 tests as they are.
2. **`a_store_error_from_keep_is_returned_not_refused`.** Answer both questions with pick `'a'`. Call
   `keep_answers_with` with a closure that returns `Err(Error::Invalid(text::already_kept("sig-2026-03-04-001")))` on
   every call (the store reads fine, so the up-front read passes). Assert the call returns `Error::Invalid`, and the
   round file still has the answer, `kept` and `refused` empty, and `closed` `None`. Then call `keep_answers_locked`
   and assert `kept == [1, 2]`, `refused` empty, the round closed, and the result counts 2 kept and 0 refused.

## Mutation (run once, see it fail, restore with `cp` and `cmp`; never `git checkout`)

- Restore the old arm (`Err(Error::Invalid(_))` from `keep(..)` pushes to `r.refused` and goes on): the new test must
  fail. Also re-run the brief's second mutation (the up-front `keep::check` removed): the signal-file test must fail.

## Done means

`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
`cargo test --locked -p voice-grow --lib -- --test-threads=2` and
`cargo test --locked -p voice-grow --test practice -- --test-threads=2` green. Report both mutations. Don't commit.
