# RU2.6c fix-up 1: the Verifier's should-fixes

Builds on `plans/briefs/RU2.6c-assistants-approve-decline.md` (read it first) and the code already on this branch.
Same skills, same rules, same commands. Change only what is listed here. Tests first for each item, then the code.

## 1. The page uses what the backend says about a closed change (`builder/ui/src/screens/Assistants.vue`)

Today a re-read infers "answered elsewhere" from "was shown, now not waiting". Replace that with the backend's
answer. On any read (load, focus, or the re-read in item 3) of a slug whose change the page showed as waiting, when
the page has not already set a line for that change:

- `view.closed` with `decision === 'superseded'` → the superseded line from the first brief, whatever `elsewhere`
  says (a change can close as superseded with nobody answering it);
- `view.closed` with `elsewhere: true` (approved or declined) → "The change to {name} was answered elsewhere.";
- `view.closed` with `elsewhere: false` (approved or declined) → the same approved or declined line the page shows
  after its own click (the person answered here, but the page missed the result);
- no `change`, no `closed`, no `refused` → show nothing new (the file is gone; don't claim anything);
- `refused` → the refused sentence, as today, and no elsewhere line.

Put the decision-to-line mapping in one function used by both the click and the re-read.

## 2. An answer that was recorded is reported as recorded (`builder/api/src/waiting.rs`)

In `answer_waiting_change_in`, don't re-read after `Ok(Outcome::Settled { change, decision })` or
`Ok(Outcome::Superseded { change })`. Return the view built from the outcome:
`WaitingChangeView { change: None, closed: Some(WaitingClosed { id: change, decision, elsewhere: false }), refused: None }`,
with `Decision::Approved` → `Approved`, `Decision::Rejected` → `Declined`, superseded → `Superseded`. (Re-reading
takes the lock a second time and can fail as busy after the answer is already saved.)

## 3. A failed answer re-reads that assistant (`Assistants.vue`)

After an answer fails, keep showing its error and re-read that one slug (split the per-slug part of `readWaiting`
into a function both use). The re-read applies item 1 but must not clear the answer's error; a later load or focus
read clears it as today.

## Tests to add

Rust, `builder/api/tests/waiting.rs`:
- answer here, then the decisions change so settling supersedes it (or the change is superseded at answer time,
  whichever the fixture can reach): `answer_waiting_change_in` returns `closed` superseded with `elsewhere: false`;
- a change superseded with no answer (change the decisions, then `waiting_change_in`): `closed` superseded,
  `elsewhere: true`;
- declined through the command (`Via::Command`, decline) → `closed` declined, `elsewhere: true`;
- after a change closes, a new draft → `waiting_change_in` returns the new `change`.

UI, `src/screens/Assistants.test.ts`:
- a re-read returning `closed: { decision: 'approved', elsewhere: false }` after a shown change → the approved line,
  not the elsewhere line;
- a re-read returning `closed: { decision: 'superseded', elsewhere: true }` → the superseded line;
- a re-read returning `refused` after a shown change → the refused sentence and no elsewhere line;
- a focus read that starts before a click and resolves after the answer is discarded (the approved line stays, no
  buttons come back);
- a later read with a new change (different id) replaces the old line with the new block;
- a failed answer calls `waitingChange` again for that slug and keeps the error shown.

Mutations (report each, `cp` backup, `cp` restore, `cmp`): drop `state.read++` in `answer` → the stale-read test
fails; ignore `closed.elsewhere` (always show the elsewhere line) → the `elsewhere: false` test fails.

## Commit

Leave everything uncommitted (your sandbox can't write git); list the test files you changed in
`target/ru26c-fixup1-tests.txt`. Report the red results, the green results, the mutations, and what you couldn't run.
