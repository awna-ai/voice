# VF81: a change to a file the screens read runs the screens' checks

Repo: this worktree (voice). Files you may change: `tests/ci_local_test.sh` and `scripts/ci-local.sh` only. Follow
`AGENTS.md` and the TDD skill at `~/.codex/skills/tdd-skill/SKILL.md`. Do not commit; leave the changes in the tree.

## The gap

`builder/ui/src/screens/roles/words.test.ts` reads `builder/api/src/roles.rs` (`join(source, '../../api/src/roles.rs')`,
where `source` is `builder/ui/src`, exported by `src/test-support.ts`). `map_path` in `scripts/ci-local.sh` sends that
Rust file to `voice-api` only, so `--tier touched` skips the screens' test. The drift guard at the end of
`tests/ci_local_test.sh` (the `python3 -I - "$repo" <<'PY'` block and the loop after it) finds such reads in Rust, Python
and shell, but not in the screens' TypeScript.

## Step 1, the finder (`tests/ci_local_test.sh`)

In the Python block, add a fourth kind of read, `screens`. The reader is the source's path relative to `builder/ui`.

- Scan `builder/ui/*.ts` and every `.ts` and `.vue` under `builder/ui/src` (never `node_modules`), sorted.
- Three rules. In each, cut a target at its first `${` before resolving it.
  1. `join(source, 'a', 'b', …)` or `resolve(source, …)`: the literals after `source`, joined with `/`, resolve from
     `builder/ui/src`. Quotes may be `'`, `"` or a backtick; whitespace and newlines may stand between arguments. The
     target must exist.
  2. Any string literal starting `../` that holds a word character: resolve it from the source's own folder. Outside
     `builder/ui`, it must exist.
  3. The same literals, from `builder/ui/src` and from `builder/ui` (where the tests run): a read only when the result is
     an existing **file** outside `builder/ui`; otherwise ignore it.
- Use the existing `add` for rules 1 and 2, and for rule 3 once the file is known to exist. In `add`, a target inside the
  reader's own part is no read: today that is the crate for `rust`; make it `builder/ui` for `screens`. An own-part target
  of rule 1 must still exist, so check existence for it (`join(source, 'gone.ts')` is unresolved); rule 2's own-part
  targets are module names without extensions, so they are ignored unchecked.
- "Must exist" means the existing `unresolved` set, which already fails the guard. Add nothing to `ALLOWED_UNRESOLVED`.

In the loop after the block, add the `screens` case: the listing must hold the exact step `pnpm -C builder/ui test`
(the test puts a stub `pnpm` on the path, so no skip is needed), else
`fail "cross-crate read lost the screens: $path ($reader)"`. Count it, print `screens=$screens_count` in the summary line,
and fail when the count is 0 with `fail 'drift guard: found no read by the screens (their reads moved, or the finder broke)'`.

## Step 2, the map (`scripts/ci-local.sh`)

First run `bash tests/ci_local_test.sh` with the map unchanged: it must fail with
`cross-crate read lost the screens: builder/api/src/roles.rs (src/screens/roles/words.test.ts)`. Then add to `map_path`,
just above the `builder/core/src/deny.rs` line, in the style of its neighbours:

```bash
    # The screens' role words test holds its taste-notes sentence to this file's.
    builder/api/src/roles.rs) pick voice-api; screens=true ;;
```

If the finder names any other unmapped file, stop and report it; do not map it.

## Done

`bash tests/ci_local_test.sh` passes, `shellcheck scripts/ci-local.sh tests/ci_local_test.sh` is clean, and both work under
Bash 3.2. The test makes a git worktree; if your sandbox refuses that, say so and leave the runs to Claude. Change nothing
else: no refactor, no new file, no reworded comment. Report the exact red and green lines you saw.
