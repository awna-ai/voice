# VF51: `mine` resolves a message's cwd links, as `record` does

Card: VF51 — "A mined message whose cwd runs through a link into a folder fenced by its real path is kept."
Lane V, runner V1, 2026-12-02. Codex implements; Claude reviews.

## The bug

`scripts/crew_decisions.py` `cmd_mine` keeps each message's cwd only as its literal spelling
(`fence_folder = fold(encode(lexical_path(cwd, None)))`), and the mine-time drop
(`record_cwd_drop_reason`) is literal too: `folder_compartment(c, encode(cwd))` and
`matches_fence(abspath(expanduser(cwd)), lexical_fences(...))`. Neither follows a link.

Invented fixture: inside a test home, `~/projects/acme4/secret/` is a real folder and `~/work4` is a link to
`~/projects/acme4`. The compartment map fences `~/projects/acme4/secret` (its real path). A transcript message whose
cwd is `<home>/work4/secret`:

1. is kept by `mine` while that fence is in the map (wrong: it is inside the fence), and
2. when mined before the fence was added, is still served by `similar` after it is added, because the stored record
   has only the `work4` spelling (wrong: `record_compartment` can't see the real path).

## The fix (decided; do exactly this)

Follow the precedent `cmd_record` already sets for the live log (`safe_resolve` plus `fence_folder_resolved`):

1. **New helper** in `scripts/crew_decisions.py`, placed just above `record_cwd_drop_reason`:

   ```python
   def cwd_resolution(c, spelling_path, cache):
       """The folded spelling of a message's absolute cwd with its links followed, as `record` resolves work, and
       whether that path is fenced. Nothing inside a fence is looked at (walk_resolve checks each part before
       lstat). A cwd that can't be walked is fenced: a mined record fails closed."""
   ```

   - `spelling_path` is the `lexical_path(cwd, None)` value (an absolute `Path`); the caller never calls it with
     `None`.
   - Key `cache` (a plain dict that `cmd_mine` creates once per run) by `str(spelling_path)`; each distinct cwd is
     walked once per run.
   - Body: `resolved, fenced = safe_resolve(c, spelling_path, "/")`, then return
     `(fold(encode(resolved)), fenced)`. Catch `(OSError, ValueError, RecursionError)` from the walk and return
     `(None, True)` (fails closed: for example a cwd whose path runs through a regular file raises
     `NotADirectoryError` from `os.lstat`).
   - Do not change `walk_resolve`, `safe_resolve`, `fenced_forms` or any fence-loading code. Do not apply the
     `follow` list here: `record` doesn't, and the walk never looks inside a fence without it.

2. **The drop.** `record_cwd_drop_reason(m, record, *, excluded=None, resolutions=None)` gains the keyword
   `resolutions` (the cache dict). Keep its existing literal checks first and unchanged, so a lexically fenced cwd
   still returns `"fenced"` before anything touches the filesystem (the existing test
   `test_mine_drops_records_with_fenced_cwd_without_probing` must keep passing untouched). Then, only when
   `m.compartments is not None`, the cwd is a non-empty string, `lexical_path(cwd, None)` is not `None` and
   `resolutions is not None`: call `cwd_resolution`; if it says fenced, return `"fenced"`. Then the existing
   excluded check, unchanged. `cmd_mine` passes `resolutions=<its dict>`.

3. **The stored spelling.** In `cmd_mine`'s harvest loop, right after `h["fence_folder"] = …` is set, when
   `m.compartments is not None` and `spelling_path is not None`, take the resolved spelling from
   `cwd_resolution(m.compartments, spelling_path, resolutions)` (a cache hit), and when it is not `None` and
   differs from `h["fence_folder"]`, set `h["fence_folder_resolved"]` to it. Insert it as the key immediately after
   `fence_folder` (the same order `cmd_record` writes, and what `record_compartment` already reads). Without a
   compartment map, nothing new is written: the Rust `mine` writes no `fence_folder_resolved` and refuses a member
   with a map (VF54), so the no-map output must stay byte-identical to today's.

4. **Nothing else changes.** `record_compartment`, `similar`, `merge`, `chunk` and the live log already check
   `fence_folder_resolved`; don't touch them. No Rust change. No change to `walk_resolve`'s probing.

5. **Docs.** Add one entry at the end of `.ai/DECISIONS.md`, in the file's style (a `## 2026-12-02: …` heading,
   plain sentences, no real names):

   > ## 2026-12-02: a mined message's cwd is resolved through its links, as `record`'s work is (VF51)
   >
   > Under a compartment map, `mine` follows the links on each message's cwd the way `record` follows them on
   > `work`: each part is checked against the fences before it is looked at, so nothing inside a fence is read. A
   > message whose resolved cwd is fenced is dropped as a fenced record, and the record keeps the resolved spelling
   > as `fence_folder_resolved` beside `fence_folder` when the two differ, so a fence added later still hides it,
   > whichever spelling the fence uses. A cwd whose links can't be followed (a part that is a file, a folder it may
   > not read) is dropped too. Without a map nothing is resolved and no new field is written, as in Rust's `mine`;
   > records mined before the member had a map keep only the written spelling until they are mined again under
   > the map. `follow` limits the links a fence's own path may use when the map loads; it does not limit a cwd's.

## Tests first (red, then green)

Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/security-and-hardening/SKILL.md`,
`~/.codex/skills/code-quality/SKILL.md`. Invented names only (no real person, no real folder names beyond the test
home). Add the tests to `class Compartments` in `tests/crew_decisions_test.py`, next to
`test_mine_keeps_the_message_folder_spelling_and_a_later_fence_hides_it`, using the same patterns as
`test_real_path_record_is_hidden_by_a_later_link_parent_fence` (a `home = self.h.root.resolve() / "home"` with real
folders and a symlink, `patch.dict(os.environ, {"HOME": str(home)})`, `self.save_config()`, and
`self.h.run(CREW, "--member", self.member, …, env={"HOME": str(home)})`), and `self.h.session(...)` with
`said(...)` for transcripts. Each test builds: `home/projects/acme4/secret/inner/`, `home/projects/acme4/other/`,
and the link `home/work4 -> home/projects/acme4`.

1. `test_mine_drops_a_cwd_linked_into_a_fence_written_by_its_real_path`: fences
   `["~/garden-club", "~/projects/acme4/secret"]`; three messages in one session under the transcript folder
   `self.c.encode("~/projects/work")`, cwds `<home>/work4/secret`, `<home>/work4/secret/inner` and
   `<home>/work4/other`. `mine` exits 0; exactly the `other` message is kept; stdout contains `, 2 fenced records`.
   The kept record's `fence_folder` is `fold(encode(<home>/work4/other))`, its `fence_folder_resolved` is
   `fold(encode(<home>/projects/acme4/other))`, and `fence_folder_resolved` is the key right after `fence_folder`.
2. `test_mine_keeps_a_linked_cwd_resolved_so_a_later_real_path_fence_hides_it`: fences `["~/garden-club"]`; one
   message with cwd `<home>/work4/secret/inner`. `mine` keeps it with `fence_folder_resolved` equal to
   `fold(encode(<home>/projects/acme4/secret/inner))`. Then, subtests: with the fence `~/projects/acme4/other`
   added, `similar --compartment all --corpus mined.jsonl --query <text> --json` returns 1 hit; with
   `~/projects/acme4/secret` added instead, 0 hits.
3. `test_mine_resolving_a_linked_cwd_never_looks_inside_the_fence`: in-process, like
   `test_mine_drops_records_with_fenced_cwd_without_probing` (parse args with `self.c.parser_for`, call
   `self.c.cmd_mine`, patch `os.lstat`, `os.stat`, `Path.stat`, `os.open`, `builtins.open`, `Path.open` and also
   `os.readlink` and `os.scandir` with a guard that fails when the absolute path is under
   `<home>/projects/acme4/secret`). Fence `~/projects/acme4/secret`; cwd `<home>/work4/secret/inner/deeper`
   (`deeper` need not exist). The record is dropped, the output has `, 1 fenced records`, and the guard never
   fires. Run the in-process part under `patch.dict(os.environ, {"HOME": str(home)})`.
4. `test_mine_without_a_map_writes_no_resolved_spelling`: a member without `compartments` (as `no-map.json` in the
   existing test), cwd `<home>/work4/secret`: the record is kept and has `fence_folder` but no
   `fence_folder_resolved`.
5. `test_mine_drops_a_cwd_it_cannot_walk_under_a_map`: under a map with fences `["~/garden-club"]`, a regular file
   `home/notes.txt` and a message whose cwd is `<home>/notes.txt/sub`: `mine` exits 0, keeps nothing, stdout
   contains `, 1 fenced records`. With the no-map member the same message is kept (nothing is resolved).

Commit 1: the five tests only, failing on their assertions against today's code (run them and keep the red output
in your final report: each test's failing assertion, not an import or setup error). Commit 2: the code and the
DECISIONS entry, with every one of the five green.

## Checks before you finish

- `python3 -m unittest tests.crew_decisions_test` (from the repo root) all green, and every other `tests/crew_*_test.py`
  suite green (`for t in tests/crew_*_test.py; do python3 -m unittest "tests.$(basename "$t" .py)" || break; done`).
- Do not change any existing test. If an existing test fails because of this change, stop and report it instead of
  editing it.
- Commit messages in files (`git commit -F`), each ending `(lane: V1)`; first lines:
  `tests: VF51, mine drops a cwd that runs through a link into a fence written by its real path and keeps the resolved spelling (red; lane: V1)`
  and
  `save: VF51, mine resolves a message's cwd through its links as record does, drops it when fenced and keeps fence_folder_resolved (lane: V1)`.
- No AI attribution or Co-Authored-By trailer. Don't push.
- Final report: the two commit shas, the red output per test, the green run's summary line per suite.
