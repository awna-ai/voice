# VF36: a fenced or follow path starting with two slashes is refused

Lane V, runner V1, 2026-12-06, card `CZf2Szeh`. Found by the security review of VF31 fix-up 6 (medium, older than
VF31); the spec is the card's description. Written by Claude for Codex; Codex is at her usage limit until 2026-12-10
(the lane's resume line), so Claude implements it at the same bar.

Read first: `AGENTS.md`, then `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md` and
`~/.codex/skills/security-and-hardening/SKILL.md`. Public repo: invented paths only, no real person, no fixed paths.

## Why

Python's `pathlib` and `os.path.abspath` keep exactly two leading slashes as the path's anchor (POSIX lets a system
give `//` its own meaning; three or more count as one). So a fence written `//tmp/box` never equals the `/tmp/box`
that `under`, `matches_fence` and the encoded spellings compare against, and a `//` typo in `fenced` loads and
fences nothing. `fenced: ["//"]` loads too. The map's shape check (`check_compartments`' `path`) only asks for a
leading `/` or `~/`.

## The decisions (settled at pickup; do not reopen)

1. `refuse_fence_links` in `scripts/crew_decisions.py` refuses a `follow` or `fenced` value whose absolute form
   (`os.path.abspath(absolute_path(value, cwd))`, as the lines after it already compute) has an anchor other than
   `/`. The check runs right after each value's `..` check and before `mac_alias`, so nothing is probed first.
2. The sentence, for `<kind>` `follow` or `fenced`:
   `compartments: the <kind> folder <shown(value)> starts with "//", which is not the same folder as one "/"; write
   it with one "/" at the start`.
3. `~//x` is not refused: `absolute_path` already strips the slashes after `~/`. `///x` is not refused: its anchor
   is `/`, and it is the same folder as `/x`.
4. Scope: `fenced` and `follow` only, as the card says. Compartment folders and `hub.paths` are not fences.

## Tests (red first)

In `tests/crew_decisions_test.py`, beside `test_follow_validation_before_any_probe`: a test that loads a map with
`fenced` `["//"]`, `["//tmp/vf36-box"]` and `follow` `["//tmp/vf36-link"]`, expects each sentence exactly, and
asserts `os.lstat` was never called; and a control that `fenced: ["///tmp/vf36-box"]` loads.

## Verify

`python3 -m unittest tests.crew_decisions_test`, then the lane's full gate at the land. Verifier: yes.
