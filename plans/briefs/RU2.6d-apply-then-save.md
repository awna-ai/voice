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

## Verified since the first draft (read 2026-12-03, same commit)

- An approval made in either place leaves the change "approved, not applied": `refresh::pending`
  (`builder/grow/src/refresh.rs`) returns `(proposal, true)` while an `Approved` approval has no measurement, so
  `refresh::waiting` and `apply_refresh_in` accept it.
- An answer written elsewhere becomes an approval only when Voice settles the waiting file: `waiting::show` calls
  `settle_locked` (`builder/grow/src/waiting.rs`), and only `waiting_change_in` (the Assistants page's read) calls
  `show`. The weekly tick's `decide` (`builder/api/src/weekly.rs`) calls `refresh::waiting` and never settles, so
  today an answer made elsewhere sits unrecorded until someone opens the Assistants page.

## Decisions taken at the second look (this pickup)

5. **One apply path, in the weekly loop's tick.** On every tick (not only in a due week), for each assistant whose
   settings name this computer for weekly learning, before the due-week check and only while weekly learning is not
   paused: call `waiting::settle`, then, when `refresh::waiting` gives `(proposal, true)`, run the same work as
   `apply_refresh_in` for that change with a progress callback that does nothing. Then save by decision 2 when the
   change was kept. Approve in Voice keeps today's behaviour (it records the answer); the tick applies it within five
   minutes, so both answer places take the same path.
6. **A failed apply keeps the approval.** A Claude Code, consent or measuring failure leaves the change approved and
   unapplied, so the next tick tries again; it is logged with one plain line, as the loop logs today.

7. **The apply's outcome is read, not stored.** Kept or reverted comes from `store.measurements()` for the closed
   change's id; whether the assistant has a save comes from `read_record`. The waiting file stays as it is: another app
   writes it too, and every struct in it is `deny_unknown_fields`, so a new field there would break that app's reader.
   `ScheduleLine` keeps its values for the same reason (an older Voice reads the same log).

## Open points the next pickup decides before Codex starts

- **A failed save after a kept change:** how the page learns of it (decision 7 has no stored record of it), and
  whether the next tick tries the save again. Leaning: no retry from the tick; the page says the change isn't saved and
  points to the assistant's Save.
- **The page's lines**, worded in plain language, and the app-side save call (how the app builds the git, GitHub and
  token-store arguments `save_push_in` takes).
- **Tests:** api tests under `builder/api/tests/` (`weekly.rs`, `waiting.rs`) with a temp home, a fake drafter, a
  fake applier and a fake saver seam; UI tests in `builder/ui/src/screens/Assistants.test.ts` for each line.

## Outside this repo

The card has two more parts that live outside this repo and are tracked there; nothing in this brief depends on them.

## Gates

- Verifier: yes (it changes who approves a change to an assistant).
- Security review sub-task before the land.
- Walk owed (attended): the first weekly run on the named computer, answered once in Voice and once elsewhere.
