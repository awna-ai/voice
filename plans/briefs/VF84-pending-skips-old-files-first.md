# VF84: `pending` skips an old transcript before it works out where it belongs

Card `qj71Oh8S` (lane V). For Codex. Skills to load first: `~/.codex/skills/tdd-skill/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`. Read `AGENTS.md`.

## The problem

`cmd_pending` in `scripts/crew_decisions.py` lists every transcript folder and file, and works out the compartment of
each one before it looks at a file's age. On a computer with 5,600 transcript folders that is about 16,000 calls to
`path_compartment`, of which about 140 lead to a file being read. A call takes 7 s at normal priority and 47 s when
macOS runs it in the background, which is how a scheduled job runs it (measured 2026-12-25). Its caller stops at 120 s.

Two things are wasted:

1. `path_compartment(...) == "fenced"` names the compartment (every declared folder, then a walk for `.git`) and throws
   the name away. Its fenced answer is exactly `safe_resolve(c, path, cwd)[1]` when `resolve` and `follow_last` are left
   at their defaults.
2. A file too old to be read gets the whole check, though its folder has just passed it.

`declared_folders` also builds the same list on every call.

## What to build (only `scripts/crew_decisions.py` and `tests/crew_decisions_test.py`)

1. **One place that answers for a transcript folder.** Add, beside `transcript_compartment`:

   `transcript_place(m, folder)` returns `(compartment, real)`: `(None, folder)` with no compartment map; else
   `("fenced", None)` when `folder_compartment(c, folder.name)` is `"fenced"` (checked first, reading nothing) or
   `safe_resolve(c, folder, os.getcwd())` says fenced; else the folder's name from `folder_compartment` and the resolved
   folder. `transcript_compartment` returns its first part, so `mine`, `folders` and `documents` gain too.
2. **`old_regular_file(c, path, real_folder, cutoff)`**: True only when the path is a regular file last changed before
   `cutoff`, for a file listed in a folder that passed. In this order:
   - when `matches_fence` says the path as listed (made absolute, against `lexical_fences`) or `real_folder / path.name`
     (against `fenced_forms`) is fenced, return False without looking at it: the caller's full check then refuses it;
   - `os.lstat(real_folder / path.name)`; on `OSError` return False (the old path then behaves as it does today);
   - return whether it is a regular file (`stat.S_ISREG`) and `st_mtime < cutoff`. A link is never skipped here, because
     its own age says nothing about its target.
3. **`cmd_pending`** uses `transcript_place`, and for each file, when there is a map, skips it on `old_regular_file`
   before the `path_compartment` check. Everything after that stays as it is, the full check on every file not
   skipped included. With no map nothing changes.
4. **`declared_folders`** is worked out once per validated map, kept the way `_folder_spellings` is (a class attribute on
   `CompartmentMap`, set only when `c` is one), as a tuple.

Leave `key_producers` and `fence_encodings` alone: they are cached already.

## What must not change

- Nothing in a fenced folder is listed, opened or looked at (`lstat` included) before the fence check passes, and a fence
  that is itself a name inside a passing folder is never looked at.
- No fence answer is kept between calls, and none is kept for a candidate path.
- `pending` prints the same lines as before.

## Tests first (red on their own assertion, then green)

In the class that holds `test_scans_never_probe_fenced_entries`, with its helpers and invented names only:

- `test_pending_checks_no_old_file_in_a_folder_that_passed`: several passing folders with several old files (set with
  `os.utime`) and one recent one holding an open ask. With `path_compartment` and `safe_resolve` wrapped, neither is
  called with an old file's path; the recent file is still checked with `path_compartment`; its ask is printed.
- `test_pending_follows_a_link_whose_own_age_is_old`: a link in a passing folder, its own time set old with
  `os.utime(..., follow_symlinks=False)`, leading to a recent transcript outside any fence, is still reported; the same
  link leading into a fence is not, and nothing in the fence is stat-ed or opened.
- `test_pending_never_looks_at_a_fenced_name_in_a_passing_folder`: a fence that is an old `.jsonl` path inside a passing
  folder; no `os.lstat`, `os.stat` or `open` on it. One more case where the folder is reached through a link, so that only
  the resolved form names the fence.
- `test_transcript_compartment_never_names_a_compartment_for_the_fence_answer`: `path_compartment` is not called; a folder that is a link into a fence reads `"fenced"`.
- `test_declared_folders_are_worked_out_once_per_map`: the same object back for a validated map; a plain dict still works.

Run only the class you change while working, then `python3 tests/crew_decisions_test.py` (or the way
`scripts/ci-local.sh` runs it) once. Do not commit, and touch no other file.

## Fix-up 1 (after the first measurement: 47 s to 26 s in the background)

What is left is mostly `folder_compartment`, once per folder. Two values in it depend only on the map or on a fence's key.

1. **Folder prefixes, once per validated map.** `folder_prefixes(c)`, kept like `_declared_folders`, returns
   `(hubs, declared)`: `hubs` is a tuple of `(path, encode(path), ((key, fold(encode(key))), …))` for each hub path (empty
   with no hub), and `declared` a tuple of `(compartment, folder, fold(encode(folder)))`. `folder_compartment` reads them
   in place of its own `encode` calls on the hub paths, route keys and declared folders. Its results, the order of its
   checks and what it lists stay exactly as they are; `folder_fenced` still runs first.
2. **A key's clusters, once per key.** `matcher_clusters(key)`, `functools.lru_cache(maxsize=4096)`, returns `None` when
   `key_clusters(key)` is empty or `too_many_marks`, else the clusters. `key_in` returns True on `None`, as today.
   `WORK_STEPS` counts the same steps.
3. **Docstrings** for `transcript_place` and `old_regular_file`, in the file's own plain style, one to three lines: what
   each returns, that the folder must have passed, that a fenced name is never looked at, and why a link is never skipped.
4. Tests: `folder_prefixes` returns the same object twice for a validated map and works on a plain dict;
   `folder_compartment` on several names calls `encode` no more often for ten names than for one (wrap `encode` after a
   first call); `too_many_marks` runs once for one key matched against many names. Each red first.

## Fix-up 2 (tests only: three mutants lived)

Each test below must fail with its mutant applied and pass on the code as it stands. Change only the tests.

1. **The path as listed is checked too.** Mutant: `old_regular_file` drops the `lexical_fences` half. A projects folder
   holds a link `garden` to a plain folder elsewhere; the fence is `<projects>/garden-club`; the file is
   `club.jsonl`, old. The path as listed spells the fence across folder and file name, the resolved one doesn't. Call
   `old_regular_file` with that path and the resolved folder: it returns False and `os.lstat` is never called on the
   resolved file.
2. **A link's target is never looked at.** Mutant: `os.stat` for `os.lstat` in `old_regular_file`. In
   `test_pending_follows_a_link_whose_own_age_is_old`, for the fenced destination, also refuse any `os.stat` on the
   link itself (as listed or resolved), since following it looks inside the fence.
3. **A folder fenced by its name is not resolved.** Mutant: `transcript_place` drops its early return on the name.
   With `safe_resolve` wrapped, `transcript_place` on a folder named for a fence returns `("fenced", None)` and
   `safe_resolve` is never called with that folder.
