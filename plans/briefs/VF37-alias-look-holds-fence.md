# VF37 — a folder that holds a fence is refused by every spelling, not only the plain one

> Built Claude-direct: Codex's tool host timed out three times with nothing written. One departure from this
> brief: the tests spell the two-slash look `"/" + str(root)`, not `"//" + str(root)`. `str(root)` already starts
> with "/", and Python folds three or more leading slashes to one, so `"//" + str(root)` was the plain spelling and
> passed before the fix.

## The bug

`overlaps_fenced(m, root)` in `scripts/crew_decisions.py` answers "does this look overlap a fence?" for
`documents --dir`, `folder_root`, `folder_files` and the other `refuse_fenced_root` callers. It has two halves:

1. the look is **inside** a fence: `safe_resolve(...)[1]`, which uses `matches_fence`. That half already
   matches every spelling (the folded and encoded comparisons catch `/System/Volumes/Data<fence>/x` and
   `//<fence>/x`; existing tests cover it).
2. a fence is **inside** the look: `under(fenced, form)` over the look's lexical and resolved forms. This half
   compares path parts only, so it misses two spellings of the same folder:
   - `/System/Volumes/Data<E>/docs`: on a Mac the data volume is a second name for every folder on it
     (`/Users/x` is also `/System/Volumes/Data/Users/x`). It is a mount, not a link, so `walk_resolve` never
     turns it back into `/Users/...`. The same gap lets `/System`, `/System/Volumes` and
     `/System/Volumes/Data` through, and the documents walk then descends into the fence (the walk does no
     per-file fence check).
   - `//<E>/docs`: Python keeps exactly two leading slashes as the anchor (`Path("//a").parts == ("//", "a")`),
     so its parts never equal `("/", "a")`, but macOS and Linux open it as `/a`.

   Example: fence `<E>/docs/private`; `documents --dir <E>/docs` is refused, while
   `--dir /System/Volumes/Data<E>/docs` and `--dir //<E>/docs` exit 0 and print the fenced file's text.
   (`/.nofollow<E>/docs` is VF38's: a look whose first folder starts with a dot is refused in `walk_resolve`.
   Do not touch that.)

## The fix (exactly this)

In `scripts/crew_decisions.py`, directly above `def overlaps_fenced`, add two helpers:

```python
def look_spellings(path):
    """path, and path with a leading "//" written as one "/": Python keeps "//" as its own anchor, but the Mac
    and Linux open //a as /a."""
    if path.anchor == "//":
        return path, Path("/").joinpath(*path.parts[1:])
    return (path,)


def fence_spellings(fence):
    """fence, and its /System/Volumes/Data spelling: on a Mac the data volume is a second name for every folder
    on it, and it is a mount, not a link, so no resolve turns it back."""
    if under(fence, DATA_VOLUME):
        return (fence,)
    return fence, DATA_VOLUME.joinpath(*fence.parts[1:])
```

and change only the last statement of `overlaps_fenced` to:

```python
    forms = [spelling for form in path_forms(root, os.getcwd(), c) for spelling in look_spellings(form)]
    return any(under(spelling, form) for fenced in fenced_forms(c, os.getcwd())
               for spelling in fence_spellings(fenced) for form in forms)
```

Nothing else changes: not `matches_fence`, `walk_resolve`, `safe_resolve`, `mac_alias`, `refuse_fenced_root`,
any error text, or any other caller. `DATA_VOLUME` already exists (defined above `mac_alias`).

## Tests first (red, then green), in `tests/crew_decisions_test.py`

Put both tests in `class Compartments`, directly after `test_fenced_document_roots`, using the same harness
(`self.h`, `self.config`, `self.member`, `self.c`, `self.h.crew(...)`). Invented folder and file names only;
no real person, no fixed path.

1. `test_alias_spelled_look_holding_a_fence_is_refused` (CLI):
   - `root = self.h.root / "docs"`; make `root / "private"` and write `root / "private" / "note.txt"` with the
     text `"plum harbor lantern"`; also write `root / "open.txt"` with `"open words"`.
   - `self.config["fenced"] = [str(root / "private")]`; `self.h.write("compartments.json", self.config)`.
   - Looks: `"//" + str(root)` (always), and on a Mac `"/System/Volumes/Data" + str(root.resolve())` only when
     `os.path.samefile` says it is the same folder as `root` (catch `OSError` as "not the same"); off that,
     run a `subTest` that skips that look rather than the whole test.
   - For each look, in a `subTest`: run `documents --dir <look> --out-dir out-<n>` (a fresh out dir each time);
     assert `returncode != 0`, `"fenced"` in stderr, and that no file under `self.h.root / f"out-{n}"` (if it
     exists) contains `"plum harbor lantern"`.
   - Red today: both looks exit 0 and the out dir holds the fenced text.

2. `test_overlaps_fenced_sees_every_spelling_of_a_holding_folder` (unit, fast, no walk):
   - Same folders and fence as above; `m = self.c.load_member(self.c.read_member(self.member))`.
   - `assertTrue(self.c.overlaps_fenced(m, Path(p)))` for each of: `"//" + str(root)`, `"//"`,
     `"/System/Volumes/Data" + str(root.resolve())`, `"/System/Volumes/Data"`, `"/System/Volumes"`,
     `"/System"`. These are lexical; none needs the folder to exist under that spelling, so no skip.
   - `assertFalse(...)` for a sibling that holds no fence, in all three spellings: make `root / "public"`, then
     `str(root / "public")`, `"//" + str(root / "public")`,
     `"/System/Volumes/Data" + str((root / "public").resolve())`.
   - Red today on all six `assertTrue` cases; the `assertFalse` cases pass before and after, and pin that the
     fix does not over-refuse.

If `load_member` refuses the harness's default fence (a link; VF38's notes say the class's default `~/secret` is
refused by `load()`), set `self.config["fenced"]` as above before loading, which replaces it.

## Commands

- The two new tests: `python3 tests/crew_decisions_test.py Compartments.test_alias_spelled_look_holding_a_fence_is_refused Compartments.test_overlaps_fenced_sees_every_spelling_of_a_holding_folder`
- The whole file: `python3 tests/crew_decisions_test.py` (several minutes).
- Run the tests red first (before changing `crew_decisions.py`), confirm they fail on their assertions, then
  make the change and run them green, then the whole file.

## Rules

- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/security-and-hardening/SKILL.md`.
- Public repo (`AGENTS.md`): invented names only, no real person, no fixed path.
- Do not commit; leave the changes in the working tree. Do not touch any other file.
