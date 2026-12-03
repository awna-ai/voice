# VF44: a transcript folder name Claude Code cut at 200 characters is fenced

Lane V, card `NGJva8jK`. Python only: `scripts/crew_decisions.py` and `tests/crew_decisions_test.py`.

Read first: `AGENTS.md`, then `~/.codex/skills/tdd-skill/SKILL.md` and `~/.codex/skills/code-quality/SKILL.md`.
This is a public repo: invented folder names only, no real person, no fixed paths.

## Why

VF44 named three folder spellings Voice's fence check missed. Two of them are already fenced on `main` (the key
matcher from VF48 and VF50b): a fence holding a character outside the BMP (`~/📁private`, spelled with two dashes per
emoji), and a cwd stored decomposed (`~/café-notes` written NFD). The third is still open.

Claude Code names a transcript folder like this (read from the Claude Code 2.1.331 binary, function `t$`):

```js
var Eie = 200;
function ye(e) { return Math.abs(kae(e)).toString(36) }   // kae: an internal hash we cannot reproduce
function w(e) { return e.replace(/[^a-zA-Z0-9]/g, "-") }
function t$(e) { let n = w(e); if (n.length <= Eie) return n; return `${n.slice(0, Eie)}-${ye(e)}` }
```

`n.length` counts UTF-16 units, and every unit of `n` is ASCII, so the folder name's first 200 characters are the
first 200 characters of the full spelling, followed by `-` and a base-36 hash (`[0-9a-z]+`). When a fence's spelling
is longer than 200 characters, or crosses character 200 of the folder name, the folder name never holds the whole
fence spelling, so `folder_fenced` and `stored_folder_fenced` say "not fenced". Measured on `main` with
`claude_code_spelling`: fence `~/projects/` + 230 `a` + `/secret`, folder = its spelling cut to 200 + `-1a2b3c`:
`folder_compartment` returns `p:aaaa…`, not `fenced`. The same holds for a child folder of that fence.

We can't recompute the hash, so the fix fails closed on the head.

## What to build

1. In `scripts/crew_decisions.py`, near `utf16_units`, add:
   - `CLAUDE_CODE_NAME_LIMIT = 200` with a one-line comment: Claude Code cuts a folder name longer than this and adds
     `-<base-36 hash>` (2.1.331, `t$`).
   - `def cut_head(folded):` returns the first 200 characters when `folded` (already folded, so lower case) is longer
     than 200 and fully matches `[a-z0-9-]{200}-[0-9a-z]+`; otherwise `None`. Compile the pattern once at module level.
   - `def dashed_prefix(spelling, head, runs=FOLDS_TO_ASCII):` True when `head`, read from its first character, is a
     reading of some prefix of `spelling` under `dashed_in`'s rules (a `-` in `head` may stand for any run in `runs`;
     `spelling[i] == char` advances one). Anchored at position 0 of both (unlike `dashed_in`, which finds the spelling
     anywhere). Return True if at least one position stays reachable after the whole head is read, or if the spelling
     is used up part way through the head (that case is a plain match already; returning True is fine). Keep it the
     same shape as `dashed_in` (a set of reachable positions), with a docstring saying why it exists (the cut).
2. In `folder_fenced(c, folded)`: after the two existing checks, when `head := cut_head(folded)` is not None, return
   True if `dashed_prefix(s, head, runs)` for any `s` in `fence_folder_spellings(c)`.
3. In `stored_folder_fenced(c, folded)`: the same, over `stored_fence_spellings(c)` with `stored_fence_runs(c)`.
4. Update both docstrings in one short sentence each (a cut name is fenced when its head starts a fence spelling).
5. Nothing else changes: no change to `encode`, `fence_encode`, the key matcher, Rust, or any other caller.

## Tests first (red, then green)

Add to `class Compartments` in `tests/crew_decisions_test.py`, next to `test_key_matcher_counts_two_dashes_outside_the_bmp`,
using `claude_code_spelling` and a local helper `cut(name)` that returns `name` when it is 200 characters or fewer and
otherwise `name[:200] + "-" + "1a2b3c"` (an invented hash, any base-36 text):

- `test_cut_folder_name_is_fenced`: fence `~/projects/work/` + `"a" * 230` + `/secret`. Fenced, for
  `folder_compartment(c, cut(claude_code_spelling(fence)))` and `stored_folder_fenced(c, fold(…))`, and the same for a
  child folder (`fence + "/x"`). Must be red on `main` before the code change.
- `test_cut_folder_name_crossing_the_cut_is_fenced`: a fence whose spelling is 205 characters long (pad a folder name to
  reach it), so character 200 falls inside its last segment. Fenced. Red on `main`.
- `test_cut_folder_name_elsewhere_is_not_fenced`: the same long fence; a folder `~/projects/play/` + `"a" * 230` (a
  different second segment, so the 200-character heads differ) is not fenced, and a name over 200 characters that does
  not end in `-<base-36>` after character 200 (for example the uncut 260-character spelling of an unfenced folder) is
  checked exactly as today.
- `test_cut_folder_name_with_a_folded_letter`: a long fence typed with a plain `s` before character 200, and the cwd
  typed with `ſ` (U+017F) in that place, so the folder name has a lone `-` where the fence spelling has `s`
  (`claude_code_spelling` of the `ſ` cwd, then `cut`): fenced, through `dashed_prefix`'s runs (APFS opens `ſ` as `s`).
- `test_vf44_spellings_already_fenced` (regression pins for the two cases already closed): fence `~/\U0001F4C1private`
  with folder `claude_code_spelling(fence)`; fence `~/café-notes` with the folder spelled from the NFD cwd (spell the
  NFD string unit by unit as `claude_code_spelling` does, without its NFC step). Both fenced, both checks.
- A unit test of `cut_head` (200 → None, 201 uncut → None, cut form → head, upper case or `_` in the tail → None).

Run red first: `python3 tests/crew_decisions_test.py Compartments` and show the new tests failing on their
assertions (not on a NameError) before the code exists, except the regression pins, which pass on `main`.
Then green: `python3 tests/crew_decisions_test.py` (the whole file) and `shellcheck` is not needed (no shell).

## Done means

- The whole `tests/crew_decisions_test.py` passes, plus `python3 tests/crew_extra_sources_test.py`.
- A mutation check you run and report: remove the `cut_head` branch from `folder_fenced` and see
  `test_cut_folder_name_is_fenced` go red; restore it (copy the file aside with `cp`, compare with `cmp`; never
  `git checkout --`).
- Report the red and green output (last lines only), and the files you changed. Do not commit; Claude commits.
