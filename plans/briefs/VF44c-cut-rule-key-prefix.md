# VF44c: a cut folder name is fenced when its head starts a typed spelling of a fence's key

Lane V, card `tdwq8hzw`. Python only: `scripts/crew_decisions.py` and `tests/crew_decisions_test.py`.

Read first: `AGENTS.md`, then `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md` and
`~/.codex/skills/security-and-hardening/SKILL.md`. This is a public repo: invented folder names only, no real person,
no fixed paths.

## Why

Claude Code names a transcript folder by replacing each UTF-16 unit of the cwd **as stored** that is not
`[a-zA-Z0-9]` with `-`, and cuts a name over 200 characters, adding a hash we cannot recompute (VF44). The cut branch
of `folder_fenced` and `stored_folder_fenced` fences a cut name when its 200-character head starts a fence spelling
(`dashed_prefix` over `fence_cut_spellings` / `stored_cut_spellings`). Every one of those spellings is a whole-path
spelling: wholly NFC, wholly NFD, or the fence's own written text (VF44b). The key matcher (`key_in`) fences any typed
spelling of the fence's key in an uncut name, cluster by cluster, but has no prefix form, so the cut branch never uses
it.

Measured on `main` `25ff8b3b` (each fence `"~/projects/" + <part> + "a" * 230 + "/secret"`, the cwd stored as shown,
spelled with no normalization, then cut; the cwd and its child `/x`): `folder_compartment` is not `fenced` and
`stored_folder_fenced` is False for all twelve folders of these six:

1. a cwd mixing composed and decomposed parts: fence part `café/résumé`, cwd part `café/` + `résumé` written NFD;
2. a partly composed letter: fence part `ǘx` (ǘ), cwd part `ǘx` (ü composed, plus the acute);
3. a Hangul LV syllable plus a trailing jamo: fence part `한x`, cwd part `한x`;
4. to 6. a fence written NFC with the cwd storing a character NFC changes raw (VF44d's Verifier): fence part
   `丽x` with cwd part `\U0002F800x`; `क़x` with `क़x`; `שׁx` with `שׁx`.

A prototype of the change below fences all twelve, still leaves a sibling unfenced, and keeps the existing
`Compartments` tests green.

## What to build

In `scripts/crew_decisions.py`:

1. `key_in(key, name, *, anchored=False, prefix=False)`. The only change in its body is the last line:
   `return pending` becomes `return pending or (prefix and bool(states))`. Docstring: add one sentence, "With
   prefix, a name that ends part way through the key also matches: a cut folder name's head (use with anchored)."
2. `folder_fenced`: the cut branch returns
   `any(dashed_prefix(s, head, runs) for s in fence_cut_spellings(c)) or any(key_in(k, head, anchored=True, prefix=True) for k in fence_folder_keys(c))`
   (wrap the line the way the uncut check above it is wrapped).
3. `stored_folder_fenced`: the same, with `stored_cut_spellings(c)` and `stored_fence_keys(c)`.
4. Both docstrings: after "A cut name is fenced when its head starts a fence spelling with one dash per UTF-16 unit or
   from the fence written decomposed" add ", or a typed spelling of a fence's key".

Nothing else changes: no change to `cut_spellings`, `dashed_prefix`, `key_producers`, the uncut checks, the name
checks (`project_fenced` keeps calling `key_in` without `prefix`), Rust, or any other caller.

## Tests first (red, then green)

In `tests/crew_decisions_test.py`, `class Compartments`, right after `test_cut_spellings`. Use the module helpers
`claude_code_spelling(path, form=None)` (the cwd as stored) and `cut`.

- `test_cut_folder_name_of_a_mixed_or_raw_cwd_is_fenced`: for each of the six (fence part, cwd part) pairs above, fence
  `"~/projects/" + fence_part + "a" * 230 + "/secret"` and cwd the same with `cwd_part`; set
  `self.config["fenced"] = [fence]` and `c = self.c.check_compartments(self.config)`; for the cwd and the child
  (`cwd + "/x"`), `folder = cut(claude_code_spelling(path, form=None))`; assert `len(folder) > 200`, then in subtests
  named `folder` and `stored` that `self.c.folder_compartment(c, folder) == "fenced"` and
  `self.c.stored_folder_fenced(c, self.c.fold(folder))`. Write the NFD part as
  `unicodedata.normalize("NFD", "résumé")` so the file stays readable. Red on `main`.
- `test_cut_folder_name_beside_a_mixed_fence_is_not_fenced`: fence `"~/projects/café/résumé" + "a" * 230 +
  "/secret"`; the folders `cut(claude_code_spelling("~/projects/café/resume" + "b" * 230, form=None))` and
  `cut(claude_code_spelling("~/projects/cafe/r\u00e9sum\u00e9" + "b" * 230, form=None))` (no accent on
  `cafe`) are not fenced (`!= "fenced"` and False). Green on `main` and after.
- `test_key_in_prefix`: with `k = self.c.fence_key("~/w/caf\u00e9/x")` and
  `home = self.c.fold(claude_code_spelling("~/w"))`, assert each of:
  - `key_in(k, home + "-caf", anchored=True, prefix=True)` is True (ends part way);
  - `key_in(k, home + "-cafe-", anchored=True, prefix=True)` is True (the `é` spelled decomposed);
  - `key_in(k, home + "-caf", anchored=True)` is False (no prefix);
  - `key_in(k, home + "-cab", anchored=True, prefix=True)` is False (leaves the key);
  - `key_in(k, "-zz" + home + "-caf", anchored=True, prefix=True)` is False (anchored: the key must start the name).

Run red first: `python3 tests/crew_decisions_test.py Compartments` and show the new tests failing on their assertions
(a TypeError for the unknown `prefix` keyword in `test_key_in_prefix` is fine) before the code changes. Then green:
`python3 tests/crew_decisions_test.py` (the whole file) and `python3 tests/crew_extra_sources_test.py`. These suites
are single-process.

## Done means

- Both suites pass.
- Mutation checks you run and report (copy the file aside with `cp`, restore it, and confirm with `cmp`; never
  `git checkout --`):
  1. `key_in` returns `pending` again (drop the prefix clause): the mixed-or-raw test goes red.
  2. `stored_folder_fenced` drops its new key clause: a `stored` subtest goes red and every `folder` subtest stays
     green.
  3. `key_in` called with `anchored=False` in `folder_fenced`'s cut branch: report whether any test goes red (an
     unanchored prefix over-fences; if nothing catches it, add one `test_cut_folder_name_beside_a_mixed_fence_is_not_fenced`
     case that does, and say which).
- Report the red and green output (last lines only), the mutation results, and the files you changed. Do not commit;
  Claude commits.
