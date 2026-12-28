# VF96: green and main are kept where no branch can write them

Card: https://trello.com/c/ELb5xckB. Branch `lane-v9/vf96`, off `main` `73b3d833`. Read `AGENTS.md` first. This is a
public repo: invented fixtures only. Work test-first, by the tdd, code-quality and security-and-hardening skills.

## The bug

`scripts/voice-update.sh` fetches origin's `refs/green/main` into `refs/remotes/origin/green-main`, and `main` into
`refs/remotes/origin/main`. Every ordinary `git fetch origin` writes origin's branches to that same folder:

1. A branch named `green-main` replaces green there. The updater's own fetch puts it back, but another session's fetch in
   the middle of a run changes it again, and the script reads the ref more than once.
2. `Green-main`, on a disk that ignores case, once the clone's refs are packed: git leaves a file that reads as
   `green-main`, and the updater's fetch exits 0 without repairing it while green has not moved.
3. `Main`, the same way, replaces the copy of `main` that the "green is on main" check reads. (Found at pickup.)

## The change

- Fetch green to `refs/voice-updater/green/main` and main to `refs/voice-updater/main`, in the one fetch, with
  `-c core.logAllRefUpdates=always`: git keeps no reflog for a ref out there unless told to, and Flightdeck's
  trailing-updater row is to date itself from green's.
- Green's source is the pattern `refs/green/main*`, which matches full names only. A plain `refs/green/main` would take a
  branch or tag of that name while origin has no green; a wider `refs/green/*` would take `refs/green/Main` on a disk that
  ignores case. `--no-tags --no-prune --refmap=`, so nothing but green and main moves, and a clash elsewhere can't fail the fetch.
- Read each ref once, right after the fetch, with `git show-ref --verify --hash`, and use those two commits for the rest of
  the run. `rev-parse` would read a tag of the ref's full name when the ref is missing.
- A failed fetch still uses the last fetched green. With no green, or no main, the run logs `no green commit fetched yet;
  nothing to update` and exits 0, as now.

## Tests, in `tests/voice_update_test.sh`

- `branch_twins`: for each of the three names, with the clone's refs packed, an ordinary fetch before the run and another
  right after the updater's own, a branch at an older commit of `main` never changes what is built. Origin's branch is
  written into its `packed-refs`, since a Mac's disk refuses `Main` beside `main` and GitHub does not.
- `green_reflog`: two moves of green leave two reflog entries. `green_tag`: a tag of the ref's full name is not green.
- `green_lookalike`: with no green on origin, a branch or tag named `refs/green/main` there is not green, and a clashing
  tag does not fail the fetch. `green_kept`: `refs/green/Main` is not green, and a green deleted on origin stays here.

## Not in this card

Flightdeck's `desktop/core/src/updater_skew.rs` reads Voice's green at the old name. Its own card moves it, after this ships.

The LaunchAgent starts the main checkout's copy of the script, which nothing updates, so a Mac is covered only once its
checkout holds this change. VF97 makes that automatic.
