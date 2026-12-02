# VF56 fix-up 2: Python's chunk refuses an out folder that is a link

Card: VF56 (`zl1G4mdM`). Branch `lane-v1/VF56`. Found by the slice's Verifier (should-fix).

## The problem

`cmd_chunk` in `scripts/crew_decisions.py` calls `private_directory(out)`. `private_directory` runs
`Path(path).expanduser().resolve()` before its `O_NOFOLLOW` walk, so when `--out-dir` is itself a symlink,
`resolve()` follows it and the walk opens the link's target. VF56's new clean-up then removes
`train-NN.jsonl` and `heldout-NN.jsonl` regular files in that target folder. The Rust side refuses the same
setup (`builder/ingest/src/private.rs`, `place_directory`, the message at line 45: "… is a link or not a folder:
Voice writes your history only into a real folder. Move it away and try again"). The spec says the clean-up
never goes through a link.

## What to change

Only `cmd_chunk` in `scripts/crew_decisions.py`. Do not change `private_directory` (other commands use it, and
their behaviour stays as it is).

1. Right after `out = Path(args.out_dir)`, expand the user part: `out = Path(args.out_dir).expanduser()`.
2. If `out.is_symlink()`, raise `Failed(f"{args.out_dir} is a link or not a folder: Voice writes your history only into a real folder. Move it away and try again")`
   (the same sentence as Rust, with the path the user gave). Nothing is removed or written.
3. Close the race between that check and the open: open the folder with
   `private_directory(out.parent.resolve() / out.name)` instead of `private_directory(out)`, so only the parent is
   resolved and the last part is opened by the existing `O_NOFOLLOW` walk. A link swapped in after the check
   then fails the open with `ELOOP` (an `OSError`). Catch `OSError` whose `errno` is `errno.ELOOP` or
   `errno.ENOTDIR` around that one `private_directory` call and raise the same `Failed` sentence from it. Any
   other `OSError` propagates as today. Import `errno` if the file does not already.
   - When `out.name` is empty (an out dir of `.`), keep `private_directory(out)` as today; `Path(".").name` is `""`.

### Correction to step 3 (after the first pass)

Step 3 as written does not close the race: `private_directory` resolves the whole path it is given, the last
part included, so `private_directory(out.parent.resolve() / out.name)` still follows a link swapped in at
`out.name`. Replace step 3 with this, keeping steps 1 and 2 and the `.` case:

- `parent_fd = private_directory(out.parent)` (resolving the parent is fine).
- Then, against that descriptor: `os.mkdir(out.name, 0o700, dir_fd=parent_fd)` ignoring `FileExistsError`, and
  `fd = os.open(out.name, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=parent_fd)`, the same flags
  `private_directory` uses. Close `parent_fd` in a `finally` once `fd` is open or the open failed.
- Map `ELOOP` and `ENOTDIR` from that `os.open` (and only from it) to the same `Failed` sentence; any other
  `OSError` propagates.
- Add a second test, `test_chunk_refuses_a_link_swapped_in_after_the_check`: patch the module's
  `Path.is_symlink` is not practical across a subprocess, so instead import `crew_decisions` in-process the way
  other in-process tests in `tests/` do if one exists; if no in-process pattern exists in the tests folder, skip
  this second test and say so. Do not invent a new harness.

## Tests first (red, then green)

In `tests/crew_labels_test.py`, class `Labels`, add `test_chunk_refuses_an_out_folder_that_is_a_link`:

- Make a real folder `elsewhere` under the test root with a regular file `train-05.jsonl` containing `keep`.
- Make `chunks` a symlink to `elsewhere`.
- Run `chunk --corpus d.jsonl --out-dir chunks --size 1` (use the class's existing helpers, as the other chunk
  tests do).
- Assert the command fails (non-zero exit), its output contains `is a link or not a folder`, `chunks` is still a
  symlink, `elsewhere/train-05.jsonl` still reads `keep`, and `elsewhere` holds no other file.

Run it against the current code first and confirm it fails on its assertion (the file is removed today), then
make the change and run `python3 tests/crew_labels_test.py` green. Invented data only.

## Rules

- Follow the repo's `AGENTS.md`: no real person's name, handle or data anywhere; no fixed paths.
- Code quality: `~/.codex/skills/code-quality/SKILL.md`. Test-first: `~/.codex/skills/tdd-skill/SKILL.md`.
- Do not commit. Claude reviews the diff and commits it.
