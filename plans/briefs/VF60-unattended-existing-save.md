# VF60: an unattended save never pushes an Existing-repo save

Built Claude-direct from this brief: Codex's tool host timed out at start on this computer, so she changed nothing.
Two departures, both in the tests: the Existing record's branch is `persona/ari` (a `main` branch is refused when the
record is read, so the old Existing case compared two errors), and the say-it-once test runs one tick (a mocked
apply does not settle the change, which the real apply does).

The weekly tick (`builder/api/src/weekly.rs`, `apply_approved_in`) applies an approved change and then saves the
assistant through `crate::save::save_if_set_up` (`builder/api/src/save.rs`). For an assistant whose save is an
existing repo on this computer (`SaveRecord::Existing`), that runs git with the person's own setup: the repo's own
`pre-push` hook (or whatever `core.hooksPath` names) runs with nobody watching, and every commit on the branch that the
remote lacks goes out, not only the change.

The rule, decided: **with nobody watching, Voice never commits or pushes an Existing-repo save.** The tick applies and
keeps the approved change; for an Existing-repo save it commits nothing, pushes nothing, runs no git at all, and prints
one sentence saying the change is kept and to open the assistant's Save page to save it. The Save button (the
attended save, `save_push_in`) is unchanged, hook and all. A GitHub save still goes out unattended, as today.

Read `AGENTS.md` first (public repo: no real person, no fixed paths). Change only the files named here.

## Tests first (red before the code)

1. `builder/api/tests/save.rs`:
   - Rename the uses of `save_if_set_up_in` to `save_unattended_in` (below).
   - `save_if_set_up_skips_absent_and_local_records_without_running_git` → rename to
     `save_unattended_skips_absent_and_local_records_without_running_git`; it now expects
     `UnattendedSave::NotSetUp` where it expected `None`. Keep the broken-`save.json` case as it is.
   - Replace `save_if_set_up_uses_the_existing_and_github_save_flow` with two tests:
     - `save_unattended_leaves_an_existing_repo_save_for_the_save_page_without_running_git`: write a
       `SaveRecord::Existing` record (any repo path, remote `origin`, branch `main`), call `save_unattended_in`
       with the same marker-writing failing git program the skip test uses (`Git::at(program)`), and assert it returns
       `Ok(UnattendedSave::LeftForSavePage)` and that the marker file does not exist (git never ran).
     - `save_unattended_uses_the_github_save_flow`: the existing GitHub record case, asserting
       `save_unattended_in(...) == save_push_in(...).map(UnattendedSave::Saved)`.
2. `builder/api/tests/weekly.rs`, `approved_tick_settles_external_answer_and_reports_apply_then_save`:
   - The save closure now returns `Result<UnattendedSave, Failure>`. Map the table: `Ok(Some(Said{..}))` →
     `Ok(UnattendedSave::Saved(Said{..}))`, `Ok(None)` → `Ok(UnattendedSave::NotSetUp)` (both the kept row and the
     reverted row).
   - Add the row `(true, Ok(UnattendedSave::LeftForSavePage), AfterApply::LeftForSavePage)`.
3. `builder/api/tests/weekly.rs`, a new test `existing_repo_save_left_for_the_save_page_says_so_once`, using the
   same re-run-in-a-child-process pattern as `failed_apply_retries_after_one_hour_and_preserves_approval` (its own env
   variable, `VOICE_TEST_SAVE_PAGE_CHILD`, `--exact <its name>`, `--test-threads=2`) so its stderr can be read. In the
   child: one approved change (`h.approved_change(Some(Choice::Approve))`), `apply_approved_in` with an apply closure
   returning `Ok(applied(true))` and a save closure returning `Ok(UnattendedSave::LeftForSavePage)`; assert one
   `Applied` with `after == AfterApply::LeftForSavePage`. Then call `apply_approved_in` a second time on the same home
   and assert it applies nothing (the apply closure is not called). In the parent: assert the child succeeded and that
   its stderr contains `Voice kept an approved change. Open the assistant's Save page to save it.` exactly once. If the
   second call does apply the change again, stop and report it; do not change the apply logic.

Run them and see them fail (compile errors count as red for the renamed items; the new row and the stderr test must
fail on their assertion or on the missing variant).

## The code

1. `builder/api/src/save.rs`:
   - Add, next to `save_if_set_up_in`:

     ```rust
     /// What a save with nobody watching did.
     #[derive(Debug, Clone, PartialEq, Eq)]
     pub enum UnattendedSave {
         /// A GitHub save, pushed from Voice's own copy.
         Saved(dto::Said),
         /// The assistant has no save, or is kept only on this computer.
         NotSetUp,
         /// An existing-repo save: nothing committed or pushed, so the person saves it from the Save page.
         LeftForSavePage,
     }
     ```

     If `dto::Said` lacks `Eq`, derive only `Debug, Clone, PartialEq`.
   - Rename `save_if_set_up_in` to `save_unattended_in` and `save_if_set_up` to `save_unattended`, returning
     `Result<UnattendedSave>`. Match the record: `None | Some(SaveRecord::Local)` → `Ok(UnattendedSave::NotSetUp)`;
     `Some(SaveRecord::Existing { .. })` → `Ok(UnattendedSave::LeftForSavePage)` with no git call and no write;
     `Some(SaveRecord::Github { .. })` → `save_push_in(...).map(UnattendedSave::Saved)`. Put a one-line comment on the
     Existing arm: an existing repo's hooks and other commits must not run or leave with nobody watching.
2. `builder/api/src/weekly.rs`:
   - Import `crate::save::UnattendedSave`; drop `Said` from the `dto` import only if nothing else uses it.
   - `apply_approved_in`'s `save` parameter becomes `&mut dyn FnMut(&str) -> Result<UnattendedSave, Failure>`.
   - Add `AfterApply::LeftForSavePage` (after `NoSave`).
   - Add the constant
     `const LEFT_FOR_SAVE_PAGE: &str = "Voice kept an approved change. Open the assistant's Save page to save it.";`
     next to `SAVE_FAILED`.
   - The match after a kept apply: `Ok(UnattendedSave::Saved(_))` → `Saved`; `Ok(UnattendedSave::NotSetUp)` →
     `NoSave`; `Ok(UnattendedSave::LeftForSavePage)` → `eprintln!("{LEFT_FOR_SAVE_PAGE}");` then `LeftForSavePage`;
     `Err(_)` unchanged.
   - The caller near the end (`&mut |slug| crate::save::save_if_set_up(...)`) calls `crate::save::save_unattended`.
3. `.ai/DECISIONS.md`: append a section at the end, in the file's style:

   `## 2026-12-16: with nobody watching, Voice never pushes an existing-repo save (VF60)`

   then one paragraph: the weekly tick applies and keeps an approved change; for an assistant saved to an existing
   repo it commits nothing, pushes nothing and runs no git, so that repo's own hooks never run and its other commits
   never leave on a timer, and it prints one sentence asking the person to save from the Save page. The Save button
   still runs that repo's hooks, with the person there. A GitHub save is pushed from Voice's own copy with Voice's own
   git setup, so it still goes out unattended.

Do not touch anything else (no UI, no DTO, no generated types).

## Verify

`cargo fmt`, then `cargo test --locked -j 3 -p voice-api --test save --test weekly -- --test-threads=2` and
`cargo clippy --locked -j 3 -p voice-api --all-targets -- -D warnings`, if your sandbox allows them. Report what ran
and its result. Do not commit; leave the changes in the working tree.
