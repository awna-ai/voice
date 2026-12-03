# VF44b: a long fence with an emoji or a decomposed letter is fenced when its folder name is cut

Lane V, card `DwBdO55K`. Python only: `scripts/crew_decisions.py` and `tests/crew_decisions_test.py`.

Read first: `AGENTS.md`, then `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md` and
`~/.codex/skills/security-and-hardening/SKILL.md`. This is a public repo: invented folder names only, no real person,
no fixed paths.

## Why

VF44 (`plans/briefs/VF44-cut-folder-names.md`; the code is `cut_head`, `dashed_prefix`, and the cut
branch at the end of `folder_fenced` and `stored_folder_fenced`) fences a transcript folder name Claude Code cut at 200
characters when its 200-character head starts a fence spelling. Claude Code spells a cwd by replacing **each UTF-16
unit** that is not `[a-zA-Z0-9]` with `-`, from the cwd as stored, with no normalization. Every spelling the cut rule
compares against (`fence_folder_spellings`, `stored_fence_spellings`) has **one dash per code point**, built from the
fence **normalized to NFC**. So two kinds of long fence slip past the cut rule when the differing character comes
before character 200:

- a fence holding a character outside the BMP (an emoji is two UTF-16 units, so two dashes in the folder name, one in
  the spelling);
- a cwd stored decomposed (NFD): `é` is `e` plus U+0301, spelled `e-` in the folder name and `-` in the spelling.

In an uncut name the key matcher (`key_in`) catches both, but it has no prefix form. Measured on `main` with the test
helpers: fence `~/projects/📁` + 230 `a` + `/secret`, folder `cut(claude_code_spelling(fence))`: `folder_compartment`
returns `p:…`, not `fenced`, and `stored_folder_fenced` is False; the same for fence `~/projects/café` + 230 `a` +
`/secret` with the folder spelled from the NFD cwd, and for a child folder of each. The ASCII fence of the same length
reads `fenced`.

The fix gives the cut rule extra spellings: one dash per UTF-16 unit, and spellings built from the fence written NFD
without the NFC step. The checks fail closed, so a broader spelling set only fences more.

## What to build

1. In `scripts/crew_decisions.py`, right after `cut_head`, add:

   ```python
   def unit_spelling(text):
       """Spell text as Claude Code does: each UTF-16 unit that is not an ASCII letter or digit becomes "-"."""
       return "".join(ch if ch.isascii() and ch.isalnum() else "-" * utf16_units(ch) for ch in text)


   def cut_spellings(path):
       """Fence spellings only the cut rule needs: one dash per UTF-16 unit, from the texts fence_encodings spells,
       and from the fence written NFD without the NFC step (a cwd stored decomposed spells each mark). An uncut name
       gets these from the key matcher, which has no prefix form. Folded; reads no file or folder."""
       expanded = str(Path(path).expanduser())
       nfc = unicodedata.normalize("NFC", expanded)
       folded = "".join(ch if ch.isascii() else ch.casefold() for ch in nfc)
       texts = (nfc, folded, unicodedata.normalize("NFC", folded), unicodedata.normalize("NFD", expanded), _key(nfc))
       return tuple(dict.fromkeys(fold(unit_spelling(text)) for text in texts))
   ```

   Why each text: `nfc` is the fence as written, per unit; `folded` and its NFC form match `fence_encodings`' two texts
   (a fence typed with `ſ`, U+017F, matches a cwd typed `s`); the NFD form is a cwd stored decomposed; `_key(nfc)`
   is the decomposed and case-folded form (a fence typed with `ſ` and a cwd stored decomposed with a plain `s`). Not
   the Kelvin sign for these: NFC and NFD both turn it into `K` already.
   `_key` is already defined above `cut_head`; `utf16_units` too.

2. Add two cached spelling sets after `stored_fence_runs`, each the same shape as `fence_folder_spellings` (cache on
   the `CompartmentMap`, `tuple(dict.fromkeys(...))`):

   - `fence_cut_spellings(c)`: `fence_folder_spellings(c)` followed by `cut_spellings(path)` for each `f` in
     `c["fenced"]` and each `path` in `(f, os.path.abspath(Path(f).expanduser()))` (the same two paths
     `fence_folder_spellings` spells). Cache attribute `_cut_spellings`. Docstring: one line, "the spellings
     folder_fenced's cut rule compares, computed once per validated map."
   - `stored_cut_spellings(c)`: `stored_fence_spellings(c)`, then `fence_cut_spellings(c)`, then `cut_spellings(root)`
     for each `root` in `fenced_forms(c, "/")`. Cache attribute `_stored_cut_spellings`. One-line docstring.

   Declare `_cut_spellings = None` and `_stored_cut_spellings = None` in `class CompartmentMap` beside
   `_stored_spellings`.

3. In `folder_fenced`, the cut branch compares against `fence_cut_spellings(c)` instead of `fence_folder_spellings(c)`.
   In `stored_folder_fenced`, the cut branch compares against `stored_cut_spellings(c)` instead of
   `stored_fence_spellings(c)`. The `runs` argument stays as it is. Docstrings: add "with one dash per UTF-16 unit or
   from the fence written decomposed" to the existing "A cut name is fenced when its head starts a fence spelling"
   sentence in each, kept short.

4. Nothing else changes: no change to `encode`, `fence_encode`, `fence_encodings`, `dashed_in`, `dashed_prefix`,
   `cut_head`, the key matcher, the uncut checks, Rust, or any other caller.

## Tests first (red, then green)

In `tests/crew_decisions_test.py`:

- Give the module helper `claude_code_spelling(path)` a keyword `form="NFC"` and normalize with
  `unicodedata.normalize(form, …)`; update its docstring ("Spell a path as Claude Code does, normalized to form first,
  replacing each non-ASCII UTF-16 unit"). Replace the inline NFD spelling in `test_vf44_spellings_already_fenced`
  (`raw = …`, `units = …`, `nfd_folder = …`) with `claude_code_spelling(fence, form="NFD")`. That test must still pass.

Add to `class Compartments`, right after `test_cut_head`, using `claude_code_spelling`, `cut`, and
`self.config` / `self.c.check_compartments(self.config)` like the VF44 tests. Each check asserts both
`self.c.folder_compartment(c, folder) == "fenced"` and `self.c.stored_folder_fenced(c, self.c.fold(folder))`, in
subtests named `folder` and `stored`, for the cwd and for a child (`cwd + "/x"`):

- `test_cut_folder_name_outside_the_bmp_is_fenced`: fence `"~/projects/\U0001F4C1" + "a" * 230 + "/secret"`, folder
  `cut(claude_code_spelling(cwd))`. Subtest two: fence `"~/projects/\u017F\U0001F4C1" + "a" * 230 + "/secret"` (`ſ`),
  cwd the same path with a plain `s` in its place; this one needs the `folded` text. Red on `main`.
- `test_cut_folder_name_outside_the_bmp_at_the_cut_is_fenced`: a fence whose emoji's first UTF-16 unit is character
  200 of the folder name (pad `"~/projects/work/"` with `a` so `len(claude_code_spelling(prefix)) == 199` before the
  emoji, assert that length, then add `"\U0001F4C1" + "b" * 20`), so the cut falls between the emoji's two dashes.
  Fenced. Expected green on `main` already (the head ends on a dash the old spelling also has): keep it as a boundary
  pin and say in your report whether it was green or red there.
- `test_cut_folder_name_written_decomposed_is_fenced`: fence `"~/projects/café" + "a" * 230 + "/secret"` (written NFC
  in the config), folder `cut(claude_code_spelling(cwd, form="NFD"))`. Subtest two: fence
  `"~/projects/\u017Fafé" + "a" * 230 + "/secret"` (`ſ`, then `afé`), cwd the same path with a plain `s`,
  spelled with `form="NFD"`; this one needs the `_key` text. Red on `main`.
- `test_cut_folder_name_beside_a_unit_fence_is_not_fenced`: the first fence above; folders
  `cut(claude_code_spelling("~/projects/\U0001F4C1" + "b" * 230))` and
  `cut(claude_code_spelling("~/projects/café" + "b" * 230, form="NFD"))` are not fenced (both checks: not `"fenced"`,
  and False).
- `test_cut_spellings`: `self.c.cut_spellings("~/x\U0001F4C1é")` holds the spelling of the home plus `-x---` (emoji two
  dashes, `é` one) and the spelling plus `-x--e-` (decomposed), and every item is lower case ASCII.

Run red first: `python3 tests/crew_decisions_test.py Compartments` and show the new tests failing on their assertions
(an AttributeError for `cut_spellings` in `test_cut_spellings` is fine), before the code exists.
Then green: `python3 tests/crew_decisions_test.py` (the whole file) and `python3 tests/crew_extra_sources_test.py`.
If the resource gate is throttled, nothing changes: these suites are single-process.

## Done means

- Both suites pass.
- Mutation checks you run and report (copy the file aside with `cp`, restore it, and confirm with `cmp`; never
  `git checkout --`):
  1. `unit_spelling` writes one dash per character (drop `* utf16_units(ch)`): the outside-the-BMP test goes red.
  2. `cut_spellings` drops the NFD text and `_key(nfc)`: the decomposed test goes red.
  3. `cut_spellings` drops only `_key(nfc)`: the `ſ` decomposed subtest goes red.
  4. `stored_folder_fenced` compares against `stored_fence_spellings(c)` again: a `stored` subtest goes red.
- Report the red and green output (last lines only), the mutation results, and the files you changed. Do not commit;
  Claude commits.

## Fix-up 1 (the Verifier's should-fixes)

Same two files. Tests first, as above.

1. Tests, in `tests/crew_decisions_test.py`:
   - `claude_code_spelling(path, *, form="NFC")`: `form=None` spells the path exactly as given, with no normalization
     (`text = str(Path(path).expanduser())`, normalized only when `form` is not None). Docstring: one short added
     clause.
   - In `test_cut_folder_name_outside_the_bmp_is_fenced`, add a third pair: fence and cwd both
     `"~/projects/\U0002F800" + "a" * 230 + "/secret"` (a CJK compatibility ideograph outside the BMP that NFC and NFD
     both turn into a BMP character), folder spelled with `form=None` (the cwd as stored). The loop currently spells
     every pair with the default form, so give each pair its own form (a third tuple item) rather than special-casing.
     Red before the code change.
   - In the same test, add a fourth pair that pins the `folded` texts: fence `"~/projects/ßé\U0001F4C1" + "a" * 230 +
     "/secret"`, cwd `"~/projects/ssé\U0001F4C1" + "a" * 230 + "/secret"`, default form. It should be green before the
     code change; confirm it goes red when both `folded` and `unicodedata.normalize("NFC", folded)` are removed from
     `texts` (mutation, restore with `cp` and `cmp`).
2. Code, in `scripts/crew_decisions.py` `cut_spellings`: put `expanded` first in `texts` (the fence exactly as
   written, so a character whose NFC form has a different UTF-16 length is spelled as a cwd that stores it raw), and
   add "the fence as written" to the docstring's list.
3. Run `python3 tests/crew_decisions_test.py` (whole file) and `python3 tests/crew_extra_sources_test.py`. Report red,
   green, the mutation, and the files changed. Do not commit.
