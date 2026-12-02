# VF58b fix-up 2: read a map path by its parts, as Python does

Card: VF58b (`ERKnMbAc`). Branch `lane-v1/VF58b`. From the repeat Verifier (Opus) on fix-up 1, two should-fixes:
Python's `Path(value).expanduser()` reads `~//crew/wren/maps/fences.json` as `$HOME/crew/wren/maps/fences.json` and
`./~/crew/wren/maps/fences.json` the same way (pathlib collapses `//` and drops `.` parts), but `check_path` in
`builder/save/src/compartments.rs` joins `~//…` as an absolute path and `./~/…` onto the folder, so a map inside the
folder named that way is saved.

## The change (decided)

In `check_path`, decide the `~` case on the value's path components instead of its string prefix:

- Take `Path::new(value).components()`, skipping every leading `Component::CurDir`.
- If the first remaining component is `Component::Normal("~")`: the path is the home (`None` → refuse with
  `COMPARTMENTS_PATH_UNCLEAR`) joined with every remaining component (so `~`, `~/x`, `~//x` and `./~/x` all land in
  the home).
- Else if the first remaining component is a `Normal` whose text starts with `~`: refuse with
  `COMPARTMENTS_PATH_UNCLEAR` (as now for `~name/…`).
- Else: `folder.join(value)` as now.

Everything else in `check_path` stays.

In `crew/_template/README.md`, the bullet's last sentence lists the refusals; add the unclear `~` path: "…kept inside
the assistant's folder, or written with a `~` path Voice can't place." Keep the 100-column wrap.

## Tests (first, and see them fail)

In `builder/save/tests/compartments.rs`, extend `resolves_home_and_dot_dot` (same setup: folder `<home>/crew/wren`,
map at `maps/fences.json`) with `private.json` values `~//crew/wren/maps/fences.json` and
`./~/crew/wren/maps/fences.json`, each → `compartment_map_in_folder("maps/fences.json")` through
`check_with_home(folder, Some(home))`; and extend `refuses_a_home_path_it_cannot_place` with `./~wren/fences.json` →
`COMPARTMENTS_PATH_UNCLEAR`.

Run: `cargo fmt --check`, `cargo test --locked -j 2 -p voice-save --test compartments`,
`cargo clippy --all-targets --locked -j 2 -- -D warnings`. Report exit codes, the red before implementing, and every
file changed. Do not commit.
