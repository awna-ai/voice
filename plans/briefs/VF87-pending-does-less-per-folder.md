# VF87: `pending` does less for each folder and each transcript

Card `xmfHRNY8` (lane V). For Codex. Skills to load first: `~/.codex/skills/tdd-skill/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`. Read `AGENTS.md`.
Follows VF84 (`plans/briefs/VF84-pending-skips-old-files-first.md`).

## The problem

`cmd_pending` in `scripts/crew_decisions.py` still takes over 120 seconds on a busy computer with 5,600 transcript folders,
and its caller stops it there. Processor time for one call, measured 2026-12-25 (3.4 s in all at normal priority; a
background job takes five to six times as long):

| Part | Seconds |
|---|---|
| parsing every line of 130 recent transcripts (390 MB), though none held an ask | 1.6 |
| the fence check on 5,600 folder names (`dashed_in`, `key_in`) | 0.5 |
| resolving each folder from `/` down (`safe_resolve`), though all share one parent | 0.5 |
| the fence check and `lstat` on 10,200 old files | 0.6 |
| `key_producers`, which looks at every Unicode character one by one | 0.1 |

A scratch version of what follows took 1.4 s, and printed the same bytes on real history over 24 and 240 hours.

## What must not change

- **Nothing in a fenced folder is listed, opened or looked at (`lstat` included) before its check passes.** That holds for a
  fence that is one name inside a passing folder too.
- **Every fence answer stays exactly as it is.** A shortcut may only say "not fenced" when the full matcher would. When
  unsure, run the full matcher.
- The resolved transcripts folder is a local value of one `cmd_pending` call. It is never kept on the map, a module or a cache.
- `pending` prints the same lines in the same order, and writes the same seen file.
- No existing test is edited.

## What to build (only `scripts/crew_decisions.py` and `tests/crew_decisions_test.py`)

### 1. `key_producers`: skip blocks of characters that nothing changes

Go through the code points 256 at a time. Skip a block when NFD and `casefold` both leave its text as it was: then neither
changes any character in it, so the loop would have skipped each one. In the other blocks keep the loop as it is. Say why
in a comment of at most two lines. The surrogates are blocks nothing changes, so their own check goes. The returned value
is the same.

### 2. The two matchers: look for the text that must be there first

Two cached helpers (`functools.lru_cache(maxsize=4096)`), each beside its matcher:

- `fixed_text(spelling, runs)`: the stretches of `spelling` in which no character is part of an occurrence of any of `runs`,
  as a tuple with no empty string and no repeats. In `dashed_in` such a character is only ever matched by itself, one after
  the other, so a name that holds the spelling holds every stretch.
- `fixed_key_text(key)`: the same for `key_in`, over `matcher_clusters(key)`. A cluster is fixed when its starter is an ASCII
  letter or digit, it has no marks, and no `key_producers()` entry covers it. An entry covers the clusters from `i` on when
  all its clusters fit there, starter for starter, with each one's marks held by the key's cluster (as many of each mark, the
  rule `subtract` applies). A stretch is a run of neighbouring fixed clusters. Everything else ends a stretch, `/` included,
  because a dash stands for it.

`dashed_in` returns False when any stretch is not in `name`, right after its empty-spelling check. `key_in` does the same
right after its `clusters is None` check, **except with `prefix=True`**, where the name may stop part of the way through the
key. `WORK_STEPS` keeps counting only the matchers' own steps. Leave `dashed_prefix` alone.

### 3. `expanded_fence_encodings`: an ASCII path has one spelling

For a path that is all ASCII and does not start with `~`, both results are the path with every character that is not an
ASCII letter or digit turned into `-`. Return it twice without the rest of the work.

### 4. One resolved parent for all transcript folders

- `entry_fenced(c, path, real, cwd)`: whether a fence covers an entry, by the path it was listed at or by its resolved path
  `real`; looks at nothing. When `path` is not already equal to `real`, make it absolute as `old_regular_file` does today, and
  check it against `lexical_fences` if it still differs. Then check `real` against `fenced_forms`. Equal paths need the second
  check only, because `fenced_forms` holds every root `lexical_fences` holds. Say that in the docstring.
- `transcript_place(m, folder, real_parent=None, cwd=None)`: with no `real_parent`, as today. With one, after the name check:
  `real = real_parent / folder.name`; fenced by `entry_fenced` gives `("fenced", None)`; then `os.lstat(real)`. A link takes
  today's `safe_resolve` path. Anything else, a missing entry (`FileNotFoundError`) included, gives `(name, real)`. Any other
  error goes up, as it does from `walk_resolve` today.
- `old_regular_file(c, path, real_folder, cutoff, cwd=None)`: uses `entry_fenced`.
- `cwd` is there so a call reads `os.getcwd()` once, not 16,000 times. `None` means read it now.
- `cmd_pending`: with a map, `cwd = os.getcwd()` and `safe_resolve(c, projects, cwd)` once, before the loop; if that says
  fenced, raise `Fenced("refusing: fenced")` as `transcript_root` does. With no map, nothing changes.
  `mine`, `folders` and `documents` keep calling `transcript_place` without a parent.

### 5. Parse a transcript only when it can hold an ask

- `parse_session(lines)`: the records of the lines that are JSON, the rest skipped. `read_session` becomes
  `parse_session(path.read_text(errors="ignore").splitlines())`.
- `ASK_TOOLS = ("AskUserQuestion", "mcp__ccd_turn__wrap_up")`, read by `open_asks` in place of its two literals.
- `headless_asks(path)`: `open_asks` of a headless session, `[]` for any other. Open with `errors="ignore"`. Read one line at a
  time, parsing each, until a record has an `entrypoint`; when it is not `HEADLESS_ENTRYPOINT`, or the file ends without one,
  return `[]` and read no more. Otherwise read the rest with `f.read()`. Split each piece with `splitlines()`, as
  `read_session` does: it also splits at U+2028 and U+0085, and the records must stay the same. Then parse only the lines
  that hold one of `ASK_TOOLS` as text. When none of their records has a `tool_use` block with such a name, return `[]`.
  Else return `open_asks` of all the records.
- `cmd_pending` loops over `headless_asks(path)`. Keep `headless(records)` only if something else uses it; delete it if not,
  and move its docstring's meaning.

Give each new function a docstring of one to three lines in the file's own plain style: what it answers and why it is safe.

## Seams

- `cmd_pending`, run in the process as the VF84 tests do: catches a wrong line, a look inside a fence, a file read in full
  for nothing. Misses nothing a caller sees.
- `key_in`, `dashed_in`, `folder_fenced`: catches a shortcut that says "not fenced" too early. Misses speed.
- `key_producers`, `expanded_fence_encodings`: catches a changed table or spelling.
- `transcript_place`, `old_regular_file`: catches a check done after the look.

Do not test the new helpers directly, except `fixed_text` and `fixed_key_text`, which need one direct test each that they
are not empty for a plain fence (else the shortcut does nothing).

## Tests, in the classes that hold their neighbours, invented names only

1. `key_producers` gives the same table as a plain loop over every code point, written out in the test; and, with its cache
   cleared, calls `unicodedata.normalize` fewer than 100,000 times (red today).
2. `dashed_in` and `key_in` agree with themselves without the shortcut (patch the helper to return `()`; clear the caches on
   each side) over at least 20,000 seeded random pairs: keys and spellings from a small alphabet of `a s k f i l t - . /`,
   `ß`, `ſ`, `ﬁ`, `K` (Kelvin), `İ`, `é` composed and decomposed, `ş`; names both unrelated and built from the fence by
   `claude_code_spelling` with a random prefix and suffix, then sometimes one character changed. At least 1,000 pairs match
   and 1,000 do not. Cover `anchored` and `prefix`.
3. A folder name that shares nothing with the fence takes 0 matcher steps in `folder_fenced` (red today), and one that holds
   the fence is still fenced, for a plain fence, one with `ſ`, one with `ß` written `ss`, and one with `é` both ways.
4. `expanded_fence_encodings` on ASCII paths equals the long way (`fence_encode(path)` and the folded spelling).
5. `pending` over three passing folders calls `safe_resolve` with the transcripts folder and with no passing folder that is not a link (red today).
   A folder that is a link to a plain folder is still read, and a link into a fence is not, with nothing in the fence looked
   at. Use the guards of `test_pending_follows_a_link_whose_own_age_is_old`.
6. The transcripts folder reached through a link, with the fence given by its real path and naming one of its folders by a
   name that holds no spelling of the listed path: nothing in that folder is looked at.
7. `pending` reads only the start of an attended session: count what is parsed (patch `json.loads`) or put a line after the
   entrypoint that would be an ask. Its ask is not printed.
8. A headless session with 200 lines and no ask parses fewer than 10 (red today). One whose text only mentions
   `AskUserQuestion` prints nothing. One with an answered and an open ask prints the open one. A `wrap_up` ask that a later
   message answered prints nothing, and an unanswered one prints. A U+2028 inside a JSON string leaves the result as
   `open_asks(read_session(path))` has it.

## How to work

Two dispatches. **A:** the tests only; run them and report which fail, and why. Tests 2, 4 and 6 and part of 5, 7 and 8 hold today's behaviour,
so they pass now; where one needs a helper that does not exist yet, it fails on that. **B:** the change; do not edit the tests of A. If one looks wrong, stop and say so.

Run one test with `python3 -m unittest tests.crew_decisions_test.<Class>.<test>` or the way the file's neighbours run; run the
whole file once at the end with `python3 tests/crew_decisions_test.py` (about 70 s). It must also pass on Python 3.9
(`/usr/bin/python3`). Do not commit, and touch no other file.

## Fix-up 1 (after dispatch B; `scripts/crew_decisions.py` only)

1. **Section 3 was wrong.** `test_fence_encodings_cache_uses_expanded_home` counts the calls to `fence_encode`, and the fence
   tests stay as they are. For an ASCII path that does not start with `~`, call `fence_encode(path)` once and return it twice.
   Add one sentence to the docstring: an ASCII path has one spelling, since nothing in it folds or normalizes further.
2. **One rule for held marks.** Move `subtract` out of `key_in` to module level, just above `fixed_key_text`, with a one-line
   docstring (what is left of `marks` once `covered` is taken out, or `None` when they don't hold it). `key_in` uses it unchanged.
3. **`fixed_key_text`, easier to read.** With `subtract`, an entry covers `here = clusters[i:i + len(produced)]` when
   `len(here) == len(produced)` and every pair has the same starter and `subtract(marks, produced_marks) is not None`. No
   nested `for`/`else`.
4. **`fixed_text`, easier to read.** Put one character no path holds (`"\0"`) in place of each covered one, then split on it and
   keep the non-empty pieces, once each.

Then run the whole file on both Pythons and `tests/crew_hardening_test.py`. No test is edited.

## Fix-up 2 (after the security review and the mutation checks)

Code, `scripts/crew_decisions.py`:

1. **List the folder that was checked.** `real_parent` is resolved once, but `cmd_pending` still calls `folder.is_dir()` and
   `folder.glob("*.jsonl")` on the listed path. If the transcripts folder is a link that is pointed into a fence during the
   call, a folder there is listed. Use `real_folder.is_dir()`, and loop over `sorted(real_folder.glob("*.jsonl"))` with
   `path = folder / found.name`, so every check and read after that keeps the path as listed. With no map `real_folder` is
   `folder`, so nothing changes.

Tests, `tests/crew_decisions_test.py` (only tests this branch added may be edited):

2. A test for item 1, red first: the transcripts folder is a link; when the first folder's place is worked out (wrap
   `transcript_place`), the link is pointed at a fenced folder that holds folders of the same names. Nothing in the fence is listed or
   looked at (the `guard_fence` helper).
3. `test_matcher_shortcuts_preserve_20000_seeded_pairs`: add `"ﬀ"` and `"t\u0301"` to the alphabet (`t` with an acute accent has no
   single character), so it fails when `fixed_text` misses an overlapping run (`fff` typed `fﬀ`), and when
   `fixed_key_text` joins the letters on either side of a mark. If 20,000 seeded pairs still miss either, add the pair by hand.
4. `transcript_place` with a parent, for a folder that is gone by the time it is looked at: `(name, real)`, no error.
5. `test_pending_headless_without_asks_parses_fewer_than_ten_lines`: one of the 199 messages names `AskUserQuestion`. Most real
   transcripts do.
6. A fence written through a followed link (`"follow": ["~/p2"]` and `"fenced": ["~/p2/<name>"]`, `~/p2` a link), with
   `--projects` given by the real path: nothing in the fence is looked at. It must fail when `entry_fenced` checks the resolved
   path against `lexical_fences` in place of `fenced_forms`.
7. `test_pending_attended_session_parses_only_the_start`: also hold that the rest of the file is not read, not only not parsed
   (a file well over the read buffer, and the size `read` returned or the position reached, whichever is simpler to see).

Docstring, `expanded_fence_encodings`: the one-spelling sentence holds for a path that came through `Path`, as its one caller's
does. Say so in the same sentence.

**Accepted, no change:** a tool name written by hand with a JSON escape (`AskUser\u0051uestion`) is no longer seen. Claude Code
never writes one, and whoever can edit the transcript can leave the ask out.
