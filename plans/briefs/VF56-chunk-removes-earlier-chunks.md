# VF56: `chunk` removes its earlier chunk files, in Python and Rust

Card: VF56. Small to medium. Branch `lane-v1/VF56`, off `origin/main` `e0c8efc`.

## Why

`chunk` writes `train-01.jsonl` … `train-NN.jsonl` and `heldout-01.jsonl` … `heldout-MM.jsonl` into its out folder
and never removes older files with those names. Run it again into the same folder with fewer records (for example
after a fence is added and the corpus merged again) and an older `train-03.jsonl`, fenced text included, stays.
`bootstrap/PROMPT.md`'s labelling loop globs `chunks/*.jsonl` and sends it to the model again. VF52 tried a
Python-only clean-up and backed it out, because `builder/cli/tests/steps_parity.rs` requires the two languages to
leave the same files (its base case already runs `chunk` twice into `chunks`, sizes 4 then 300).

## The behaviour (both languages, the same)

Before writing any chunk, `chunk` removes every entry directly in the out folder whose name matches exactly
`^(train|heldout)-[0-9]+\.jsonl$` **and** which is a regular file, judged without following links (`lstat` /
`fstatat(..., AT_SYMLINK_NOFOLLOW)`). It never follows a link, never recurses, never removes a directory, a link or
any other name (`notes.jsonl`, `train-01.jsonl.bak`, `train-.jsonl`, `TRAIN-01.jsonl` all stay). An entry that
vanishes between listing and removal is skipped. Then it writes the new chunks as today. A run that writes zero
chunks of a kind still removes that kind's old files.

### Python, `scripts/crew_decisions.py` `cmd_chunk`

Today it does `os.close(private_directory(out))`. Instead keep that descriptor `fd` open (close it in a `finally`),
and before the write loop:

```python
for entry in os.scandir(fd):
    if CHUNK_NAME.fullmatch(entry.name) and entry.is_file(follow_symlinks=False):
        try:
            os.unlink(entry.name, dir_fd=fd)
        except FileNotFoundError:
            pass
```

with a module-level `CHUNK_NAME = re.compile(r"(train|heldout)-[0-9]+\.jsonl")` beside the other constants (`re` is
already imported; check). Use ASCII digits only: pass `re.ASCII`. Nothing else in `cmd_chunk` changes.

### Rust

- `builder/ingest/src/private.rs`: add
  `pub fn remove_private_files_matching_at(home: &Path, slug: &str, folder: &str, matches: impl Fn(&str) -> bool) -> Result<usize>`.
  It opens the folder with `place_directory(home, slug, Some(folder), false)` (a missing folder
  returns `Ok(0)`), lists it through the descriptor exactly as `list_private` does (`fdopendir`, `readdir`,
  `fstatat` with `AT_SYMLINK_NOFOLLOW`, regular files only, skip names that aren't UTF-8 and entries that vanish),
  and for each regular file whose name `matches` it calls `unlinkat` on the **same** directory descriptor (duplicate
  it with `libc::dup` before `fdopendir` takes ownership, or collect the names first and then unlink through a
  descriptor you still own; never re-open the folder by path). `ENOENT` on unlink is skipped. Returns how many it
  removed. Reuse `list_private`'s code by factoring its loop into a private helper that takes the descriptor and
  path, rather than copying it; keep `list_private`'s behaviour identical.
- `builder/cli/src/main.rs` `chunk`: after `private_folder(&home, &member.slug, &out_dir)?;` and before the write
  loop, call it with a matcher equal to the Python regex: `train-` or `heldout-`, then one or more ASCII digits, then
  `.jsonl`, nothing else. Put the matcher in `voice_steps::chunk` as `pub fn is_chunk_file(name: &str) -> bool` so it
  sits beside the code that names the files.

## Steps (test first)

1. **Red.**
   - `tests/` Python: in the existing chunk tests (find them: `grep -rn "chunk" tests/*.py`), or a new
     `tests/crew_chunk_stale_test.py` wired the way its neighbours are (check `scripts/ci-local.sh` picks it up),
     invented records only: run `chunk` with a small `--size` into a folder, then again with a large one, and assert
     only `train-01.jsonl` and `heldout-01.jsonl` remain. Put beside them, before the second run: `notes.jsonl`,
     `train-01.jsonl.bak`, `TRAIN-02.jsonl`, a sub-folder `train-09.jsonl/` and a symlink `heldout-07.jsonl` pointing
     at a file **outside** the folder; after the run they all still exist, the link's target is unchanged, and the
     link itself is still a link.
   - `tests/crew_steps_fixtures.py` + `builder/cli/tests/steps_parity.rs`: add a parity case `stale` (both members,
     like the others) that pre-creates in the state folder's `chunks` folder the same extra entries as above (except
     the outside link, which may point at a file in the scratch home) plus an old `train-05.jsonl` and
     `heldout-03.jsonl`, then runs `chunk` once with a size that writes fewer chunks. Add `"stale"` to the case list
     in `every_step_matches_the_python`. Both languages must leave the same files.
   - `builder/ingest/src/private.rs` unit tests (its `#[cfg(test)]` module): the new function removes only matching
     regular files, leaves a matching symlink and a matching directory, returns the count, and returns `Ok(0)` for a
     missing folder.
   - Run them and write down which fail and on which assertion:
     `python3 -m unittest <the python test module>`,
     `cargo test --locked --jobs 2 -p voice-ingest --lib private -- --test-threads=2`,
     `cargo test --locked --jobs 2 -p voice-cli --test steps_parity -- --test-threads=2`.
2. **Green.** The changes above, nothing more.
3. **Mutation checks** (`cp` a backup, edit, run, restore with `cp`, confirm with `cmp`; never `git checkout --`):
   (a) Python: drop `follow_symlinks=False`; (b) Rust: drop the regular-file test; (c) either language: remove the
   clean-up call. Each must turn a test red. Report each.
4. **Checks**, all green: `cargo fmt --check`; the three test commands above;
   `cargo clippy --all-targets --locked --jobs 2 -- -D warnings`; `python3 -m unittest` for every Python test module
   you touched.

## Rules

- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md`.
- Python 3.9+, standard library only. Every new `unsafe` block gets a `// SAFETY:` line like its neighbours.
- The repo is public: invented records and names only. `AGENTS.md` holds.
- Do not edit `voice-core`, `builder/ui`, `.ai/**`, `bootstrap/` or any other brief. Do not run
  `scripts/ci-local.sh`.
- Commit nothing; leave the changes in the working tree. Summarise: files changed, the red result per test, the
  mutation results and the green runs. If a socket or sandbox limit stops a test, say which.
