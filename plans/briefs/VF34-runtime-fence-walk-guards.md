# VF34: the runtime fence walk re-checks links (brief)

You are Codex, working in this worktree only. Read `AGENTS.md` first and obey it: no real person, no fixed
paths, invented folders only in tests. Skills to follow: `~/.codex/skills/tdd-skill/SKILL.md` (red first) and
`~/.codex/skills/security-and-hardening/SKILL.md`. Do not commit, push or touch any file not named below.

## The bug

`scripts/crew_decisions.py` checks every fenced folder's path when a member loads (`refuse_fence_links`): its
walk gets the other fences as guards and refuses a link that is not in a `follow` folder. Later, `fenced_forms`
walks each fence's parent again with `walk_resolve(raw.parent, ())`: no guards and no follow rule. So a folder
swapped for a link after the load is followed, and the walk can `lstat` inside another fence.

Invented example: `fenced: ["~/vd", "~/hop/x/f"]`, with `~/hop/x` and `~/vd/x/deeper` real folders. It loads.
Then `~/hop` is replaced by a link to `~/vd`. `fenced_forms` now `lstat`s `~/vd/x` (inside the fence `~/vd`)
and returns `~/vd/x/f`.

## The decision (made; do not choose another)

Give the runtime walk the same guards and the same follow rule the load-time walk uses, and fail closed.

1. **Extract the follow rule** from `refuse_fence_links` into a new module-level function placed just above
   `refuse_fence_links`:

   ```python
   def follow_rule(c, home, home_resolved, home_path):
       """The follow folders' spellings, and whether a link at a path may be followed."""
   ```

   It builds `follow_forms` (dict path -> value) and `home_parts` exactly as `refuse_fence_links` does today
   (the loop over `c.get("follow", [])` using `Path.cwd()`, `under_follow(path, home)`, the
   `home_resolved.joinpath(...)` spelling, and the NFC `home_parts` set), and returns
   `(follow_forms, allowed)`, where `allowed(candidate)` returns True when the candidate's NFC parts are in
   `home_parts` or `any(under_follow(candidate, folder) for folder in follow_forms)`, else False.
   `refuse_fence_links` then calls `follow_forms, allowed = follow_rule(c, home, home_resolved, home_path)` and
   its `may_follow` becomes:

   ```python
   def may_follow(candidate):
       if allowed(candidate):
           if not (len(candidate.parts) < len(home.parts) and under(home, candidate)):
               linked[i] = True
           return True
       return False
   ```

   Its behaviour must not change at all; every existing test stays green unchanged.

2. **Rewrite `fenced_forms(c, cwd)`** (keep its name, signature, the `_fenced_roots` cache on a
   `CompartmentMap`, and its return type `FenceRoots`). Inside the `if cached is None:` branch compute the forms
   with a new helper `runtime_fence_forms(c, cwd)` that returns a list of paths:

   ```python
   def runtime_fence_forms(c, cwd):
       """Each fence's lexical path and its resolved path, walked as refuse_fence_links walks them.

       A link that would lead into another fence, or that no follow folder allows, fences the root
       instead: the walk fails closed, because the map was checked at load and has changed since."""
       values = c["fenced"]
       raws = [absolute_path(value, cwd) for value in values]
       lexical = [Path(os.path.abspath(raw)) for raw in raws]
       if not lexical:
           return []
       closed = [*lexical, Path(raws[0].anchor)]
       home_path = []
       home = Path(os.path.abspath(Path.home()))
       home_resolved, home_blocked = walk_resolve(home, FenceRoots(lexical), looked=home_path)
       if home_blocked:
           return closed
       _, allowed = follow_rule(c, home, home_resolved, home_path)
       resolved = {}
       for i in sorted(range(len(values)), key=lambda i: len(lexical[i].parts)):
           guards = FenceRoots([path for j, path in enumerate(lexical) if j != i] + list(resolved.values()))
           try:
               # Resolve only the parent: never lstat the fence folder itself.
               parent, blocked = walk_resolve(raws[i].parent, guards, may_follow=allowed)
           except UnfollowedLink:
               blocked = True
           resolved[i] = Path(raws[i].anchor) if blocked else parent / raws[i].name
       forms = []
       for i in range(len(values)):
           forms.extend((lexical[i], resolved[i]))
       return forms
   ```

   - `OSError` and `ValueError` from `walk_resolve` propagate exactly as they do today (no new catch).
   - `fenced_forms` keeps everything else: `cached = FenceRoots(runtime_fence_forms(c, cwd))`, then the cache.
   - The output order stays as today: for each fence in `c["fenced"]` order, its lexical form then its
     resolved form.

3. **Tests, red first**, in `tests/crew_decisions_test.py`, class `FenceLinks` (use its `setUp`, `self.home`,
   `self.config`, `self.load()`, `self.c`). Add them right after `test_follow_link_does_not_grant_its_target`.
   Write both, run them, and see them fail on today's code before changing `crew_decisions.py`:

   - `test_runtime_walk_link_made_after_load_never_looks_inside_another_fence`: make `~/hop/x` and
     `~/vd/x/deeper` real folders; `self.config["fenced"] = ["~/vd", "~/hop/x/f"]`; `m = self.load()`. Then
     `shutil.rmtree(self.home / "hop")` and `(self.home / "hop").symlink_to(self.home / "vd",
     target_is_directory=True)`. With `os.lstat` wrapped (`patch.object(os, "lstat", wraps=os.lstat)`), call
     `roots = self.c.fenced_forms(m.compartments, "/")`. Assert no `lstat` call's path is under the fence `~/vd`
     in either spelling (`self.home / "vd"` and `self.home.resolve() / "vd"`, using `self.c.under`), and assert
     `Path("/") in roots` (it failed closed). If `m.compartments` already carries a `_fenced_roots` cache after
     the load, delete that attribute before the call and say so in a comment.
   - `test_runtime_walk_refuses_a_link_no_follow_folder_allows`: make `~/a/f` and `~/elsewhere/f` real folders;
     `self.config["fenced"] = ["~/a/f"]`; `m = self.load()`. Then `shutil.rmtree(self.home / "a")` and
     `(self.home / "a").symlink_to(self.home / "elsewhere", target_is_directory=True)`. With `os.readlink`
     wrapped, call `roots = self.c.fenced_forms(m.compartments, "/")`. Assert `Path("/") in roots`, and that
     `readlink` was never called on `self.home / "a"` or `self.home.resolve() / "a"` (the follow rule refuses
     before `readlink`).
   - `test_runtime_walk_follows_a_followed_link`: the positive control. `~/projects` real, `~/wiki/f` real,
     `~/projects/shared` a link to `~/wiki`, `self.config["follow"] = ["~/projects"]`,
     `self.config["fenced"] = ["~/projects/shared/f"]`, `m = self.load()`. Assert
     `self.home.resolve() / "wiki/f" in self.c.fenced_forms(m.compartments, "/")` and `Path("/")` is not in it.

   Use only invented folder names like these. Use `self.load()` the way the neighbouring tests do.

## Verify, and report

Run, from the worktree root, and report each command's last lines and exit code:

```
python3 -m unittest tests.crew_decisions_test.FenceLinks -q
python3 -m unittest tests.crew_decisions_test -q
```

(If `tests` is not importable as a package, run `python3 tests/crew_decisions_test.py FenceLinks` and
`python3 tests/crew_decisions_test.py` instead.) Also report the red run of the three new tests before the fix
(which failed, and how). Leave the changes uncommitted. Do not edit any other file.

## Fix-up 2 (2026-12-26): one test on `main` uses a map that can never load

`Compartments.test_real_path_stored_spelling_matches_a_link_parent_fence` in `tests/crew_decisions_test.py` came to
`main` after this change was built. It fences `~/work/other`, where `~/work` is a link, with no `follow`, and asks for
the record's compartment from `check_compartments(...)` alone. `load_member` always calls `refuse_fence_links` next, and
that refuses this map (the link is in no `follow` folder), so no assistant can ever run with it. The runtime walk now
answers as the load would: it fails closed, and the `~/work/other` case reads `fenced`. The walk is right and the test
is wrong. Do not change `scripts/crew_decisions.py`.

Change only that test:

1. Set `follow` to `["~"]` beside the fence, as the test right after it does.
2. Pass the map through `self.c.refuse_fence_links(...)`, as a load does, before `record_compartment`, so the test can
   never again use a map that cannot load. Keep both expected answers (`work`, `fenced`) as they are.
3. After the loop's two cases, add one more assertion block: the same map with no `follow` (`self.config.pop("follow")`,
   fence `~/work/other`) makes `refuse_fence_links` raise `self.c.CompartmentConfigError`, and `record_compartment` on
   that same map answers `fenced`: the runtime walk refuses what the load refuses.

Run `python3 tests/crew_decisions_test.py Compartments FenceLinks` and report its last lines and exit code. Leave the
change uncommitted. Touch no other file.
