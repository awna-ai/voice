# VF56 fix-up 1: Python's chunk lists the old chunk names first, then removes them

Card: VF56 (`zl1G4mdM`). Branch `lane-v1/VF56`. Found by the slice's security review (low).

## The problem

`cmd_chunk` in `scripts/crew_decisions.py` removes earlier chunk files while `os.scandir(fd)` is still
iterating over the same folder. POSIX leaves it unspecified whether a directory stream returns, skips or
repeats entries when the folder changes during the read. The Rust side (`remove_private_files_matching_at` in
`builder/ingest/src/private.rs`) already lists the names first and unlinks afterwards. Python should do the
same, so both languages behave alike and the iteration never runs over a folder it is changing.

## What to change

Only `cmd_chunk` in `scripts/crew_decisions.py`. Keep everything else as it is.

1. Read the matching names into a list inside a `with os.scandir(fd) as entries:` block, so the iterator is
   closed before any unlink. A name matches when `CHUNK_NAME.fullmatch(entry.name)` and
   `entry.is_file(follow_symlinks=False)`, exactly as today.
2. After the `with` block, loop over that list and call `os.unlink(name, dir_fd=fd)`, ignoring
   `FileNotFoundError` only, exactly as today.
3. The `try`/`finally: os.close(fd)` around the whole thing stays.

No new names, no helper function, no change to the regex, the counts, the writes or the printed line.

## Tests

The behaviour does not change, so no new test can observe it. The existing tests must stay green:

- `python3 tests/crew_labels_test.py`
- `cargo test --locked -p voice-cli --test steps_parity` (the parity case `stale` runs Python's chunk too)

Run the Python one. If your sandbox cannot run `cargo`, say so; Claude runs it.

## Rules

- Follow the repo's `AGENTS.md`: no real person's name, handle or data anywhere; no fixed paths.
- Code quality: `~/.codex/skills/code-quality/SKILL.md`. Test-first rules: `~/.codex/skills/tdd-skill/SKILL.md`.
- Do not commit. Claude reviews the diff and commits it.
