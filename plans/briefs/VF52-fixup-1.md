# VF52 fix-up 1: `distil-in` too, stale chunk files, and the refusals pinned before the state folder

Branch `lane-v1/VF52` (head `95c1f6b`). Read `plans/briefs/VF52-stored-readers-drop-fenced-records.md` first; this
fix-up keeps every decision there except where it says otherwise.

## Why (the Verifier's FAIL)

1. **Must-fix:** `distil-in` reads the stored corpus itself (`bootstrap/PROMPT.md` passes
   `--corpus ~/.claude/state/$S/decisions.jsonl`) and writes each train record's text into the group files the
   distil sub-agents read. The first brief wrongly said it reads only chunks. Python `cmd_distil_in` has no fence
   check, so a record labelled before its fence was added is written out; and since `chunk` now drops fenced
   records, labels made from the chunks lack their ids and `distil-in` crashes with a bare `KeyError`. The Rust
   `voice distil-in` (`builder/cli/src/main.rs` `distil_in`) has no `refuse_compartment_map`.
2. **Should-fix:** `chunk` never removes older chunk files in `--out-dir`. Two chunks before a fence, one after:
   `train-02.jsonl` stays, fenced text included, and PROMPT.md's labelling loop globs `chunks/*.jsonl`.
3. **Should-fix:** "refuses before any lock" is not pinned for the Rust commands: moving the `chunk` refusal after
   `history_lock_existing` left every test green.

## The changes

- Python `cmd_distil_in`: iterate `unfenced(m, read_jsonl(args.corpus), "distil-in")` instead of the raw corpus.
  Nothing else changes (a fenced record's label, if present, is simply unused).
- Python `cmd_chunk`: after `os.close(private_directory(out))` and before writing, delete every **regular file**
  directly in `out` whose name matches `^(train|heldout)-[0-9]+\.jsonl$` (use `os.scandir`, check
  `entry.is_file(follow_symlinks=False)`, `os.unlink`; never recurse, never touch other names or links). Add one
  line to the usage text's `chunk` entry if there is one (search for `chunk --corpus`), else none: `Earlier train-
  and heldout- chunk files in the folder are removed first.`
- Rust `distil_in`: `refuse_compartment_map(&member, &member_dir, "distil-in")?;` right after `member_and_home`,
  before `history_lock_existing`. Confirm the Python subcommand is spelled `distil-in` in `parser_for`, so the
  refusal message names a real command.

## Tests first (red, then green), invented names only

Python, `tests/crew_decisions_test.py`, class `Compartments`, reusing `stored_reader_rows`, `store_reader_rows`,
`add_later_reader_fence`:

1. `test_distil_in_drops_a_stored_record_a_later_fence_covers`: train rows for both projects, labels for both ids
   (categories from the member's codebook groups: read `ADA`'s codebook in the test file to pick real ones), fence
   added after; `distil-in` exits 0, no file under the out dir contains the secret text, the work record is there,
   stderr is `distil-in: left out 1 record from a fenced folder\n`.
2. `test_distil_in_runs_with_labels_made_from_fenced_chunks`: same, but labels only for `work`; exits 0 (no
   KeyError).
3. `test_chunk_removes_earlier_chunk_files`: chunk both train rows with `--size 1` (two train files), add the fence,
   chunk again into the same folder: `train-02.jsonl` no longer exists, no file contains the secret text; a file
   named `notes.txt` placed in the folder beforehand is untouched.

Rust, `builder/cli/tests/compartment_refusal.rs`:

4. `distil_in_refuses_a_map` (seed, map, snapshot unchanged, `assert_refused` with
   `--corpus decisions.jsonl --labels labels.json --out-dir distil`).
5. For each of `chunk`, `split`, `tally`, `distil-in`: a `<command>_refuses_a_map_before_the_state_folder_exists`
   test shaped like `merge_refuses_a_map_before_the_state_folder_exists` (no seed, map added, `assert_refused`,
   `.claude/state` does not exist). One test looping over the four commands is fine.

Mutation check: remove the distil-in call (Python and Rust) and the chunk clean-up, and move each Rust refusal after
the lock: each must go red. Restore with `cp` and `cmp`, never `git checkout --`.

## Gate

`python3 -m unittest tests.crew_decisions_test`, `cargo fmt --check`,
`cargo test --locked -p voice-cli --test compartment_refusal`, `cargo clippy --all-targets --locked -- -D warnings`.
Do not edit `.ai/handoffs/persona-builder.md`; Claude writes the record. Don't try to commit (your sandbox can't
write the git folder); leave the changes in the worktree and report each command's result and each mutation.

## Skills

`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/security-and-hardening/SKILL.md`,
`~/.codex/skills/code-quality/SKILL.md`. Follow `AGENTS.md`.
