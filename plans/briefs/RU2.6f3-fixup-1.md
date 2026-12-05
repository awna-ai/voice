# RU2.6f3 fix-up 1: a same-day redraft resets the practice form

Lane V, voice repo, card `guRLXK2p`, branch `lane-v1/RU2.6f3`. This fixes the Verifier's one should-fix on the
first pass. Read `plans/briefs/RU2.6f3-assistants-practice-round.md` first; everything in it still holds.

Skills, read first: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/frontend/SKILL.md`. Read the repo's `AGENTS.md` too: invented fixtures only.

## The problem

`readPracticeFor` in `builder/ui/src/screens/Assistants.vue` (around line 69) keeps the person's choices when the
re-read round has the same `id`. A round's id is `practice-YYYY-MM-DD` (`builder/grow/src/practice.rs`), so a round
closed somewhere else and a new one drafted the same day carries the same id with different questions. Then:

- the old picks and words stay on screen against the new questions, and could be saved against them;
- a new question number that is missing from `choices` makes `choices[question.n]!.choice` throw at render.

## The fix

Treat a re-read round as **the same round** only when its `id` matches the shown one **and** its questions match the
shown ones: the same count, and for each position the same `n` and the same `question` text. Anything else is a new
round: reset the choices (every question `skip`, words `''`) and clear `line`, as the different-id branch does today.

- Keep the shown round's questions where you can compare them. Store the compared key in the existing
  per-assistant state (for example replace `shownId` with a `shownKey` string built from the id and each
  question's `n` and text, joined so two different rounds can't produce the same key, such as
  `JSON.stringify([id, questions.map(q => [q.n, q.question])])`). Keep the rest of the state shape.
- The "answered somewhere else" branch keys off "a round was shown" exactly as before.
- Change nothing else: no backend change, no new wording, nothing in `builder/grow`.

## Tests first (red, then green)

In `builder/ui/src/screens/Assistants.test.ts`, with the existing practice helpers:

1. **Same id, different questions resets.** Show a round, pick Q1 `b` and choose own words with text for Q2. A focus
   re-read returns the same `id` with different question text for Q1 and a third question `n: 3`. Expect every
   question's `Skip this question` checked, no own-words textarea shown, and the new Q3 legend rendered (no throw).
2. **A failed save followed by a failed re-read keeps the save's error.** `answerPracticeRound` rejects, then the
   re-read `practiceRound` rejects too. Expect `Voice couldn't save your answers. Try again.` (or the failure's own
   message) still shown, and the pick and words kept.

Run test 1 against the current file and see it fail on its assertion (or the render throw), then fix. Test 2 may
already pass: if so, say so in your report; it pins existing behaviour.

**Mutation:** with a `cp` backup, make the same-round check compare the id only again: test 1 fails. Restore with `cp`
and check with `cmp` (never `git checkout`).

The existing same-id test ("same-id focus reads preserve words …") must still pass: its re-read returns the same
questions.

## Verify before you report

In `builder/ui`: `pnpm test --maxWorkers=2`, then `pnpm run typecheck`. The dependencies are already installed.

Commit with `git commit -F <file>`, no AI trailer, in one commit whose message starts
`ui: RU2.6f3 fix-up 1, ` and ends `(written by Codex; lane: V1)`. Commit this brief with it.

Report every command's result, the red, and the mutation.
