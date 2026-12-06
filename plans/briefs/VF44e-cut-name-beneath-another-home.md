# VF44e: a cut folder name beneath another computer's home is fenced when the fence crosses the cut

Lane V, runner V1, 2026-12-06, card `6Q8P1nEf`. Written by Claude for Codex. Python only:
`scripts/crew_decisions.py` and `tests/crew_decisions_test.py`.

Read first: `AGENTS.md`, then `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md` and
`~/.codex/skills/security-and-hardening/SKILL.md`. This is a public repo: invented folder names only (`/Users/other`,
`projects`, runs of `a` and `b`), no real person, no fixed paths.

## Why

`stored_folder_fenced(c, folded)` checks a folder name stored in a record, which may come from another computer, so
it also matches each fence with this computer's home spelling taken off (`stored_fence_spellings` and
`stored_fence_keys` add those home-less tails, which start with `-` and `/`). In an uncut name the tails match
anywhere (`dashed_in` and `key_in` are substring matches), so `/Users/other/projects/…/secret` is fenced.

Claude Code cuts a folder name over 200 characters (`cut_head`). The cut branch of `stored_folder_fenced` only
matches from position 0 of the head (`dashed_prefix` and `key_in(..., anchored=True, prefix=True)`), and position 0
is another computer's home spelling, so the home-less tails never line up. Measured on voice `main` `93839e39`, both
False today (the name spelled by hand, cut at 200, an invented hash added):

1. fence `~/projects/` + 230 `a` + `/secret`; folder `/Users/other/projects/` + 230 `a` + `/secret` (259 long);
2. the same fence map with fence `~/projects/` + 150 `a` + `/` + 60 `b`; folder
   `/Users/other/projects/` + 150 `a` + `/` + 60 `b` + `/x` (235 long).

## The decision (settled at pickup; do not reopen)

In the cut branch of `stored_folder_fenced` only (not `folder_fenced`, which only sees this computer's own names),
also match each home-less tail as a prefix starting at a dash inside the head, the cut analogue of the uncut
substring match. Guard it so a short remainder at the end of the head can't fence on a few letters.

1. Two new cached helpers beside `stored_fence_keys`, each on a new `CompartmentMap` slot (add `_stored_tails = None`
   and `_stored_key_tails = None` to the class, as the other caches are):
   - `stored_fence_tails(c)`: exactly the home-less spellings `stored_fence_spellings` adds (`s[len(home):]` for
     each spelling that starts with `home + "-"`), deduplicated in order.
   - `stored_fence_key_tails(c)`: exactly the home-less keys `stored_fence_keys` adds (`k[len(home):]` for each key
     that starts with `home + "/"`), deduplicated in order.
   Refactor `stored_fence_spellings` and `stored_fence_keys` to build on them only if that keeps their output
   identical; otherwise leave them as they are.
2. A pure helper `tail_starts(head, need)` (or inline, if it reads better) giving each index `j` with
   `j >= 1`, `head[j] == "-"`, and `len(head) - j >= need`.
3. The guard, `need`, per tail:
   - for a spelling tail `t` with a second dash (`k = t.find("-", 1)`, `k != -1`): `need = k + 1`, so the remainder
     holds the tail's whole first folder name and the dash after it (`-projects-`);
   - for a key tail `t` with a second slash (`k = t.find("/", 1)`, `k != -1`): `need = k + 1` (a code-point count;
     each code point spells at least one character, so this is never stricter than the spelling);
   - for a tail with only one folder name (`k == -1`): it matches only at the single `j` where the head starts with
     another computer's home spelling with a login that holds no dash, that is where
     `re.match(r"-(?:users|home)-[a-z0-9]+(?=-)|[a-z]--users-[a-z0-9]+(?=-)", head)` ends (the head is already
     folded to lower case; check that by reading `fold`). No match: that tail is not tried.
4. In `stored_folder_fenced`'s cut branch, after the two existing checks, return True also when, for some spelling
   tail `t` and some allowed `j`, `dashed_prefix(t, head[j:], runs)`, or for some key tail `k` and some allowed `j`,
   `key_in(k, head[j:], anchored=True, prefix=True)`. Keep the existing checks and their order.
5. Update the docstring of `stored_folder_fenced` in one plain sentence: a cut name is also fenced when, after a
   dash, its head starts a fence's spelling or key with this computer's home taken off, holding at least the first
   folder name of it.

Names over-matched by this rule are the cut versions of names the uncut rule already fences, or a head too ambiguous
to tell apart from the fence after the cut; both fail closed. Nothing else changes: no new user-facing sentence, no
change to `folder_fenced`, `fence_cut_spellings`, `stored_cut_spellings`, `dashed_prefix` or `key_in`.

## Tests first (in `tests/crew_decisions_test.py`, beside `test_cut_folder_name_elsewhere_is_not_fenced`)

Spell other-home folders with the file's `claude_code_spelling("/Users/other/…")` and cut them with `cut(...)`;
check with `self.c.stored_folder_fenced(c, self.c.fold(folder))`.

1. `test_cut_folder_name_beneath_another_home_is_fenced`: both measured cases above (each with the cwd and its child
   `/x`), plus a login with a dot (`/Users/first.last/…`, spelled `-Users-first-last-…`) for case 1, and a Linux home
   (`/home/other/…`). All True. Run it red first on the current code, and say which subtests failed on their
   assertion.
2. `test_cut_folder_name_beneath_another_home_one_folder_fence`: fence `~/` + 230 `a`; folder `/Users/other/` + 230
   `a` + `/x`, cut: True. Then the same folder under a login holding a dot (`/Users/first.last/` + 230 `a`), which
   the one-folder rule doesn't cover: assert False and say why in a comment (a known limit, fails open only for a
   fence directly in the home folder beneath a dotted login on another computer).
3. `test_cut_folder_name_beneath_another_home_elsewhere_is_not_fenced`: with fence `~/projects/` + 230 `a` +
   `/secret`, each of these cut names stays False:
   - `/Users/other/projects-old/` + 230 `a` (a sibling whose name starts the same);
   - `/Users/other/play/` + 230 `a`;
   - the guard, as two subtests on `/Users/other/` + N `b` + `/projects/` + 230 `a` + `/secret` (spelled
     `-Users-other-` is 13 characters):
     - N = 182: the head (the first 200 characters) ends in `-proj`, cut inside `projects`. Assert False.
     - N = 176: the head ends in `-projects-a`, so it holds the tail's whole first folder name. Assert True (too
       ambiguous to tell from the fence after the cut, so it fails closed).
     In each, assert `len(spelled) > 200` and the head's last characters (`folder[:200].endswith(...)`), so the test
     proves what it says.
4. Keep every existing `Compartments` test green, `test_cut_folder_name_elsewhere_is_not_fenced` above all.

Mutation checks (each must turn a new test red; back up with `cp`, restore, check with `cmp`; never
`git checkout --`):
- drop the new tail clause from `stored_folder_fenced`;
- set every `need` to 1 (the N = 182 subtest in test 3 must go red);
- let a one-folder tail try every dash (test 3's `projects-old` sibling or a new subtest must go red; if none does,
  add the subtest that does).

## Checks

- `python3 -m unittest tests.crew_decisions_test -k cut -k another -k Compartments` while working, then the whole
  file: `python3 -m unittest tests/crew_decisions_test.py` (it needs a Mac; it runs here).
- `python3 -m py_compile scripts/crew_decisions.py`.
- Do not commit; the sandbox can't write the git index. Leave the changes in the worktree and report: the red run
  (which subtests failed and how), the green run counts, each mutation and the test it turned red, and anything you
  could not run.
