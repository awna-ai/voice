# VF64: a damaged growth file stops a practice round instead of turning its answers into refusals

Lane V, voice repo, crate `voice-grow`. Follow-up from VF63's security review (low, pre-existing). Skills, read first:
`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`. Read the repo's `AGENTS.md` (no real people, invented fixtures).

## The defect

`keep_answers_with` in `builder/grow/src/practice.rs` keeps each answered question through `keep` (by default
`keep::keep_locked`). It treats every `Err(Error::Invalid(_))` from `keep` as a refusal of the answer: it pushes the
question to `r.refused`, and once the loop ends it closes the round. But `keep` has two halves in
`builder/grow/src/keep.rs`:

- `check` looks at the answer itself (shape, length, hidden characters, the assistant's filters, a known area). Its
  `Error::Invalid` is a real refusal of the answer.
- `save` reads the growth folder: `store.next_id` (which reads `signals.jsonl` and `cases.jsonl`), `store.signals()`,
  `store.case_lines()`, then `CaseBook::new` and the two appends. A damaged line in either file comes back from
  `parse_lines` in `store.rs` as `Error::Invalid(text::damaged(..))`, and a store whose existing records clash comes
  back as `Error::Invalid` from `CaseBook::new` or `already_kept`. None of these says anything about the answer.

So one damaged line in the growth folder records every remaining real answer of the round as refused and closes the
round for good, instead of leaving it waiting until the file is mended.

## The fix (decided; build exactly this)

In `keep.rs`, make the existing `fn check` `pub(crate)`. Change nothing else in `keep.rs`.

In `keep_answers_with`, for each question still to keep, after building `signal` (the JSON bytes, unchanged) and
**before** anything reads the store:

1. Call `keep::check(store, member, filters, &signal, now)`.
   - `Err(Error::Invalid(_))`: the answer is refused. Push `q.n` to `r.refused`, add 1 to `result.refused`,
     `write(store, &r)?`, and `continue`.
   - `Err(e)` (any other error): `return Err(e)`.
   - `Ok(_)`: go on.
2. Read the signals and case lines once per call, lazily, with `?` (a read failure now returns its error; it is no
   longer left to `keep`). Replace the `records.get_or_insert_with(..)` of `Result`s and the
   `if let (Ok(signals), Ok(cases))` with an `Option<(Vec<Signal>, Vec<Case>)>` filled on first use from
   `store.signals()?` and `store.case_lines()?`. Remove the comment "Leave read failures to keep, …", which is no longer
   true.
3. The `already_produced_case` skip stays exactly as it is (VF63).
4. Call `keep(store, member, filters, &signal, now)`. `Ok(_)`: push to `r.kept`, add 1 to `result.kept`, then
   `write(store, &r)?` as today. **Any** error, `Error::Invalid` included, is returned with `?`: never turn it into a
   refusal. The round's progress so far is already written, the round stays open, and the next check (every 300 s in
   `builder/api/src/weekly.rs`, which logs and retries) or the person's repeat answer tries again.

Why this rule, so you don't "improve" it:

- The answer's own refusals are exactly what `keep`'s `check` says; everything after it is the store. Checking first,
  before the store is read, means an answer that would be refused is still refused while the folder is damaged, and a
  good answer is never refused because of the folder.
- `keep` calls `check` again inside; that second check is cheap and pure, so leave `keep` and the `Keep` type alone
  (tests inject a failing `keep` through it).
- Never drop an answer: on a store failure nothing is marked kept or refused for that question, and the round is not
  closed. `answer_with`'s existing rollback (it restores the round without the answer when nothing was kept or refused
  and returns the error to the person) stays as it is.
- Do not change the round file's schema, any public signature, `store.rs`, `weekly.rs`, or any message text.

## Tests first (red, then green)

In the `#[cfg(test)] mod tests` of `builder/grow/src/practice.rs`, with the existing invented fixture
(`fixture::Fixture`, `NOW`) and the same two-question draft the VF63 tests use:

1. **`a_damaged_case_file_leaves_the_round_open_and_refuses_nothing`.** Open the round and write it answered directly
   (`round.answer = Some(RoundAnswer { via: Via::Command, at: NOW.into(), picks: {1: 'a', 2: 'a'}, words: {} })`,
   then `write`), as the VF63 test does. Damage the case file:
   `write_private_at(&f.home, &f.member.slug, Some("growth"), "cases.jsonl", b"not a case\n")`. Call
   `keep_answers_locked`. Assert it returns `Error::Invalid`, and that the round file still has the answer, `kept` and
   `refused` empty and `closed` `None`, and `store.signals()` is empty. Mend the file (write `b""` the same way), call
   `keep_answers_locked` again, and assert `kept == [1, 2]`, `refused` empty, the round closed, the result counts 2
   kept and 0 refused, and `store.cases()` holds 2 cases.
2. **`a_damaged_signal_file_still_refuses_a_refused_answer`.** Same round, but answer question 1 with own words the
   fixture's filters leave out (`"My password is a secret."`, as `refusal_does_not_stop_other_answers_and_unanswered_is_counted`
   in `builder/grow/tests/practice.rs` does) and question 2 with pick `'a'`; damage `signals.jsonl` the same way.
   Call `keep_answers_locked`: it returns `Error::Invalid`, the round file has `refused == [1]`, `kept` empty and
   `closed` `None`. Mend the file and call again: `refused == [1]`, `kept == [2]`, closed, result `kept == 1` and
   `refused == 0` (question 1 was refused by the first call, so the second does not count it again).

Mutations, each run once and seen failing, then restored (`cp` a backup and `cmp` it back; never `git checkout`):

- `keep`'s `Err(Error::Invalid(_))` turned back into a refusal (the old arm restored): test 1 fails;
- the up-front `keep::check` removed (every error from `keep` returned): test 2 must fail; report whether the
  existing `refusal_does_not_stop_other_answers_and_unanswered_is_counted` fails too.

Run the existing suites too; nothing else may change behaviour. If an existing test expected a store failure to become
a refusal, stop and say so instead of changing the test.

## Done means

`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
`cargo test --locked -p voice-grow --lib -- --test-threads=2` and
`cargo test --locked -p voice-grow --test practice -- --test-threads=2` green. Say which mutations you ran and what
failed. Don't commit.
