# VF69: a followed link whose target starts with exactly two slashes resolves like one slash

Lane V, runner V9 (Teo), 2026-12-16, card `UazdSXfw`. Found by VF37's security review (medium; the same on main
before VF37); the spec is the card's description and the `VF69` entry in lane V's spec file. Written by Claude for
Codex.

Read first: `AGENTS.md`, then `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md` and
`~/.codex/skills/security-and-hardening/SKILL.md`. Public repo: invented paths only, no real person, no fixed paths.

## Why

`walk_resolve` in `scripts/crew_decisions.py` follows an absolute link target with `prefix = Path(target.anchor)`.
`pathlib` keeps exactly two leading slashes as their own anchor (`Path("//a/b").anchor == "//"`), while macOS and
Linux both resolve `//a/b` as `/a/b` (`os.path.samefile("//tmp", "/tmp")` is `True` on Teo). So a fence written
through a link in a `follow` folder whose target is `//<path>` resolves to a `//`-anchored form. `matches_fence` and
`under` compare parts, `("//", …)` never equals `("/", …)`, and no look at the real folder matches the fence.
With a target `//System/Volumes/Data<path>`, `mac_alias` (which asks `under(path, /System/Volumes/Data)`) returns
`None`, so the Data-volume refusal is skipped as well. VF36 already refuses a `//` written in `fenced` or `follow`
itself; this card covers the `//` that arrives through a link.

## The decisions (settled at pickup; do not reopen)

1. **One change, in `walk_resolve`.** When a link target is absolute and its anchor is exactly `"//"`, the walk
   continues from `Path("/")` instead of `Path("//")`. Any other anchor is kept as today. Write it as a one-line
   choice of the prefix inside the existing `if target.is_absolute():` branch, with a short comment saying why
   (pathlib keeps `//` as its own anchor; the system reads it as `/`). Do not change anything else in the function.
2. **No new refusal.** Every fence form comes out of `walk_resolve` (`refuse_fence_links`, `fenced_forms`,
   `safe_resolve`), and the walk's own start is already refused when it is `//` (VF36). After decision 1, no
   resolved fence can carry a `//` anchor, so the card's suggested `refuse_two_slashes` on each resolved fence would
   be unreachable: do not add it. `mac_alias` already runs on each resolved fence (`refuse_fence_links`, after
   `resolved[i] = …`); decision 1 is what makes it see `/System/Volumes/Data`. Do not add a second call.
3. **Scope:** `scripts/crew_decisions.py` and `tests/crew_decisions_test.py` only. No change to messages, to VF36's
   refusal, to `fenced_forms`, `matches_fence`, `under` or `mac_alias`.

## Tests (red first)

In `tests/crew_decisions_test.py`, class `FenceLinks`, after `test_fence_through_link_into_lower_case_data_volume_refused`.
Use invented folder names only (`x`, `real`, `private`, `notes.md`).

1. `test_two_slash_link_target_in_follow_folder_still_fences` (runs everywhere):
   - `real = self.home.resolve() / "x/real"`; `(real / "private").mkdir(parents=True)`;
     `(self.home / "x/L").symlink_to("//" + str(real), target_is_directory=True)`.
   - `self.config["follow"] = ["~/x"]`; `self.config["fenced"] = ["~/x/L/private"]`.
   - `member = self.load()` must succeed; `c = member.compartments`.
   - For each of `real / "private/notes.md"`, `real / "private"` and `self.home / "x/L/private/notes.md"` (a
     `subTest` each): `self.assertIs(self.c.safe_resolve(c, path, os.getcwd())[1], True)`.
   - `resolved, _ = self.c.walk_resolve(self.home / "x/L/private", ())`; assert `resolved.anchor == "/"` and
     `resolved == real / "private"`.
2. `test_fence_through_two_slash_link_into_data_volume_refused` (macOS only, through the existing helpers):
   - `outside = self.data_volume_folder()` (it skips off a Mac); then replace the link exactly as
     `test_fence_through_link_into_lower_case_data_volume_refused` does: `(outside / "L").unlink()` and
     `(outside / "L").symlink_to("//System/Volumes/Data" + str(outside.resolve() / "real"), target_is_directory=True)`.
   - `self.config["follow"] = [str(outside.resolve())]`; `self.config["fenced"] = [str(outside / "L/a/f")]`.
   - Expect `CompartmentConfigError`, not `FenceLinkError`, with exactly the sentence
     `test_fence_through_link_into_data_volume_refused` expects (`… is reached through a link into
     /System/Volumes/Data, a second name the Mac uses for other folders; Voice can only fence a folder it can name
     without /System/Volumes/Data, so move the folder into your home folder or fence the folder the link stands in
     for`).

Run them before the fix and confirm both fail on their assertions (test 1 on `safe_resolve` returning `False` or the
anchor `//`; test 2 because `load()` raises nothing), then make the fix and confirm they pass.

## Verify

`python3 -m unittest tests.crew_decisions_test.FenceLinks`, then the whole `python3 -m unittest
tests.crew_decisions_test`. The lane's full `bash scripts/ci-local.sh` runs at the land. Verifier: yes.

## Commits

Do not commit. Leave the change in the working tree; Claude reviews, commits and records it.
