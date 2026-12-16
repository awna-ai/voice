# VF38 — a look whose first folder starts with a dot is fenced, before any probe

> Built Claude-direct: Codex's tool host timed out three times with nothing written. Two departures from this
> brief: `safe_resolve` has no separate lexical dot-root check (the walk's own check covers every path, `..`
> climbs and link targets alike, so the extra line was untested), and the tests fence `~/real` because the
> class's default fence `~/secret` is a link that `load()` refuses.

## The bug

On macOS `/.vol/<device>/<inode>` opens a folder by its numbers (and `/.resolve/<device>/<inode>`,
`/.nofollow/...` are other such names). No fence spelling matches those in `matches_fence` or
`safe_resolve` (`scripts/crew_decisions.py`), so a look such as
`documents --dir /.vol/<dev>/<ino of the fenced folder>` exits 0 and reads the fenced file.
VF35 already refuses *fences and follow folders* written under such a name (`mac_alias`,
`refuse_fence_links`); this slice covers the other direction: a *look* (a `--dir`, any path Voice
is asked to read).

## The fix (exactly this)

In `scripts/crew_decisions.py`:

1. Give `walk_resolve(path, roots, *, may_follow=None, looked=None)` one more keyword-only
   parameter, `dot_root=False`. Inside its loop, right after the `if name == "..": ... continue`
   block and **before** `candidate = prefix / name` is probed (before the `matches_fence` check is
   fine, but it must be before `looked.append` and `os.lstat`), add: when `dot_root` is true, the
   current `prefix` is the path's root (`prefix == Path(prefix.anchor)`, i.e. `len(prefix.parts) == 1`),
   and `name.startswith(".")`, return `(prefix / name, True)`. Names `"."` and `".."` never reach
   this point (they are handled above), so `name.startswith(".")` is enough.
   This covers the path as written, `..` climbs back to the root (`/a/../.vol/1/2`), and a link
   whose absolute target starts with a dotted root folder (a link to `/.vol/1/2`), because the
   link's target parts are fed back through the same loop with `prefix` reset to the root.
2. In `safe_resolve(c, path, cwd)`, pass `dot_root=True` to its `walk_resolve` call. Also, before
   the existing lexical `matches_fence` check, return `(lexical, True)` when
   `len(lexical.parts) > 1 and lexical.parts[1].startswith(".")`.
3. Do **not** change the other `walk_resolve` callers (`fenced_forms`, and the two calls near
   lines 1443 and 1478); they keep `dot_root=False`. Do not change `mac_alias`,
   `refuse_fence_links` or any error text.
4. A one-line comment at the new check: why (`/.vol`, `/.resolve` and `/.nofollow` name a folder
   by other means, so no fence spelling can match it).

## Tests first (red, then green)

In `tests/crew_decisions_test.py`, class `FenceLinks` (it already has `self.home`, `self.config`,
`self.load()`, `self.cli(...)`, `self.fence_looks(stack)` and the `/System/Volumes/Data` tests to
copy the style from). Invented folders only; no real names. Add:

1. `test_dot_root_look_is_fenced_before_any_probe` (runs on every OS): for each of
   `"/.vol/1/2/file.txt"`, `"/.resolve/1/2"`, `"/.nofollow/tmp"`, `"/.hidden-root/a"` and
   `str(self.home) + "/../../../../../../../../.vol/1/2"` (enough `..` to reach the root from any
   temp home), call `self.c.safe_resolve(self.load().compartments, value, str(self.home))` inside a
   `with ExitStack() as stack: probes = self.fence_looks(stack)` block, assert the second element
   is `True`, and assert no probe (`lstat`, `stat`, `readlink`, `scandir`, `open`) was called with a
   path whose first part after `/` starts with `.` (walk the probes' `call_args_list` the way
   `test_data_volume_spelling_refused_before_any_look` does). Also assert
   `self.c.path_compartment(m.compartments, value, str(self.home)) == "fenced"`.
   Check how `load()` exposes the compartment map (the attribute name used elsewhere in the class)
   and use that; do not invent one.
2. `test_link_into_dot_root_is_fenced_before_any_probe` (every OS): make
   `self.home / "door"` a symlink to `"/.vol/1/2"` (`target_is_directory=True`), then assert
   `safe_resolve(..., str(self.home / "door" / "file.txt"), ...)` returns fenced `True` and that no
   probe touched a `/.vol` path (the `lstat` of `self.home / "door"` itself is allowed).
3. `test_plain_dot_folder_below_root_is_not_fenced` (every OS): `self.home / ".config/x"` created
   on disk resolves with fenced `False` (the rule is only for the first folder after `/`).
4. `test_documents_dir_by_vol_numbers_refused` (macOS only:
   `@unittest.skipUnless(sys.platform == "darwin", "/.vol exists only on macOS")`, and also
   `self.skipTest` when `os.path.isdir("/.vol")` is false): put an invented file
   (`self.home / "real/inner/note.txt"` with the text `water the invented ferns`) in the fenced
   folder (`self.config["fenced"]` is `["~/secret"]`, and `~/secret` links to `~/real`), take
   `st = os.stat(self.home / "real")`, and run
   `self.cli("documents", "--dir", f"/.vol/{st.st_dev}/{st.st_ino}", "--out-dir", "out")`.
   Assert `returncode == 4` and that the invented text appears in no output (the `cli` helper
   already asserts the last part; read it before relying on that). Before the fix this exits 0.

Run the red tests first and confirm tests 1, 2 and 4 fail on their assertions (not on an error),
then make the fix, then run:

- `python3 -m unittest tests.crew_decisions_test.FenceLinks -v` from the repo root (if the module
  path form does not work, use how `scripts/ci-local.sh` runs the `crew_decisions` suite — read it);
- then the whole `crew_decisions` and `crew_documents` suites the same way. Use at most 2 parallel
  workers if the runner supports it; this machine is under load.

All must pass. Do not skip, delete or loosen any existing test.

## Rules

- Conventions: `~/.codex/skills/tdd-skill/SKILL.md` and `~/.codex/skills/security-and-hardening/SKILL.md`.
- This repo is public: follow `AGENTS.md`. No real person, handle, path from anyone's machine, or
  quote in any file; invented fixtures only.
- Touch only `scripts/crew_decisions.py` and `tests/crew_decisions_test.py`.
- **Do not commit, push, or create branches.** Leave the changes in the working tree.
- When done, print the test commands you ran and their final result lines.
