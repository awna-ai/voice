# VF50: a "-" in a folder name may stand for a multi-character fold the fence holds

Lane V, runner V1, 2026-12-02. Card `a76xuVeE`. Repo: this worktree (voice, branch `lane-v1/VF50`). Read
`AGENTS.md` first: no real people, invented names only, no audio, no fixed paths. Skills, read before you start:
`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`.

## The gap

Claude Code names a transcript folder by normalizing the cwd to NFC and replacing every UTF-16 unit outside
`[A-Za-z0-9]` with `-` (`.ai/DECISIONS.md`, VF43). So a folder whose cwd holds `İ` (U+0130) is spelled with a lone
`-` there. `fold("İ")` is `i` plus U+0307, which a fence's spelling writes as `i-` (two characters). On APFS the
names `İx` and `i̇x` (i plus U+0307 plus x) open the same folder (measured on this Mac, 2026-12-02, with ten such
pairs: İ, ŉ, ǰ, ẖ, ẚ, և, ﬓ, ὐ, ᾀ and ß all open their fold's spelling).

`dashed_in` (`scripts/crew_decisions.py`) lets a `-` in a name stand for any run in `FOLDS_TO_ASCII`, the folds
that are ASCII letters only (`ſ` → `s`, `ß` → `ss`, the ligatures). It has no rule for the 93 characters whose fold
is two or more characters and is not letters only. So with the fence `~/projects/work/i̇x`, `mine` drops a message
whose cwd is `…/İx` (it compares path parts folded), but a record of that folder stored before the fence was added
is still served by `similar`, and `folder_compartment` doesn't fence the transcript folder.

The dash forms these 93 characters fold to are `i-`, `-n`, `j-`, `h-`, `t-`, `w-`, `y-`, `a-`, `--` and `---`.
Turning them all on for every map would over-fence badly: a `--` run would let `~/.config` fence every project
whose name holds `-config`. So each of these runs is turned on only for a map whose fence texts, once folded, hold
a fold that is spelled that way.

## Decisions (locked; don't revisit)

1. Extend the fold rule; do not fail closed on a fence name.
2. `FOLDS_TO_ASCII` stays exactly as it is and stays on for every map.
3. A new module constant `MULTI_FOLDS` maps each such fold to its dash form. A new `fold_runs(texts)` returns the
   runs one map may use. `dashed_in` takes the runs as a third argument. Each of the three callers passes the runs
   computed from the same fence texts its spellings come from.
4. Python only. There is no Rust port of `dashed_in`; do not touch any Rust file.

## Code (`scripts/crew_decisions.py`)

1. Directly below `FOLDS_TO_ASCII` (and its comment), add:

   ```python
   # Each character whose fold is two or more characters that are not all letters, keyed by that fold, with the
   # fold's spelling in a folder name: İ (U+0130) folds to i plus U+0307, spelled "i-"; և (U+0587) folds to two
   # Armenian letters, spelled "--". These are every such code point (a scan; the test rescans it).
   MULTI_FOLDS = {fold(chr(cp)): re.sub(r"[^A-Za-z0-9]", "-", fold(chr(cp)))
                  for first, last in ((0x0130, 0x0130), (0x0149, 0x0149), (0x01F0, 0x01F0), (0x0390, 0x0390),
                                      (0x03B0, 0x03B0), (0x0587, 0x0587), (0x1E96, 0x1E9A), (0x1F50, 0x1F50),
                                      (0x1F52, 0x1F52), (0x1F54, 0x1F54), (0x1F56, 0x1F56), (0x1F80, 0x1FAF),
                                      (0x1FB2, 0x1FB4), (0x1FB6, 0x1FB7), (0x1FBC, 0x1FBC), (0x1FC2, 0x1FC4),
                                      (0x1FC6, 0x1FC7), (0x1FCC, 0x1FCC), (0x1FD2, 0x1FD2), (0x1FD6, 0x1FD7),
                                      (0x1FE2, 0x1FE2), (0x1FE4, 0x1FE4), (0x1FE6, 0x1FE7), (0x1FF2, 0x1FF4),
                                      (0x1FF6, 0x1FF7), (0x1FFC, 0x1FFC), (0xFB13, 0xFB17))
                  for cp in range(first, last + 1)}


   def fold_runs(texts):
       """The runs of a fence's spelling that a lone "-" in a folder name may stand for: FOLDS_TO_ASCII always,
       and the spelling of each MULTI_FOLDS fold that one of texts (fence paths) holds once folded."""
       folded = [fold(str(text)) for text in texts]
       return FOLDS_TO_ASCII | frozenset(run for key, run in MULTI_FOLDS.items()
                                         if any(key in text for text in folded))
   ```

   `fold` is defined above `FOLDS_TO_ASCII`, so the comprehension can call it at import. Keep the ranges exactly
   as written: they are the scan's output.

2. `dashed_in(spelling, name)` becomes `dashed_in(spelling, name, runs=FOLDS_TO_ASCII)`, still under
   `@functools.lru_cache(maxsize=4096)`. The only change in its body: `for t in FOLDS_TO_ASCII:` becomes
   `for t in runs:`. Its docstring's first sentence becomes: `True when spelling occurs in name, where a "-" in
   name may stand for any run of spelling in runs (fold_runs): Claude Code writes ſ, or İ, in a cwd as a lone
   "-".` Keep the rest of the docstring.

3. Add two cached helpers, each placed directly below the spellings helper it pairs with, following that helper's
   caching pattern (`getattr(c, "_…", None)`, store only when `isinstance(c, CompartmentMap)`):

   - below `fence_folder_spellings`:

     ```python
     def fence_folder_runs(c):
         """fold_runs of every fence as written and made absolute, the texts fence_folder_spellings and
         fence_name_spellings spell; computed once per validated map. Reads no file or folder."""
     ```
     body: `fold_runs(text for f in c["fenced"] for text in (f, os.path.abspath(Path(f).expanduser())))`,
     cached as `c._folder_runs`.

   - below `stored_fence_spellings`:

     ```python
     def stored_fence_runs(c):
         """fence_folder_runs plus the runs each fenced_forms root holds, the texts stored_fence_spellings
         spells; computed once per validated map."""
     ```
     body: `fence_folder_runs(c) | fold_runs(fenced_forms(c, "/"))`, cached as `c._stored_runs`.

4. The three callers pass the runs:
   - `folder_fenced`: `runs = fence_folder_runs(c)`, then `dashed_in(s, folded, runs)`.
   - `stored_folder_fenced`: `runs = stored_fence_runs(c)`, then `dashed_in(s, folded, runs)`.
   - `project_fenced`: `runs = fence_folder_runs(c)`, then `dashed_in(s, folded, runs) or dashed_in(s, dotless,
     runs)`.

   Nothing else in the file changes.

## Tests first (`tests/crew_decisions_test.py`, class `Compartments`)

Write these before the code, run them, and confirm each fails on its assertion (not an error) on the unfixed code,
except where noted. Place them directly after `test_fence_with_folded_letters_matches_folder_and_record`. Every
folder name is invented. Use `self.c.encode(...)` for the transcript folder name, as the neighbouring tests do.

1. `test_fence_matches_a_multi_character_fold`. For each `(fence, cwd)` pair, set
   `self.config["fenced"] = ["~/garden-club", fence]`, `c = self.c.check_compartments(self.config)`,
   `folder = self.c.encode(cwd)`, and assert in a `subTest(fence=fence, comparison=…)` each:
   - `self.c.folder_compartment(c, folder) == "fenced"`;
   - `self.c.record_compartment(c, {"project": self.c.project_name(folder)}) == "fenced"`;
   - `self.c.record_compartment(c, {"project": "work", "compartment": "work", "fence_folder":
     self.c.fold(folder)}) == "fenced"`.

   Pairs (fence as the user wrote it, then the cwd Claude Code saw):
   - `"~/projects/work/i\u0307x"`, `"~/projects/work/\u0130x"` (the card's case);
   - `"~/projects/work/\u0565\u0582-notes"`, `"~/projects/work/\u0587-notes"` (Armenian, spelled `--`);
   - `"~/projects/work/\u1f00\u03b9-notes"`, `"~/projects/work/\u1f80-notes"` (Greek, spelled `--`);
   - `"~/projects/work/\u02bcn-box"`, `"~/projects/work/\u0149-box"` (spelled `-n`);
   - `"~/projects/work/boxi\u0307"`, `"~/projects/work/box\u0130"` (the fold ends the name: the end rule).

2. `test_multi_character_fold_runs_need_a_fence_that_holds_the_fold`. This one is green on the unfixed code and
   must stay green (it guards the gating). For each `(fences, folder_path, project)`:
   - `["~/.config"]`, `"~/projects/app-config"`, `"app-config"`;
   - `["~/projects/data-notes"]`, `"~/projects/dat-notes"`, `"dat-notes"`;
   - `["~/projects/wiki-box"]`, `"~/projects/wik-box"`, `"wik-box"`;

   set the fences, compile, and assert `folder_compartment(c, self.c.encode(folder_path)) != "fenced"` and
   `record_compartment(c, {"project": project}) != "fenced"`.

3. `test_dashed_in_multi_character_runs` (direct, literal folded strings): `dashed_in("work-i-x", "work--x")` is
   `False`; with `runs = self.c.fold_runs(["~/work/i\u0307x"])`, `dashed_in("work-i-x", "work--x", runs)` is
   `True`, `dashed_in("work-boxi-", "work-box-", runs)` is `True`, and `dashed_in("work-boxi-", "work-box-portal",
   runs)` is `False`; `"i-" in runs` and `"--" not in runs`; `self.c.fold_runs(["~/a\u0565\u0582"])` holds `"--"`;
   `self.c.fold_runs(["~/plain"]) == self.c.FOLDS_TO_ASCII`.

4. `test_multi_folds_covers_every_code_point`: scan every code point from `0x80` to `0x10FFFF`; for each
   `x = chr(cp)` with `unicodedata.normalize("NFC", x) == x`, `len(x.casefold()) >= 2`, and whose spelling
   `re.sub(r"[^A-Za-z0-9]", "-", x.casefold())` is not ASCII letters only, collect `{fold(x): spelling}`. Assert
   that dict equals `self.c.MULTI_FOLDS`. (Characters that NFC rewrites are spelled after NFC by Claude Code, so
   their spelling already matches.) Import `unicodedata` at the top of the test file if it isn't imported yet,
   alphabetically.

5. `test_similar_drops_a_stored_record_a_multi_character_fold_fence_covers`: model it on
   `test_similar_drops_a_stored_record_a_later_fence_covers`. Rows: `("secret",
   self.c.project_name(self.c.encode("~/projects/\u0130x-lab")), "p:\u0130x-lab")` and `("work", "work",
   "work")`; append the fence `"~/projects/i\u0307x-lab"`; run `similar --compartment all` through `self.h.crew`;
   assert return code 0 and that only the `work` row is served.

6. `test_mine_skips_a_folder_spelled_with_a_multi_character_fold`: model it on
   `test_mine_skips_a_no_cwd_record_in_a_dash_spelled_fence_folder`, with the fence `"~/projects/i\u0307x-lab"` and
   the folder `claude_name("~/projects/\u0130x-lab")` (no `-System-Volumes-Data` variant). Assert, as there, that
   `read_session` is never called, `mine` exits 0, `proc.stdout` holds `"1 fenced folder"` (check the exact
   singular wording `cmd_mine` prints; use it), and the output is empty.

## Docs

Append to `.ai/DECISIONS.md`, at the end, exactly:

```
## 2026-12-02: a "-" in a folder name may stand for a multi-character fold the fence holds (VF50)

About 90 characters fold to two or more characters that are not all letters: `İ` folds to `i` plus a combining dot,
spelled `i-`; `և` and the Greek letters with a breathing or iota subscript fold to two or three letters, spelled
`--` or `---`. APFS opens a name and its fold as the same folder, and Claude Code spells such a character in a cwd as
one `-`. So a `-` in a folder name may also stand for such a fold's spelling (`MULTI_FOLDS`), but only for a map
whose fences, as written, made absolute or resolved through their links, hold that fold once folded (`fold_runs`).
Turning these on for every map would let `~/.config` fence every project whose name holds `-config`; gated, a map
with no such fence matches exactly as before. Where a fence does hold one, the over-match VF43 accepted grows with
it: a fence holding `ἀι` also fences a folder spelled with one `-` for any two characters there, `/.` included.
`FOLDS_TO_ASCII` stays on for every map.
```

## Verify, then report

- `python3 tests/crew_decisions_test.py` (all of it; it takes a while). Every new test red first on its assertion
  (test 2 green), then all green. Run the six other suites that import `crew_decisions` too
  (`git grep -l "crew_decisions" tests/*.py`).
- Mutation checks (back up with `cp`, restore, `cmp`; never `git checkout --`): (a) make `fold_runs` return
  `FOLDS_TO_ASCII` only: tests 1, 3, 5 and 6 go red; (b) make `fold_runs` return
  `FOLDS_TO_ASCII | frozenset(MULTI_FOLDS.values())` (no gating): test 2 goes red; (c) make `stored_folder_fenced`
  pass no runs: test 1's `fence_folder` subtest goes red; (d) drop `(0x0130, 0x0130)` from the ranges: tests 1 and 4
  go red. Report each result.
- `shellcheck` is not needed (no shell). Don't run `scripts/ci-local.sh`; Claude runs the gate.
- Commit nothing; leave the changes in the worktree. Report: files changed, each red and green run (counts), each
  mutation result.
