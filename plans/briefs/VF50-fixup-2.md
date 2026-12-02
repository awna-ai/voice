# VF50 fix-up 2: keep the NFC spelling and add the unnormalized one

Lane V, runner V1, 2026-12-02. Branch `lane-v1/VF50`, on top of fix-up 1 `bb2931f` (briefs
`plans/briefs/VF50-multi-character-folds.md` and `plans/briefs/VF50-fixup-1.md`). Read `AGENTS.md`; skills
`~/.codex/skills/tdd-skill/SKILL.md` and `~/.codex/skills/code-quality/SKILL.md`. Invented names only. One test
process at a time: the machine is loaded. All code changes are in `scripts/crew_decisions.py`.

## The gap (delta security review, medium; a regression from fix-up 1)

Fix-up 1 made `fence_encode` stop normalizing after folding. That fixed `ǰ` against `J̌`, but it split pairs the
NFC spelling had joined. Measured by the review on this Mac's APFS (`os.path.samefile` true for each):

- (a) fence `~/projects/work/ΐx` (U+0390), cwd `~/projects/work/Ϊ́x` (U+03AA U+0301):
  `path_compartment(c, <cwd>, os.getcwd(), resolve=False)` was `fenced` at `cd50077` and is `p:work---x` now;
- (b) fence `~/projects/work/Ϊ́x`, cwd `~/projects/work/ΐx`: `stored_folder_fenced` went from True to False, and
  `record_compartment` by project from `fenced` to `p:work--x`;
- (c) fence `~/projects/work/śx` (U+015B), cwd `~/projects/work/ſ́x` (U+017F U+0301); and fence `~/projects/work/έx`
  (U+03AD), cwd `~/projects/work/ϵ́x` (U+03F5 U+0301): the path check went from `fenced` to `p:work`.

Measured by Claude before writing this brief, over every cased code point alone and with each mark U+0300 to
U+036F, grouped by APFS-style caseless key (NFD of casefold of NFD), 183,668 equal pairs: the NFC spelling alone
misses 13 pairs, the unnormalized spelling alone misses more, and the two together miss 0. (Normalizing to NFD
after folding also misses 0, but it spells `~/projects/café` as `cafe-`, so it would fence `~/projects/cafe-notes`;
don't use it.)

## The fix (locked)

1. Restore `fence_encode` to exactly its `cd50077` form (`git show cd500778:scripts/crew_decisions.py`): docstring
   `"""encode(path), each non-ASCII character case-folded first: APFS opens ſ as s and ß as ss."""`, body
   `path = unicodedata.normalize("NFC", str(Path(path).expanduser()))` then
   `return encode("".join(c if c.isascii() else c.casefold() for c in path))`.

2. Directly below it add:

   ```python
   def fence_encodings(path):
       """fence_encode(path), and the same folded spelling not normalized again. NFC turns ǰ's fold (j plus U+030C)
       back into ǰ, while a cwd typed J̌ keeps two characters; without NFC, ΐ and Ϊ́ spell apart. Any two names APFS
       opens as one folder share at least one of the two (a scan of every cased letter, alone and with one mark)."""
       folded = "".join(c if c.isascii() else c.casefold()
                        for c in unicodedata.normalize("NFC", str(Path(path).expanduser())))
       return fence_encode(path), re.sub(r"[^A-Za-z0-9]", "-", folded)
   ```

   It must call `fence_encode` (a test patches `fence_encode` to prove a path never reaches it).

3. Use both spellings wherever a fence spelling is made, and compare like with like:
   - `FenceRoots.__new__`: `value.comparisons = tuple((tuple(map(fold, root.parts)),
     tuple(map(fold, fence_encodings(root)))) for root in value)`.
   - `matches_fence`: `encoded = tuple(map(fold, fence_encodings(path)))`, and the test becomes
     `parts[:len(root)] == root or any(s in e for s, e in zip(spellings, encoded))`, with the loop unpacking
     `for root, spellings in comparisons`.
   - `fence_folder_spellings`: `for s in (fold(encode(path)), *map(fold, fence_encodings(path)))`.
   - `stored_fence_spellings`: for each root, `for s in (fold(encode(root)), *map(fold, fence_encodings(root)))`.
   - `fence_name_spellings`: `full_folded` becomes the two folded spellings (yield both where `full_folded` was
     yielded); `for spelling in (folded_project_name(encode(f)), folded_project_name(fence_encode(f)))` becomes
     `for spelling in (folded_project_name(encode(f)), *map(folded_project_name, fence_encodings(f)))`; and
     `for enc in (encode(f), fence_encode(f))` becomes `for enc in (encode(f), *fence_encodings(f))`.
   - Any other `fence_encode(` call in the file: check whether it makes a fence or path spelling for matching; if
     it does, use both the same way and say so in the report; if not, leave it.

4. `fold_runs` (security review low: the mark filter ran once per key per text). Build each filtered text once per
   distinct mark set, not once per key: compute the keys' NFD forms and mark sets once (module level beside
   `MULTI_FOLDS`, or at the top of the function), group the keys by mark set, and filter each text once per group.
   Behaviour unchanged; the existing tests must stay green.

5. `.ai/DECISIONS.md`, in the VF50 entry (the repeat Verifier's two should-fixes):
   - replace the sentence `` A map with no such fence matches exactly as before, so `~/.config` alone never fences
     `app-config`. `` with `` A map whose fences hold no such fold gets no new runs, so `~/.config` alone never
     fences `app-config`. ``;
   - replace the sentence that starts `` `fence_encode` no longer normalizes again after folding`` and runs to
     `this closes VF42's capital-letter case.` with exactly:
     `` A fence is spelled both ways after folding, normalized to NFC and not, so a fence `~/ǰx` also fences a cwd
     typed `~/J̌x`, whose capital has no single character, and still fences everything the NFC spelling alone did.
     This closes VF42's capital-letter case except for the Greek letters whose fold is three characters (`ΐ`, `ΰ`,
     `ῒ`, `ῢ`): a stored record of a cwd typed with the capital and a separate accent (`Ϊ́`) is still missed (VF50b). ``

## Tests first (`tests/crew_decisions_test.py`, class `Compartments`)

1. New `test_fence_spellings_keep_every_pair_the_nfc_spelling_matched`: for each `(fence, cwd)` in
   `("~/projects/work/ΐx", "~/projects/work/Ϊ́x")`,
   `("~/projects/work/Ϊ́x", "~/projects/work/ΐx")`,
   `("~/projects/work/śx", "~/projects/work/ſ́x")`,
   `("~/projects/work/έx", "~/projects/work/ϵ́x")`,
   `("~/projects/work/aΪ́x", "~/projects/work/aΐx")` and
   `("~/projects/work/aſ̧x", "~/projects/work/aşx")` (the repeat Verifier's cases), set `self.config["fenced"] = ["~/garden-club",
   fence]`, compile, and assert in subtests: `path_compartment(c, Path(cwd).expanduser(), os.getcwd(),
   resolve=False) == "fenced"`, and for `folder = self.c.encode(cwd)`, `stored_folder_fenced(c, self.c.fold(folder))`
   is True and `record_compartment(c, {"project": self.c.project_name(folder)}) == "fenced"`. Red on `bb2931f` for
   the cases the review measured; say which subtests were red.
2. New `test_fence_encodings_share_a_spelling_for_every_equal_pair`: over every code point from `0x41` to `0xFFFF`
   whose `casefold()` or `upper()` differs from itself, alone and followed by each mark U+0300 to U+036F, group the
   strings by `unicodedata.normalize("NFD", unicodedata.normalize("NFD", s).casefold())`; for every pair in a group,
   assert some `i` has `self.c.fold(self.c.fence_encodings(a)[i]) == self.c.fold(self.c.fence_encodings(b)[i])`.
   Collect failures into a list and assert it is empty (one assertion, not 180,000 subtests). Report its run time.
3. The fix-up 1 pairs in `test_fence_matches_a_multi_character_fold` and
   `test_data_volume_spelling_of_a_capital_with_a_combining_mark_is_fenced` must stay green.

## Verify, then report

- New tests red first where stated, then green; then the whole `python3 tests/crew_decisions_test.py`, then the six
  other suites that import it (`git grep -l crew_decisions tests/*.py`).
- Mutations (`cp` backup, restore, `cmp`; never `git checkout --`): (a) `fence_encodings` returns only
  `fence_encode(path)` twice: the fix-up 1 ǰ/ẖ/ὐ pairs and test 2 go red; (b) it returns only the unnormalized
  spelling twice: test 1 and test 2 go red; (c) `matches_fence` compares only the first spelling: test 1's path
  subtests or the data-volume test go red. Report each.
- Commit nothing. Report the files changed, red and green counts, suite counts, mutation results.
