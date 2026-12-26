# VF89: a file opened by a fixed name inside a checked folder is checked too

## The bug

`scripts/crew_decisions.py` checks the folders and files a person names against the fences
(`refuse_fenced_path`, in `run_main` over `PATH_ARGUMENTS`, and over `m.state_dir`). Some commands then open a
file inside a checked folder by a name the code chose. When that file is a link into a fence, nothing checks it.
Reproduced on `main` `05df5c74` with invented files (a link into a fenced folder, then the command):

| Command | File opened | What happened |
| --- | --- | --- |
| `claudeai inspect\|titles\|mine --export <folder>` | `<folder>/conversations.json` | read; titles write the fenced title to `--out` |
| `record` (no `--log`) | `<state>/live.jsonl` | the fenced file's lines are copied into the state folder |
| `sources mark` | `<state>/sources/<name>-review.tsv` | the fenced file's rows are copied into the state folder |
| `sources review`, `documents --sources` | the same review file | read |
| `similar` (no `--corpus`) | `<state>/decisions.jsonl` | read |
| `pending` (no `--seen`) | `<state>/autonomous/seen.json` | read |
| `sources mine`, a live source | every `<state>/decisions-*.jsonl` | read |
| `privacy-check --dir <folder>` | `<folder>/member.json` | read |
| `privacy-check --dir <folder>` | the walk of the folder | a fence *inside* the folder is walked, and a fenced file's name is printed |

## The fix (exactly this, in `scripts/crew_decisions.py`)

Use the two checks that exist. Add no new helper and no new error text.

1. `export_files`: in the `path.is_dir()` branch, first `conversations = path / "conversations.json"`, then
   `refuse_fenced_path(m, conversations)`, then list the names and read `conversations`. One comment line says why:
   the folder's own check does not see a link on a file inside it.
2. `cmd_similar`: put `args.corpus or m.state("decisions.jsonl")` in a local, `refuse_fenced_path` it, read it.
3. `cmd_record`: `refuse_fenced_path(m, log)` directly after `log` is set.
4. `cmd_pending`: `refuse_fenced_path(m, seen_path)` directly after `seen_path` is set.
5. `review_file`: build the path, `refuse_fenced_path(m, path)`, return it. Its three callers do not change.
6. `history_questions`: `refuse_fenced_path(m, path)` for each path it reads, after the `decisions-live.jsonl` skip.
7. `cmd_privacy_check`: `refuse_fenced_root(m, folder)` before `privacy_files(folder)`, and
   `refuse_fenced_path(m, member)` before `member.is_file()`.

`refuse_fenced_path` does nothing for a member with no `compartments`, so nothing changes for them. A link whose
target is outside every fence still works.

Do not touch: the zip and single-file branches of `export_files`, `PATH_ARGUMENTS`, `private_write`, `mine_live`,
the facet functions (they refuse links themselves), `read_member`, any Rust, any other file.

## Tests, in `tests/crew_decisions_test.py`, `class Compartments`

After `test_alias_spelled_look_holding_a_fence_is_refused`. Through the CLI (`self.h.crew`), invented names and
text only, one `subTest` per command. `MARKER = "plum harbor lantern"`.

- **`test_fixed_name_file_linked_into_a_fence_is_refused`**: for every row of the table but the last, a fenced
  folder `self.h.root / "private"` holds a *valid* file of that kind whose content includes the marker, and the
  fixed name is a symlink to it. Expect exit code 4, stderr exactly `crew_decisions: refusing: fenced\n`, the
  marker in neither stdout nor stderr, the link still a link, and the marker in no regular file under
  `self.h.root` outside `private` (so nothing was copied out).
- **`test_fixed_name_file_linked_outside_a_fence_is_read`**: the same commands with the same files, linked from a
  folder that is not fenced: exit code 0 each (`privacy-check` may use a minimal clean member folder). It proves
  the first test's files are valid, so its refusals come from the fence alone.
- **`test_privacy_check_refuses_a_folder_holding_a_fence`**: a folder with `member.json` and a fenced subfolder
  holding a text file the filters match. Expect a non-zero exit, `overlaps fenced paths` in stderr, and the
  fenced file's name in neither stream.

## Fix-up 1 (after the security review and the Verifier)

What they found, all in the same two commands, and all of it on `main` before this slice except the order in 1:

1. `privacy-check` looked at a linked `member.json`'s target (a stat, inside the fence) before its check ran.
2. In a git clone, `git ls-files` still lists `notes/diary.md` after `notes` was replaced by a link into a fence.
   The file was read, and its name and line printed.
3. Any other link in the folder had its target looked at before it was skipped.
4. A `.git` that links into a fence made git read that repo's index.
5. `claudeai --export <folder>` looked at the target of every other link in the folder, only to count files.

In `scripts/crew_decisions.py`:

- `privacy_files(folder)` becomes `privacy_files(m, folder)`. After the list is built, `refuse_fenced_path(m, path)`
  for every path in it; then return the regular files, asking `is_symlink()` before `is_file()`.
- `cmd_privacy_check`: directly after `refuse_fenced_root(m, folder)`, set `member` and `refuse_fenced_path` both
  `folder / ".git"` and `member`; only then call `privacy_files(m, folder)`. One comment: git opens `.git` itself.
- `export_files`: the listing asks `not p.is_symlink()` before `p.is_file()`, so a link is not counted.

Accepted, not changed: a fence whose own name is the state folder's plus `-live`, `-autonomous` or `-decisions` (or
an export folder's plus `-conversations`) now refuses those default files too, because the matcher compares dashed
names and fails closed, as it already did for an explicit `--log`; the same for a `privacy-check` folder and a fence
beside it named `<folder>-<a name inside it>`; a folder with a link that loops, which `privacy-check` now refuses. In
`privacy-check`, git still finds a fenced repo by a route other than the folder's own `.git`: a `.git` file, a parent
folder's `.git`, or an `index` inside a real `.git` that links into the fence. Nothing fenced is printed. On Python 3.9 and 3.10
`rglob` itself looks at what a link points to, before the refusal.

The export's `files:` count no longer includes links, for any member.

### Tests, beside the first three

- **`test_fixed_name_file_linked_into_a_fence_is_never_opened`** (`@unittest.skipUnless(sandbox_usable(), …)` as its
  neighbours): the same cases as `..._is_refused`, each through `tripwire_crew(self.h, argv[0], [private],
  *argv[1:], allow_root_metadata=True)`. Exit 4 for each: a kill means the file was looked at before the check.
- **`test_privacy_check_refuses_links_into_a_fence`**, one `subTest` each, a fresh crew folder with a valid
  `member.json`, the fence outside the folder: (a) a git clone where the tracked folder `notes`, holding
  `hidden-lantern.txt`, was replaced by a link to a fenced folder that holds a file of that name which the filters
  match; (b) a plain folder with a link to one fenced file; (c) a folder whose `.git` links to a fenced repo. Exit 4,
  stderr exactly `crew_decisions: refusing: fenced\n`, `hidden-lantern` in neither stream.
- **`test_export_listing_does_not_follow_links`** (needs `sandbox_usable()`): a plain valid `conversations.json` beside a
  `users.json` that links into the fence; `claudeai inspect` through `tripwire_crew` exits 0 and prints `files: 1`.
