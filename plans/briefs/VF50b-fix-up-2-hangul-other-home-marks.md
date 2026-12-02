# VF50b fix-up 2 — Hangul producers, project names under another home, and a letter with many accents

Brief for Codex. Lane V, runner V1, 2026-12-02. Card `bm3EesJG`. Branch `lane-v1/VF50b`, on top of fix-up 1 (brief
`VF50b-fix-up-1-per-cluster-dashes.md`, code `94bc7c3`). Fix-up 1's repeat Verifier (Opus) failed it on one must-fix
and raised three should-fixes; the security review raised the third as a low. Each is checked by V1. Everything in
fix-up 1 stands except what this brief changes.

## Read first

- `AGENTS.md`; `.ai/DECISIONS.md`, the VF50b entry (the last one).
- `scripts/crew_decisions.py`: `key_producers`, `key_in`, `fence_name_keys`, `project_fenced`, `project_name`,
  `check_compartments` and how it raises `CompartmentConfigError`.
- `tests/crew_decisions_test.py`, class `Compartments`: `test_unjoined_stored_checks` to
  `test_key_matcher_no_cap_or_blow_up`, and `claude_code_spelling`.
- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md`.

## Decisions (settled; do not re-decide)

1. **Hangul (must-fix).** `key_producers` skips a code point early when `unicodedata.decomposition(char) == ""` and
   `char.casefold() == char`. Python returns `""` for every Hangul syllable (U+AC00 to U+D7A3), yet NFD splits each
   into two or three jamo, so all 11,172 are skipped and `key_in(fence_key("한"), "-")` is false: the fence
   `~/projects/work/한śx` does not fence the cwd `~/projects/work/한ſ́x`, which APFS opens as the same folder. Change
   the early skip to `unicodedata.normalize("NFD", char) == char and char.casefold() == char`. Nothing else in the
   scan changes.
2. **Project names under another home (should-fix).** `project_name` strips another home as
   `^-(Users|home)-[A-Za-z0-9]+-`, which stops at the first character of the user name that isn't an ASCII letter
   or digit (`jean.doe` leaves `doe-…`; `josé` leaves `-…`, then `.…`). `fence_name_keys` strips
   `^/(users|home)/[^/]+/` in key space, so for such a user name the dot-led tail is anchored where the name doesn't
   start with `.`. Fix:
   - `fence_name_keys` returns pairs `(key, anchored)` instead of keys (cache the pairs the same way).
   - A key that starts with `/` (the full key, and the new key below) is **not** anchored: it is matched anywhere,
     as the existing full-path spellings are by `dashed_in`. A tail key (the rest after this home, or after another
     home, with `projects/` dropped) is anchored exactly when its first code point is not an ASCII letter or digit,
     as now.
   - For a key not under this home that matches `^/(users|home)/[^/]+(/.*)$`, also yield group 2 (the rest, starting
     with `/`) as an unanchored key. It covers every user name `project_name` strips only in part. It over-matches
     only for a fence in another user's home (`/Users/other/.ssh` also fences a project `foo--ssh`), which fails
     closed and is accepted.
   - `project_fenced` uses each pair: unanchored, `key_in(k, folded) or key_in(k, dotless)`; anchored, only when
     `folded` starts with `.`, `key_in(k, dotless, anchored=True)`. An empty key keeps fencing every record.
3. **A letter with many accents (should-fix; security review low).** Inside one cluster, `key_in`'s states are the
   subsets of its distinct marks, so its time grows about sevenfold per two more distinct marks (18 marks: 3 s).
   Fail closed and say so:
   - `check_compartments` refuses a fence whose key (`fence_key` of the fence as written) has a cluster with more than
     12 distinct marks, with `CompartmentConfigError` and the message
     `compartments: the fenced folder {fence} has a letter with more than 12 accents; Voice can't check it quickly.
     Rename the folder or fence the folder around it.` (`{fence}` as written in the config).
   - `key_in` returns true at once for a key with such a cluster (a link target resolved by `fenced_forms` can hold
     one even when the fence as written doesn't). Name the limit once, `MAX_CLUSTER_MARKS = 12`.
4. **Notes.** Fix the `key_producers` docstring (it returns entries keyed by a key's first starter: clusters, UTF-16
   units, and whether the key holds an ASCII letter or digit). Rename the local `ascii` (it shadows the builtin) to
   `covers_ascii` in both places. Keep the `len(produced) != 1` guard in `key_in` with a one-line comment that it
   holds the marks-only rule (no NFC character's key starts with a mark and holds a starter today).
5. **No other behaviour changes.** Same style; no new dependency; don't touch Rust or other scripts.

## Tests first (each red before the code; invented names only)

- In `test_unjoined_stored_checks`, add the pair `("한śx", "한ſ́x")` (U+D55C).
- New `test_key_matcher_hangul`: `key_in(fence_key("~/projects/work/한"), fold(claude_code_spelling("~/projects/work/한")))`
  is true, and a sweep over every Hangul syllable `h`: `key_in(fence_key(h), "-")` is true.
- New `test_project_names_under_another_home`: with the fences `/Users/jean.doe/projects/.śx`,
  `/Users/josé/projects/.śx` and `/Users/jean.doe/.śx` (each alone), and the cwd typed with `ſ́` for `ś`:
  `record_compartment(c, {"project": project_name(claude_code_spelling(cwd))})` and the `"p:"` form are `"fenced"`.
  Check in the test that `project_name` gives `doe-projects----x`, `.projects----x` and `doe----x` for the three
  (so a wrong spelling fails loudly). Keep `~/.ssh` not fencing `open-ssh` (an existing test).
- New `test_key_matcher_many_accents`: a fence of `~/projects/work/a` plus U+0300 to U+030C (13 marks) then `b` is
  refused with exactly the message above; with U+0300 to U+030B (12 marks) it loads and a near miss (a name of the
  right shape that isn't fenced) is checked in under 0.25 s; and `key_in` with a key holding a 13-mark cluster
  returns true for any name, at once.

## Run (the machine is loaded: at most 2 workers, one heavy command at a time)

- `python3 tests/crew_decisions_test.py Compartments` red first (note the failing count), then green; then the whole
  file once and each suite that imports `crew_decisions` once.

## Don'ts

- **Do not commit** (the sandbox can't write this worktree's git metadata): leave tests and code uncommitted, and V1
  commits them as two commits.
- Don't touch `.ai/**`, `plans/**`, Rust or any other script.
- Invented names only.

## Report

One line per file changed; the red you saw (the failing count) before the code; the final line of each command; the
producer build time and entry count after decision 1.
