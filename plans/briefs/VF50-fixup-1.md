# VF50 fix-up 1: the Verifier's and the security review's findings

Lane V, runner V1, 2026-12-02. Branch `lane-v1/VF50`, on top of `6dd54b1` (brief
`plans/briefs/VF50-multi-character-folds.md`). Read `AGENTS.md`; skills as in that brief
(`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`). Invented names only.
All four code changes are in `scripts/crew_decisions.py`; nothing else in the code changes.

## 1. `fence_encode` stops normalizing again after folding (Verifier must-fix; also VF42's capital-letter case)

`fence_encode` case-folds each non-ASCII character, then calls `encode`, which applies NFC again and turns ǰ's
fold (j plus U+030C) back into the single ǰ. A cwd typed with a capital (`J̌`, J plus U+030C, which has no
precomposed capital) keeps two characters and is spelled `j-`, so with the fence `~/projects/work/ǰx-lab` the
cwd `~/projects/work/J̌x-lab` is fenced on no stored read path (also `ẖ-lab` against `H̱-lab`, and 24 more such
letters). Replace the body so the folded string is encoded without NFC:

```python
def fence_encode(path):
    """encode(path), each non-ASCII character case-folded first: APFS opens ſ as s and ß as ss. Not normalized
    again after folding: NFC would turn ǰ's fold, j plus U+030C, back into ǰ, while a cwd typed J̌ keeps two."""
    path = unicodedata.normalize("NFC", str(Path(path).expanduser()))
    return re.sub(r"[^A-Za-z0-9]", "-", "".join(c if c.isascii() else c.casefold() for c in path))
```

(`encode`'s only other step, expanding `~`, is already done by `expanduser`.) Folding character by character keeps
every substring match the NFC form had, and the plain `encode` spelling still covers the precomposed form.

## 2. The gate finds a fold whose marks another mark sits between (Verifier should-fix)

`fold_runs` looks for each key as a contiguous string. In `~/projects/work/i̛̇x` (i, U+031B, U+0307), canonical
order puts the horn between the i and the dot, so the key `i` U+0307 is not found and `i-` stays off, while the cwd
`…/İ̛x` (U+0130, U+031B) is spelled `--x`. Replace `fold_runs` with:

```python
def fold_runs(texts):
    """The runs of a fence's spelling that a lone "-" in a folder name may stand for: FOLDS_TO_ASCII always,
    and the spelling of each MULTI_FOLDS fold that one of texts (fence paths) holds once folded. Each text is
    compared in NFD without the combining marks the fold doesn't have, so another mark between its letter and
    its mark doesn't hide it."""
    folded = [unicodedata.normalize("NFD", fold(str(text))) for text in texts]
    runs = set(FOLDS_TO_ASCII)
    for key, run in MULTI_FOLDS.items():
        key = unicodedata.normalize("NFD", key)
        marks = {ch for ch in key if unicodedata.combining(ch)}
        if any(key in "".join(ch for ch in text if not unicodedata.combining(ch) or ch in marks)
               for text in folded):
            runs.add(run)
    return frozenset(runs)
```

Dropping marks can only turn more runs on, never fewer (it fails closed).

## 3. A multi-character fold at the start of a project name (security review medium; Verifier should-fix)

`project_name` and `folded_project_name` turn a leading `-` into `.`. When the project's first character is a fold
spelled with a `-` first (`ŉ` as `-n`, `ᾀ` and `և` as `--`), the fence's name spelling is `.n-box` or `.-x` and the
record's project `.-box` or `.x`, and neither `folded` nor `dotless` can line up. Measured: fence
`~/projects/ʼn-box`, cwd `~/projects/ŉ-box`, `record_compartment(c, {"project": ".-box"})` is `p:.-box`.
Compare that case from the start only. Do **not** compare `"-" + s[1:]` against `dotless` anywhere in the name: that
would let `~/projects/.ssh` fence `.code-ssh`. Replace `project_fenced`'s last two lines with:

```python
    runs = fence_folder_runs(c)
    # A project's leading "." stands for a leading "-", which may be a multi-character fold spelled with a "-"
    # first (ŉ as "-n", ᾀ as "--"). Compare that case from the start only: "/", which no spelling holds, pins it.
    pinned = "/" + dotless if folded.startswith(".") else None
    return every or any(dashed_in(s, folded, runs) or dashed_in(s, dotless, runs) or
                        (pinned is not None and s.startswith(".") and dashed_in("/-" + s[1:], pinned, runs))
                        for s in spellings)
```

## 4. DECISIONS (Verifier should-fix and notes)

Replace the whole VF50 entry at the end of `.ai/DECISIONS.md` (from its `## 2026-12-02: a "-" in a folder name may
stand…` heading to the end of the file) with exactly:

```
## 2026-12-02: a "-" in a folder name may stand for a multi-character fold the fence holds (VF50)

About 90 characters fold to two characters or more, not all letters: `İ` folds to `i` and a combining dot, spelled
`i-`; `և` folds to two Armenian letters and `ᾀ` to two Greek letters, each spelled `--`. APFS opens a name and its
fold as the same folder, and Claude Code spells such a character in a cwd as one `-`. So a `-` in a folder name may
also stand for such a fold's spelling (`MULTI_FOLDS`), but only when one of the map's fences holds that fold once
folded (`fold_runs`; a combining mark between the fold's letter and its mark doesn't hide it). The fences are read as
written and made absolute; stored records are also checked against each fence's real parent folder, through its
links. A map with no such fence matches exactly as before, so `~/.config` alone never fences `app-config`. The runs
apply to the whole map: once one fence holds `ἀι` (or Greek `και`, or `եւ`), a `-` may stand for any two characters
spelled `--` in every fence, and `~/.config` then also fences a record of `app-config`. That over-match fails closed
and is accepted, like VF43's. A project whose name starts with such a fold is matched from its first character.
`fence_encode` no longer normalizes again after folding, so a fence `~/ǰx` also fences a cwd typed `~/J̌x`, whose
capital has no single character; this closes VF42's capital-letter case. `FOLDS_TO_ASCII` stays on for every map.
```

## Tests first (`tests/crew_decisions_test.py`, class `Compartments`)

1. In `test_fence_matches_a_multi_character_fold`, add these pairs after the existing five (fence, then cwd):
   - `("~/projects/work/ǰx-lab", "~/projects/work/J̌x-lab")` and
     `("~/projects/work/ẖ-lab", "~/projects/work/H̱-lab")` (item 1);
   - `("~/projects/work/ὐx", "~/projects/work/Υ̓x")` (item 1, Greek);
   - `("~/projects/work/ʼN-box", "~/projects/work/ŉ-box")` (a fence in capitals: kills "fold_runs does
     not fold");
   - `("~/projects/work/i̛̇x", "~/projects/work/İ̛x")` (item 2);
   - `("~/projects/ʼn-box", "~/projects/ŉ-box")`, `("~/projects/ἀιx", "~/projects/ᾀx")`
     and `("~/ἀιx", "~/ᾀx")` (item 3).
   Use `self.c.encode(cwd)` for the folder as now (`encode` applies NFC, as Claude Code does). Run it red first and
   note which pairs were red.
2. In `test_multi_character_fold_runs_need_a_fence_that_holds_the_fold`, add the guards
   `(["~/projects/.ssh", "~/projects/ʼn-box"], "~/projects/.code-ssh", ".code-ssh")` and
   `(["~/projects/.ssh"], "~/projects/my-ssh-tool", "my-ssh-tool")`. Both green before and after.
3. New `test_data_volume_spelling_of_a_capital_with_a_combining_mark_is_fenced` (item 1, VF42's case): with the
   fence `"~/projects/work/ǰx-lab"`, `self.c.path_compartment(c, Path("/System/Volumes/Data" +
   str(Path("~/projects/work/J̌x-lab/sub").expanduser())), os.getcwd(), resolve=False)` is `"fenced"`. Check
   it is red on `6dd54b1` first; if it is already green there, keep it anyway and say so.
4. New `test_stored_records_take_the_runs_of_a_fence_s_real_folder` (the `fenced_forms` half of
   `stored_fence_runs`, untested so far): in the test home (use the same home and link mechanism the existing
   Compartments link tests use; find them with `grep -n symlink_to tests/crew_decisions_test.py`), make a folder
   named `"İdir"` and a link `~/link` to it; fence `"~/link/secret"`; then
   `self.c.stored_folder_fenced(c, self.c.fold(self.c.encode(<home> + "/İdir/secret")))` and the same for
   `"/i̇dir/secret"` are both `True`. It must go red when `stored_fence_runs` returns `fence_folder_runs(c)`
   alone (mutation g below); if it doesn't, change the fixture until it does and say how.

## Verify, then report

- Each new or extended test red first on its assertion (the guards green), then green. Then all of
  `python3 tests/crew_decisions_test.py`, then the six other suites that import it (`git grep -l crew_decisions
  tests/*.py`). One test process at a time: the machine is loaded.
- Mutations (`cp` backup, restore, `cmp`; never `git checkout --`), each must turn a named test red:
  (a) `fence_encode` back to `encode(...)` of the folded string: test 1's ǰ, ẖ and ὐ pairs and test 3;
  (b) `fold_runs` without the mark filter (plain `key in fold(text)`): test 1's horn pair;
  (c) drop the `pinned` clause: test 1's three item-3 pairs;
  (d) unpinned, `dashed_in("-" + s[1:], dotless, runs)`: test 2's `.code-ssh` guard;
  (e) `fold_runs` without `fold(...)` (only `str(text)`): test 1's capital pair;
  (g) `stored_fence_runs` returns `fence_folder_runs(c)`: test 4.
- Commit nothing. Report the files changed, the red and green counts per test, the suite counts, each mutation's
  result.
