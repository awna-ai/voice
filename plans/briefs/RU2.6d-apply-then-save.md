# RU2.6d: an approved change is applied in Voice and saved only when the assistant has a save (DRAFT)

**Status: draft, not yet sent to Codex.** V1 wrote this at pickup on 2026-12-03 from the card and the plan's RU2.6 step, as
the owner's ruling on how an approved change lands settles it. It holds the research and the decisions taken so far. The next pickup finishes the open
points below, makes the brief decision-complete, and only then sends it to Codex.

## Where things stand on `main` (read 2026-12-03, `origin/main` `25ff8b3b`)

- An answer only records the decision. `answer_waiting_change_in` (`builder/api/src/waiting.rs`) writes Approve or
  Decline into the waiting file through `voice_grow::waiting::answer` and returns the closed view. Nothing applies the
  change afterwards, whether the answer came from Voice or from elsewhere (another app may answer the same file).
- `apply_refresh_in` (`builder/api/src/review.rs`) applies and measures an approved change: it finds Claude Code,
  checks consent, needs `refresh::waiting` to return the change with `approved == true`, runs `apply::measure` (the
  backtest), then `apply::finish` (keep or revert). It calls no save. The Review screen's `Refresh.vue` calls it with a
  progress channel; the Assistants page (`Assistants.vue` `answer`) does not.
- The weekly loop (`builder/api/src/weekly.rs`) runs `run_due` on a thread every 300 seconds (`start_on_launch`). It
  drafts only for an assistant whose settings name a weekly-learning computer, and only on that computer.
- Saving: `voice_save::record::read_record(state_dir)` gives `None` (no `save.json`), `Local`, `Existing` or
  `Github`. `Saver::save_now_from` already returns `Saved::KeptLocal` for `Local` and refuses with
  `text::CHOOSE_FIRST` for `None`. The app-side call with real git, GitHub and the token store is `save_push_in`
  (`builder/api/src/save.rs`).

## Decisions taken (the owner's ruling, and this pickup)

1. Voice never pushes into a repo several assistants share and never runs a script from the member's repo. The only
   save is the assistant's own Voice save (`Existing` or `Github`).
2. After an approved change is applied and kept, Voice saves it when `read_record` gives `Existing` or `Github`.
   With `None` or `Local`, Voice pushes nothing and says so in one sentence, for example "Voice applied the change.
   It isn't saved anywhere yet, so the changed files stay in <name>'s folder." (final wording at the
   next pickup, in plain language).
3. A reverted change saves nothing.
4. A decline changes nothing and keeps the answers for the next change (already true on `main`; a test pins it).

## Open points the next pickup decides before Codex starts

- **Who runs the apply after an approval.** Leaning: one path for both places an answer can come from. The weekly
  loop's tick applies an approved, not-yet-applied change for an assistant with weekly learning on this computer, then
  saves per decision 2, and writes the outcome where the Assistants page reads it. The Approve button then shows "Voice
  tests the change and applies it in the next few minutes" instead of running the backtest in the foreground. To check:
  that `refresh::waiting` still returns `(proposal, true)` after an approval made elsewhere, and where an applied or reverted
  outcome is stored so the page can say it once.
- **What the Assistants page says** after the apply: kept and saved, kept and not saved (decision 2's sentence),
  reverted, or the apply failed (a Claude Code or consent failure must not lose the approval).
- **Tests:** api tests under `builder/api/tests/` with a temp home, a fake drafter and a fake saver seam; UI tests in
  `builder/ui/src/screens/Assistants.test.ts` for each line.

## Outside this repo

The card has two more parts that live outside this repo and are tracked there; nothing in this brief depends on them.

## Gates

- Verifier: yes (it changes who approves a change to an assistant).
- Security review sub-task before the land.
- Walk owed (attended): the first weekly run on the named computer, answered once in Voice and once elsewhere.
