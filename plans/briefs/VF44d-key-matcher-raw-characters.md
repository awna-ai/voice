# VF44d: a fence holding a character NFC changes is fenced in an uncut folder name

Lane V, card `DdPz5kxS`. Python only: `scripts/crew_decisions.py` and `tests/crew_decisions_test.py`.

Read first: `AGENTS.md`, then `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md` and
`~/.codex/skills/security-and-hardening/SKILL.md`. This is a public repo: invented folder names only, no real person,
no fixed paths.

## Why

Claude Code spells a cwd by replacing **each UTF-16 unit** that is not `[a-zA-Z0-9]` with `-`, from the cwd **as
stored**, with no normalization (VF44b). Some characters change length under NFC:

- the CJK compatibility ideographs U+2F800 to U+2FA1D sit outside the BMP (two dashes), and NFC and NFD both turn each
  into one BMP character (one dash): U+2F800 becomes U+4E3D;
- composition exclusions such as U+0958 (Devanagari qa) and U+FB2A (Hebrew shin with shin dot) are one character (one
  dash), and NFC turns each into two (two dashes).

In an uncut folder name, the spelling matcher (`dashed_in` over `fence_folder_spellings` / `stored_fence_spellings`)
works from the fence normalized to NFC, and the key matcher (`key_in`) works from the fence's key. `key_in` learns how
many dashes a non-ASCII character may take from `key_producers()`, and `key_producers()` skips every character whose
NFC form differs from itself (`if unicodedata.normalize("NFC", char) != char: continue`), and every character whose key
is one non-ASCII character. So a cwd that stores one of these characters raw is spelled with a dash count no check
expects.

Measured on `main` (fence and cwd invented, each with a child folder `/x`): fence `~/projects/\U0002F800x/secret` with
the cwd stored the same, fence `~/projects/丽x/secret` with the cwd stored `\U0002F800`, fence
`~/projects/क़x/secret` with the cwd stored the same, fence `~/projects/क़x/secret` with the cwd stored
`क़`, and fence `~/projects/שׁx/secret` with the cwd stored the same: `folder_compartment` returns `p:…` and
`stored_folder_fenced` returns False for all ten folders. `record_cwd_drop_reason` still drops such records, since it
spells the cwd with `encode` (NFC): no change there.

APFS opens U+2F800 and U+4E3D as the same folder (canonically equivalent), so the fix has to work for a fence written
either way. That rules out spelling the fence as written (VF44b's cut-rule fix): a fence written `丽` with a cwd
stored `\U0002F800` would still be missed. The fix belongs in `key_producers()`.

A prototype of the change below fences all ten folders, keeps the producer scan at about 0.1 s and 12,280 entries,
keeps every producer's span at 3 clusters or fewer, adds no producer whose key starts with a mark and spans more than
one cluster, and leaves every existing `Compartments` test green.

## What to build

In `scripts/crew_decisions.py` `key_producers()`, only:

1. Delete the two lines

   ```python
           if unicodedata.normalize("NFC", char) != char:
               continue
   ```

2. Change the single-character skip so it keeps a character whose key is one non-ASCII character but whose UTF-16
   length differs from its key's:

   ```python
           if key == char or (len(key) == 1 and not key.isascii() and utf16_units(char) == utf16_units(key)):
               continue
   ```

3. Docstring: add one short sentence: "Characters NFC changes count too: Claude Code spells a cwd as stored, so U+2F800
   takes two dashes though its key is one BMP character, and U+0958 takes one though its key is two." Keep the
   existing sentences.

4. In `key_in`, the comment "Keep the marks-only rule: no NFC character's key starts with a mark and holds a starter
   today." becomes "Keep the marks-only rule: no producer's key starts with a mark and holds a starter today (the
   test pins it)."

Nothing else changes: no change to `encode`, `fence_encode`, `fence_encodings`, `dashed_in`, `dashed_prefix`,
`cut_spellings`, `record_cwd_drop_reason`, Rust, or any caller.

## Tests first (red, then green)

In `tests/crew_decisions_test.py`, `class Compartments`, right after `test_key_matcher_counts_two_dashes_outside_the_bmp`.
Use the module helper `claude_code_spelling(path, form=None)` to spell a cwd as stored.

- `test_uncut_folder_name_of_a_character_nfc_changes_is_fenced`: for each `(fence, cwd)` pair in the five measured
  above (U+2F800 both; fence U+4E3D, cwd U+2F800; U+0958 both; fence U+0915 U+093C, cwd U+0958; U+FB2A both), each
  `"~/projects/" + <char> + "x/secret"`: set `self.config["fenced"] = [fence]`, `c = self.c.check_compartments(...)`,
  and for the cwd and the child (`cwd + "/x"`) spelled with `form=None`, assert in subtests named `folder` and `stored`
  that `self.c.folder_compartment(c, folder) == "fenced"` and `self.c.stored_folder_fenced(c, self.c.fold(folder))`.
  Red on `main`.
- `test_uncut_folder_name_beside_a_character_nfc_changes_is_not_fenced`: fence `"~/projects/\U0002F800x/secret"`;
  the folders `claude_code_spelling("~/projects/\U0002F800y/secret", form=None)` and
  `claude_code_spelling("~/projects/क़y/secret", form=None)` are not fenced (`!= "fenced"` and False). Green on
  `main` and after.
- `test_key_matcher_sweeps_characters_nfc_changes`: for every code point (skip surrogates) whose
  `unicodedata.normalize("NFC", char) != char`, the key `self.c.fence_key("~/w/" + text + "x")` for `text` in
  `(char, unicodedata.normalize("NFC", char))` must satisfy
  `self.c.key_in(key, self.c.fold(claude_code_spelling("~/w/" + char + "x", form=None)))`. Collect failures as
  `hex(cp)` and assert the list is empty (print the count of characters swept and the time, as
  `test_key_matcher_equal_pairs_sweep` does; assert under 30 s). Red on `main`.
- In `test_key_matcher_many_accents` (the test holding the subtest `check="producer span bound"`), add, right after
  that subtest, a subtest `check="no marks-first producer spans clusters"`: every entry under the key `""` of `self.c.key_producers()` has
  exactly one cluster.

Run red first: `python3 tests/crew_decisions_test.py Compartments` and show the new tests failing on their assertions,
before the code changes. Then green: `python3 tests/crew_decisions_test.py` (the whole file) and
`python3 tests/crew_extra_sources_test.py`. These suites are single-process.

## Done means

- Both suites pass.
- Mutation checks you run and report (copy the file aside with `cp`, restore it, and confirm with `cmp`; never
  `git checkout --`):
  1. Put the `NFC != char` skip back: the sweep and the U+0958 subtests go red.
  2. Keep the deletion but restore the old single-character skip (drop `and utf16_units(char) == utf16_units(key)`):
     the U+2F800 subtests go red and the U+0958 ones stay green.
- Report the red and green output (last lines only), the mutation results, and the files you changed. Do not commit;
  Claude commits.
