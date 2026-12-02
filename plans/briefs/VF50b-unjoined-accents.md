# VF50b — a cwd typed with a letter and a separate accent that NFC can't join is matched on the stored checks

Brief for Codex. Lane V, runner V1, 2026-12-02. Card `bm3EesJG`. Spec: lane-v.md § VF50b (found by VF50's repeat
Verifier and delta security review). Verifier: yes (a privacy check).

## The gap

Claude Code names a transcript folder `path.replace(/[^a-zA-Z0-9]/g, "-")` over UTF-16 units, with no case fold
(read in the Claude Code 2.1.331 binary, 2026-12-02: `function w(e){return e.replace(/[^a-zA-Z0-9]/g,"-")}`; names
over 200 characters are cut and given a hash, which is VF44, not this slice). So a cwd typed `~/projects/work/aΪ́x-lab`
(U+03AA then U+0301; NFC can't join them, since no precomposed capital has both marks) is spelled `…-a--x-lab`. APFS
opens it as the same folder as `aΐx-lab` (U+0390). The fence `~/projects/work/aΐx-lab` is spelled `a-x` (its NFC
spelling) and `a---x` (its fold's), and no fold run lets two dashes stand for one or three. So `folder_fenced`
(and through it `folder_compartment`), `stored_folder_fenced`, the project and `p:` checks, `fence_folder`,
`fence_folder_resolved`, another home's records and `live_record` all miss it. Only the path check fences it.

## Read first

- `AGENTS.md`, `.ai/DECISIONS.md` (the VF48, VF50 and VF51 entries), `scripts/crew_decisions.py`: `fold`, `encode`,
  `fence_encode`, `fence_encodings`, `MULTI_FOLDS`, `fold_runs`, `dashed_in`, `check_compartments`,
  `fence_folder_spellings`, `stored_fence_spellings`, `fence_name_spellings`, and every other caller of
  `fence_encodings` (`grep -n 'fence_encodings(' scripts/crew_decisions.py`).
- `tests/crew_decisions_test.py`: `test_fence_spellings_keep_every_pair_the_nfc_spelling_matched`,
  `test_fence_encodings_share_a_spelling_for_every_equal_pair`, `test_fence_matches_a_multi_character_fold`.
- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`.

## Decisions (settled; do not re-decide)

1. **A table of letters Claude Code can spell with a different number of dashes.** Add a module constant
   `UNJOINED_SPELLINGS`: a dict from a key to a frozenset of spellings, holding exactly the keys of this scan whose
   spellings differ and are all dashes:
   for every BMP code point `ch` from U+0041 with a case (skip `ch` when `ch.casefold() == ch and ch.upper() == ch`),
   and for `mark` in `""` and U+0300 to U+036F: `text = ch + mark`, key `NFD(casefold(NFD(text)))`, spelling
   `re.sub(r"[^A-Za-z0-9]", "-", NFC(text))`. Keep a key when its set of spellings has two or more members and every
   member is only `-`. (Measured 2026-12-02 on Python 3: 36 keys, among them ΐ's (`ΐ`), ś's (`ś`), έ's (`έ`),
   Cyrillic `ӧ` and `ӧ́` (`{"--", "---"}`), and several Greek letters with ypogegrammeni.) Write the table as a literal,
   generated once by the scan and commented as in `MULTI_FOLDS` ("a scan; the test rescans it"); do not run the scan
   at import.
2. **Alternate fence spellings.** New function `unjoined_spellings(path)`: take `NFC(str(Path(path).expanduser()))`;
   split it into clusters, each one non-combining code point plus the combining marks after it; for each cluster, its
   key is `NFD(casefold(NFD(cluster)))`; where the key is in `UNJOINED_SPELLINGS`, the cluster may be spelled by any
   member of that set, else by `re.sub(r"[^A-Za-z0-9]", "-", cluster)`. Return every resulting spelling except the
   plain `encode(path)` one, in a stable order, deduplicated. Each spelling is a plain string like `encode`'s output;
   callers `fold` them as they fold `fence_encodings`.
3. **Use them wherever `fence_encodings` is used**: `fence_encodings(path)` keeps its two return values, and every
   caller that iterates them (folder, stored, name and project spellings, `fenced_forms` roots, the VF48/VF51 resolved
   spellings) also iterates `unjoined_spellings(path)`. The simplest correct way is to make `fence_encodings` return
   `(fence_encode(path), <the unfolded fold spelling>, *unjoined_spellings(path))`, if every caller treats it as an
   iterable of spellings; check each caller (some `zip` or index it) and adjust them so none breaks. `fold_runs` is
   unchanged: these spellings are whole alternatives, not runs.
4. **A cap, refused plainly.** A fence whose clusters give more than 64 spellings in total (the product of the set
   sizes) is refused by `check_compartments` with
   `compartments: the fenced folder <fence as written> has too many letters that can be typed more than one way; Voice can't fence it reliably. Rename the folder or fence the folder around it.`
   (same style as the other `compartments:` refusals; follow how they quote the fence). Nothing is fenced partially.
5. **No other behaviour changes.** The path check, `MULTI_FOLDS`, `fold_runs`, `dashed_in` and the Rust side stay
   as they are. No new dependency.

## Tests first (each red before the code)

- In `test_fence_spellings_keep_every_pair_the_nfc_spelling_matched`, turn the three `stored=False` pairs to
  `True`; they must go red now and green after.
- A new test with invented names that each stored check fences the unjoined spelling, for: `~/projects/work/aΐx-lab`
  against cwd `~/projects/work/aΪ́x-lab`, `~/projects/work/śx` against `~/projects/work/ſ́x`, `~/projects/work/έx`
  against `~/projects/work/ϵ́x`, and one Cyrillic pair (`ӧ` against its unjoinable typed form from the table): via
  `folder_compartment(c, encode(cwd))`, `stored_folder_fenced(c, fold(encode(cwd)))`,
  `record_compartment(c, {"project": project_name(encode(cwd))})`, a record with `fence_folder` set to the cwd's
  spelling, and `live_record` as the existing VF50 tests drive it.
- A new test that rescans (decision 1's scan) and asserts the result equals `UNJOINED_SPELLINGS`.
- **Over-match, measured in a test:** for a fence of plain ASCII names (`~/garden-club`, `~/projects/work/notes`)
  `unjoined_spellings` is empty, so nothing new matches; and for `~/projects/work/aΐx-lab`, the folders
  `…-a-x-lab`, `…-a--x-lab`, `…-a---x-lab` are fenced while `…-a----x-lab` and `…-ab-x-lab` are not.
- The cap: a fence with seven `ś` clusters (2^7 = 128 spellings) is refused with the exact sentence; six (64) loads.
- Keep `test_fence_encodings_share_a_spelling_for_every_equal_pair` passing; extend it, if cheap, to assert every
  equal pair in that scan now shares a spelling across `fence_encodings` including the unjoined ones.

## Run (the machine is loaded: at most 2 workers, one heavy command at a time)

- `python3 tests/crew_decisions_test.py` (it is unittest; run the touched classes first with `-k`, then the whole
  file once).
- Every suite that imports `crew_decisions`: `grep -l crew_decisions tests/*.py`, run each.
- `shellcheck` is not needed (no shell changed).

## Don'ts

- Don't commit; leave the changes in the working tree. Don't touch `.ai/**` or `plans/**`.
- Invented names only; no real person, path or project in code, tests or comments.

## Report

One line per file changed, the red you saw for each new or flipped test, the final line of each command, and the
number of spellings `unjoined_spellings` returns for each test fence.
