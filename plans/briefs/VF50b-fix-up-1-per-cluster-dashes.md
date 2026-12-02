# VF50b fix-up 1 — match each fence letter by the dashes its typed forms can have, with no table and no cap

Brief for Codex. Lane V, runner V1, 2026-12-02. Card `bm3EesJG`. Spec: lane-v.md § VF50b. Branch `lane-v1/VF50b`,
which already holds a first design (brief `11cb864`, tests `89b66aa`, code `4b7bace`). That design failed its
Verifier, and this fix-up replaces it. Verifier: yes (a privacy check).

## Status after the first dispatch (V1, 2026-12-02)

The tests below are written and committed red on the branch, with three corrections by V1 (already made in the
text below): the facts are over non-ASCII code points, `garden-clubs` is fenced today, and the blow-up check times
a near miss. **Your job now is the code only:** decisions 1 to 7 in `scripts/crew_decisions.py`. Do not edit
`tests/crew_decisions_test.py`: those tests are the specification. If you believe one is wrong, stop and report
which and why. **Do not commit** (the sandbox cannot write this worktree's git metadata); leave the code change
uncommitted and V1 commits it.

## Amendment 2 (V1, 2026-12-02, after the second dispatch): two decisions replaced

The second dispatch built decisions 1 to 7 and stopped at 6 failures, on two gaps in the decisions themselves (both
checked by V1). These two replace the text they name; everything else stands, and the tests stay as they are.

- **Decision 5b, replaced: a producer may leave marks behind in any cluster it spans.** The typed form `ᾀ̂`
  (U+1F80 U+0302) has the key `α U+0313 U+0302 ι`: the producer `ᾀ` covers `α`, U+0313 and `ι`, and the circumflex
  of the first cluster is typed after it. So, for each entry with clusters `K1 … Kr` under this cluster's starter,
  with the starter not covered: each `Kj` (j = 1 … r) must have the starter of cluster `i + j - 1` and marks that
  are a sub-multiset of that cluster's marks (for `j == 1`, of the remaining marks). The new state is at cluster
  `i + r - 1` with its starter covered, and its remaining marks are the union (as a multiset) of what each spanned
  cluster has left after its `Kj` is taken out. Those leftover marks are then covered as any remaining marks are,
  by rule a (one mark, one or two dashes) or rule c (a marks-only producer), before the state moves on. The `r == 1`
  case is unchanged.
- **Decision 6's `project_fenced` line, replaced: a name key that starts with anything but an ASCII letter or digit
  is matched only from the name's first character.** `project_name` turns a name's leading `-` into `.`, and the
  existing check pins a dot-led spelling to the start for the same reason (`pinned`). Without it the tail key of
  `~/.ssh` matches `open-ssh` (`.` is one dash), which the existing tests forbid. Add a keyword argument
  `anchored=False` to `key_in` (part of its cache key): when true, the start state is added only before the first
  name character. In `project_fenced`, for each `k` in `fence_name_keys(c)`: when `k`'s first code point is an ASCII
  letter or digit, `key_in(k, folded) or key_in(k, dotless)` as before; otherwise, only when `folded` starts with
  `.`, `key_in(k, dotless, anchored=True)`. An empty `k` keeps the old rule (true). `folder_fenced` and
  `stored_folder_fenced` are unchanged (a folder spelling is the whole path, so nothing is pinned there).

## Why the first design failed

The first design added a fixed table, `UNJOINED_SPELLINGS`, of letters typed with zero or one accent, and refused a
fence whose spellings multiplied past 64. The Verifier and the security review found, each pair checked on APFS:

- A letter with two accents still fails open. The fence `aṥx-lab` (U+1E65) against the cwd `aſ́̇x-lab` (U+017F
  U+0301 U+0307) is spelled `a---x` on disk, and no fence spelling has three dashes. So do `aṣ́x` (U+1E63 U+0301)
  against `aſ̣́x` (U+017F U+0323 U+0301), and `aś̀x` (U+015B U+0300) against `aſ́̀x` (U+017F U+0301 U+0300).
  Over every cased base with zero or one extra mark, 5,010 pairs are missed, none of them in the table.
- The alternate spellings never mix with the fold spelling of the other letters: `straße-śx` against
  `strasse-ſ́x`, and `afìx` (U+00EC) against `aﬁ̀x` (U+FB01 U+0300).
- The cap refuses ordinary names: a Turkish folder with seven `ş` is refused.
- The Cyrillic test pair is vacuous: `О` plus U+0308 joins to `Ӧ`. The real unjoinable form is U+1C82 plus U+0308.

## The facts the design rests on

- Claude Code 2.1.331 resolves the cwd, normalizes it to NFC, and replaces each UTF-16 unit outside `[a-zA-Z0-9]`
  with `-` (DECISIONS, VF43; the binary's `e.replace(/[^a-zA-Z0-9]/g, "-")`). It does not fold case. Our side folds
  the folder name (`fold`), so the name we compare is lowercase ASCII letters, digits and `-`.
- APFS opens two names as the same folder when their keys are equal, where `key(s) =
  NFD(casefold(NFD(s)))`. Every fence and cwd pair in the tests below was checked that way.
- Measured 2026-12-02 on Python 3.12, over every code point `c` with `NFC(c) == c` that is not an ASCII letter or
  digit: the UTF-16 length of `c` is never more than the UTF-16 length of `key(c)`; when `key(c)` is one non-ASCII
  code point, the two lengths are equal; and for a non-ASCII `c`, the only keys that are all ASCII are `s`, `ss`,
  `st`, `ff`, `fi`, `fl`, `ffi`, `ffl` (an ASCII punctuation character's key is itself, so it is no producer). The
  test below rescans these.

So a typed form X of a fence is a sequence of NFC characters. Each covers a run of the fence's key: an ASCII letter
or digit covers itself and is spelled as itself; any other character covers its own key and is spelled with as many
dashes as it has UTF-16 units. Within one cluster (a starter and the combining marks after it), the marks may come
in any order, since canonical ordering can move them.

## Read first

- `AGENTS.md`; `.ai/DECISIONS.md`, the VF43, VF45, VF48 and VF50 entries.
- `scripts/crew_decisions.py`: `fold`, `encode`, `fence_encode`, `fence_encodings`, `FOLDS_TO_ASCII`, `MULTI_FOLDS`,
  `fold_runs`, `dashed_in` (its "pending" rule), `CompartmentMap`, `check_compartments`, `fence_folder_spellings`,
  `fence_folder_runs`, `folder_fenced`, `stored_fence_spellings`, `stored_fence_runs`, `stored_folder_fenced`,
  `folded_project_name`, `fence_name_spellings`, `project_fenced`, `record_compartment`, and the `live_record` caller
  of `stored_folder_fenced` (`grep -n stored_folder_fenced scripts/crew_decisions.py`).
- `tests/crew_decisions_test.py`, class `Compartments`: the tests from `test_fence_spellings_keep_every_pair_the_nfc_spelling_matched`
  to `test_fence_matches_a_multi_character_fold`.
- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md`.

## Decisions (settled; do not re-decide)

1. **Remove the first design.** Delete `UNJOINED_SPELLINGS`, `unjoined_choices`, `unjoined_spellings`, the 64 check
   in `check_compartments` (and the `math` import if nothing else uses it), and their uses in
   `fence_folder_spellings`, `stored_fence_spellings` and `fence_name_spellings`, so those three read exactly as on
   `origin/main`. Delete the tests `test_unjoined_spellings_rescan`, `test_unjoined_spellings_cap` and
   `test_unjoined_spellings_overmatch`; rewrite the others as below.
2. **Keep every existing check.** `dashed_in`, `fold_runs`, the existing spellings and their callers stay as they are.
   The new matcher is an extra `or` beside them in three places (decision 6), so nothing fenced today stops being
   fenced.
3. **The fence key.** New `fence_key(path)`: `key(NFC(str(Path(path).expanduser())))` with `key` as above (a small
   private helper `_key(s)` is fine). New `key_clusters(key)`: split a key into clusters, each a starter (a code point
   with `unicodedata.combining(ch) == 0`) and the code points after it with a non-zero combining class; a key that
   begins with a mark gets a first cluster with an empty starter. Return a tuple of `(starter, marks)` where `marks` is
   a tuple sorted by code point (order inside a cluster does not count). Cache it (`functools.lru_cache`).
4. **The producers.** New `key_producers()`, cached with `functools.cache`, built by one scan of every code point
   except surrogates, on first use and never at import. Keep a code point `c` when all of these hold: it is not an
   ASCII letter or digit; `unicodedata.normalize("NFC", c) == c`; `_key(c) != c`; and `_key(c)` is not a single
   non-ASCII code point (rule 5a covers those). For speed, skip `c` early when `unicodedata.decomposition(c) == ""`
   and `c.casefold() == c` (its key is itself). Store, keyed by the first cluster's starter (the empty string for a
   key that starts with a mark), a tuple of `(key_clusters(_key(c)), utf16_units(c), ascii)` entries, deduplicated,
   where `ascii` is true when the key holds an ASCII letter or digit. Measure the build time and report it; it must
   stay under 2 seconds here.
5. **The matcher.** New `key_in(key, name)`, cached with `functools.lru_cache(maxsize=4096)`: true when `name` (a
   folded folder spelling or project name, already lowercase) holds, as a substring, some spelling of a typed form of
   `key`. Simulate a set of states over `key_clusters(key)`, as `dashed_in` simulates positions:
   - A state is `(i, starter_done, remaining_marks, half)`: cluster index `i`; whether cluster `i`'s starter is
     covered (true from the start when the starter is empty); the multiset (sorted tuple) of its marks not yet
     covered; and `half`, which is `None` or the state to move to after one more `-` (the second unit of a
     character outside the BMP). A cluster with its starter covered and no marks left moves on: `(i + 1, ...)` with
     the next cluster's starter and marks; `i == len(clusters)` is the end.
   - Before each name character, add the start state for cluster 0 (a match may start anywhere).
   - On an ASCII letter or digit `ch`: a state whose starter is not covered and whose starter equals `ch` covers it.
     Nothing else reads a letter or digit.
   - On `-`, from a state with `half` set: go to `half`. Otherwise every one of these that applies:
     a. **One code point.** If the starter is not covered and is not an ASCII letter or digit, cover it. If the
        starter is covered, cover any one remaining mark. A code point outside the BMP takes two dashes (through
        `half`).
     b. **A producer whose key starts here, starter not covered.** For each entry under this cluster's starter in
        `key_producers()`, with clusters `K1 … Kr`: `K1`'s starter equals the cluster's starter; when `r == 1`,
        `K1`'s marks are a sub-multiset of the remaining marks, and the new state removes them and covers the
        starter; when `r > 1`, `K1`'s marks equal the remaining marks, each middle `Kj` equals cluster `i + j - 1`
        exactly (starter and sorted marks), and `Kr`'s starter equals cluster `i + r - 1`'s starter with its marks a
        sub-multiset of that cluster's marks, and the new state is that cluster with its starter covered and `Kr`'s
        marks removed. Use the entry's units (two units go through `half`).
     c. **A producer that is only marks, starter covered.** Entries under the empty starter with `r == 1` whose
        marks are a sub-multiset of the remaining marks remove them.
   - **The end.** When a `-` reaches the end (`i == len(clusters)`) by covering an ASCII letter or digit of the key
     (a producer entry with `ascii` true, as with `ſ` for `s` or `ß` for `ss`), it counts only when the next name
     character is `-` or the name ends, as in `dashed_in`'s pending rule (`~/clients` must not fence
     `~/client-portal`). Any other way of reaching the end returns true at once.
   - An empty key returns true, as `dashed_in` does for an empty spelling.
6. **Wire it in, cached per validated map like the spellings** (new `CompartmentMap` attributes `_folder_keys`,
   `_stored_keys`, `_name_keys`, each set only when `c` is a `CompartmentMap`, as the existing caches are):
   - `fence_folder_keys(c)`: `fence_key(path)` for `path` in each fence as written and made absolute (the same two
     paths `fence_folder_spellings` spells), deduplicated. `folder_fenced` also returns true when
     `any(key_in(k, folded) for k in fence_folder_keys(c))`.
   - `stored_fence_keys(c)`: `fence_folder_keys(c)`, plus `fence_key(root)` for each root in `fenced_forms(c, "/")`,
     plus, for each of those keys that starts with `fence_key(Path.home()) + "/"`, the rest of the key from that
     `/` on (the analogue of `stored_fence_spellings` stripping the home spelling). `stored_folder_fenced` also
     returns true when any of them is `key_in` the folded spelling.
   - `fence_name_keys(c)`: for each fence `f`, with `k = fence_key(os.path.abspath(Path(f).expanduser()))`: `k`
     itself; and the project-name tail, built as `folded_project_name` builds a name: if `k` starts with
     `fence_key(Path.home()) + "/"`, the rest after that `/`; else, if `k` matches `^/(users|home)/[^/]+/`, the rest
     after it; then drop a leading `projects/`. Do the same for `k` with a trailing `/.claude` or `/.claude/worktrees`
     removed, when it has one. `project_fenced` also returns true when any of them is `key_in` `folded` or `dotless`
     (its existing two locals). The `every` rule and the pinned leading-dot case stay as they are.
   - `live_record`, `record_compartment` and `folder_compartment` need no change: they go through the three above.
7. **No other behaviour changes.** The path check, `encode`, `fence_encode`, `fence_encodings`, `MULTI_FOLDS`,
   `fold_runs`, `dashed_in`, the Rust side and the CLI stay as they are. No new dependency. Docstrings in the
   module's style: one or two plain sentences saying what each function returns and why.

## Tests first (each red before the code; invented names only)

Add a test helper `claude_code_spelling(path)`: `NFC(str(Path(path).expanduser()))`, then each UTF-16 unit outside
`[A-Za-z0-9]` becomes `-` (encode with `utf-16-le` and walk the units), which is Claude Code's rule, unlike `encode`.

- **The failing pairs, every stored check.** Rewrite `test_unjoined_stored_checks` over these fence and cwd pairs
  (each path under `~/projects/work/`): `aΐx-lab` / `aΪ́x-lab` (U+0390; U+03AA U+0301), `śx` / `ſ́x`, `έx` / `ϵ́x`
  (U+03AD; U+03F5 U+0301), `ӧx` / `ᲂ̈x` (U+04E7; U+1C82 U+0308), `aṥx-lab` / `aſ́̇x-lab` (U+1E65; U+017F U+0301
  U+0307), `aṣ́x` / `aſ̣́x` (U+1E63 U+0301; U+017F U+0323 U+0301), `aś̀x` / `aſ́̀x` (U+015B U+0300; U+017F U+0301
  U+0300), `straße-śx` / `strasse-ſ́x`, `afìx` / `aﬁ̀x` (U+00EC; U+FB01 U+0300). First assert in the test that
  `_key` of the two is equal for each pair (so a wrong pair fails loudly). Spell the cwd with `claude_code_spelling`
  and keep the existing seams: `folder_compartment`, `stored_folder_fenced`, the four record shapes, both
  `live_record` fields, and another home.
- **The sweep.** A new test: group code points by `_key`, over every BMP code point from U+0041 that has a case
  (skip it when `ch.casefold() == ch and ch.upper() == ch`), alone, with one mark from U+0300 to U+036F, and with
  each ordered pair of two marks from U+0300, U+0301, U+0307, U+0308, U+030C, U+0323, U+0313, U+0342. For each text,
  its typed form is `NFC(text)`. For every two texts with equal keys, `key_in(fence_key(a), fold(claude_code_spelling(b)))`
  must be true. Collect failures and assert the list is empty. Keep the test under 30 seconds here; if it is
  slower, keep every base with zero and one mark and take the two-mark pairs only for bases whose code point is a
  multiple of 3, and say so in a comment.
- **The facts.** A test that rescans decision "The facts" over every non-surrogate code point and asserts all three.
- **Over-match, pinned.** For the fence `~/projects/work/aΐx-lab`: the folders spelled `a-x-lab`, `a--x-lab`,
  `a---x-lab` are fenced through `folder_compartment`; `a----x-lab` and `ab-x-lab` are not. For `~/projects/work/aśx`: `as-x` (an accepted over-match,
  the same as a typed `as.x`) and `a--x` are fenced; `a---x` and `asx` are not. `~/clients` still does not fence
  `~/client-portal` or `~/client/acme`, and still fences `~/clientſ`. ASCII fences (`~/garden-club`,
  `~/projects/work/notes`) fence nothing new: assert `folder_compartment` of `~/garden.club` and `~/garden-clubs`
  are fenced by `~/garden-club` (both are today: `dashed_in` finds a spelling inside a longer name) and by
  `~/projects/work/notes` are not.
- **No cap, no blow-up.** A fence of seven `ş` (`~/projects/work/` plus U+015F seven times, then `-notes`) loads and
  fences its own spelling, and a near miss (`-------notez`) is not fenced, checked in under 0.25 s after the
  producers are built (the near miss makes the key matcher run to the end; the limit is loose for a loaded machine).
  The same for a fence of `śa` eighteen times and the near miss `-a` seventeen times then `-b`.
- **Unchanged checks.** Keep `test_unjoined_spellings_leave_path_checks_unchanged`, renamed
  `test_key_matcher_leaves_path_checks_unchanged`, patching `key_in` instead of `unjoined_spellings`. Keep
  `test_fence_spellings_keep_every_pair_the_nfc_spelling_matched` and
  `test_fence_encodings_share_a_spelling_for_every_equal_pair` as they are on `origin/main` plus the stored pairs
  turned on.

## Run (the machine is loaded: at most 2 workers, one heavy command at a time)

- `python3 tests/crew_decisions_test.py Compartments` first, then the whole file once.
- Every suite that imports `crew_decisions`: `grep -l crew_decisions tests/*.py`; run each once.

## Don'ts

- Commit in two commits, each with `git commit -F <file>`: first the tests alone (they fail), message
  `tests: VF50b fix-up 1, each fence letter matches the dashes its typed forms can have: the two-accent, mixed and
  ligature pairs, a sweep of equal pairs, the facts rescanned, the over-match pinned, no cap (red; lane: V1)`; then
  the code, message `save: VF50b fix-up 1, a fence's folded key is matched cluster by cluster, each letter by the
  dashes its typed forms can have, beside the existing spellings; the table and the 64 cap are gone (Verifier
  must-fix and should-fixes, security review medium and low; lane: V1)`. No other commits; don't push.
- Don't touch `.ai/**`, `plans/**`, Rust or any other script.
- Invented names only; no real person, path or project in code, tests or comments.

## Report

One line per file changed; the red you saw for each new or rewritten test (the failing count before the code); the
final line of each command; the producer build time; the sweep's pair count and run time; any pair the sweep
found that the matcher misses, with why.
