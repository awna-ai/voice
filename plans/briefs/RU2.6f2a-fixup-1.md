# RU2.6f2a fix-up 1: no answer kept twice, plainer sentences, pinned tests

From the security review (one medium) and the Verifier's pass on `f867dbe3` (PASS-WITH-SHOULD-FIX). Skills as in
`plans/briefs/RU2.6f2a-practice-round-file.md`. Change only what is listed.

1. **A partial keep is never rolled back** (`builder/grow/src/practice.rs` `answer`). Today, when keeping fails with
   an error other than `Invalid` after an earlier question was kept, `answer` writes back the file from before the
   answer, erasing `kept`, so answering again keeps that answer a second time. New rule: on that error, re-read the
   file; write `before` back only when its `kept` and `refused` are both empty; otherwise leave the answered, not-closed
   file as it is and return the error.
2. **Answering again resumes** (`answer`). When the round is answered and not closed, and the given picks and words
   (words trimmed) equal the stored ones, `answer` calls `keep_answers_locked` instead of refusing, so a retry of the
   same command finishes the round. Different answers still get `PRACTICE_ANSWERED`.
3. **Sentences** (`builder/grow/src/text.rs`):
   - `practice_refused`'s ending ", so Voice left the file as it is." goes only on the sentences about the file's state
     (link, regular, mode, owner, size, shape, member). Missing, other round, closed, answered, open, questions and
     answers are plain sentences ending with a full stop. Keep the wording otherwise.
   - `practice_kept` handles the singular: "1 answer became a test", "Voice refused 1", "1 question had no answer".
     Update the CLI tests that pin it.
4. **Tests** (`builder/grow/tests/practice.rs`, `builder/cli/tests/growth.rs`), red first:
   - Two answered questions where the second keep fails with a non-`Invalid` error (reuse the I/O failure the existing
     `keep_resumes_progress_and_io_failure_takes_answer_back` test makes, after the first case is kept): the file keeps
     the answer and `kept == [1]`; running the same answer again (or `keep_answers`) keeps only question 2, closes the
     round, and the signals and cases hold question 1 once. This also pins the write after each question.
   - The existing resume test asserts `closed` is set.
   - `growth show` does not print a closed round.
   - `kinds`: a near-miss row with `n` exactly 5 counts.

Mutations, each run once and seen failing: restore the unconditional rollback; drop the write after each question;
drop the resume equality branch; `n > 5`.

Done means: `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, and the practice and growth
tests (`cargo test --locked -p voice-grow --test practice` and `-p voice-cli --test growth`, `--test-threads=2`) green.
Don't commit.
