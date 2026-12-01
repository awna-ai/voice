# VF53: the Rust `voice record` refuses a member with a compartment map

Card: VF53. Small. Branch `lane-v1/VF53`, off `origin/main` `32a34fb`.

## Why

A member can have a compartment map: a `compartments` key in its `member.json`, or in the `private.json` laid over
it. Python's `cmd_record` (`scripts/crew_decisions.py`) uses the map. It refuses work inside a fenced folder, and it
writes `compartment` and, when a link changes the path, `fence_folder_resolved`. The Rust `voice record`
(`builder/cli/src/record.rs`) has no compartment code, so for such a member it records fenced work and writes lines
that the readers check only by their literal spelling.

**Decided at pickup (the card left the direction open): refuse, don't port.** The Rust CLI has no compartment code
anywhere. Porting Python's path rules (`path_compartment`, `safe_resolve`, the Mac alias and fence-link rules) is a
large, security-sensitive port with its own parity risk. A refusal fails closed and names the command that does
handle the map. A later card can port it if a member with a map needs the Rust command.

## The behaviour

In `record::run`, after the argv is parsed and checked (after the `for (index, arg) in values` loop, so `--help`
and usage errors behave exactly as today), and before stdin is read or anything is written:

```rust
if member.extra.contains_key("compartments") {
    return Err(Error::Invalid(format!(
        "{name} keeps decisions by compartment, and voice record can't do that yet, so nothing was kept. \
         From your copy of Voice, run this with the same flags instead: \
         python3 scripts/crew_decisions.py --member {path} record",
        name = member.name,
        path = member_dir.join("member.json").display(),
    )));
}
```

- The key's presence is the test, whatever its value (a path, an object, `null`, anything): Python reads every
  present value as a map or fails, so the Rust side refuses whenever the key is present. `voice_core::member::read_member`
  already lays `private.json` over `member.json` into `Member::extra`, so this one check covers both files. Do not
  change `voice-core`.
- Keep the sentence exactly as written above: `main` prints it as `voice: <message>` and exits 1.

## Steps (test first)

1. **Red.** In `builder/cli/tests/record.rs`, add these tests. Use the existing `Fixture` (member "Ari") and
   invented values only. Each seeds the state (`f.seed()`) so that a missing state folder can't explain the refusal:
   - `refuses_a_member_with_a_compartment_map_in_member_json`: set `member["compartments"] = json!("compartments.json")`
     in `member.json` (as `refuses_member_state_outside_private_folder` edits it). Run with `args()`. Exit code 1;
     stderr contains the exact sentence with `Ari` and `f.member.join("member.json")`; `f.log()` does not exist.
   - `refuses_a_member_with_a_compartment_map_in_private_json`: leave `member.json` alone; write
     `private.json` beside it holding `{"compartments": "compartments.json"}`. Same assertions.
   - `refuses_a_compartment_map_whatever_its_value`: for each of `json!(null)`, `json!({})` and `json!(1)` in
     `member.json`, the same refusal, no log.
   - `refuses_a_compartment_map_before_reading_stdin`: with the key in `member.json`, run `f.stdin(&["--stdin"],
     <a valid stdin row as bytes>)`. Exit 1, the sentence, no log.
   - `help_still_works_with_a_compartment_map`: with the key in `member.json`, `f.run(&["--help"])` exits 0 and
     stdout contains `--ari-pick`.
   Run `cargo test --locked -p voice-cli --test record -- --test-threads=2` and record which tests fail and on what
   assertion (the refusal tests must fail on the exit code or the log existing, not on a panic in the fixture).
2. **Green.** Add the check above to `builder/cli/src/record.rs`. Nothing else in the file changes.
3. **Checks**, all green: `cargo fmt --check`; `cargo test --locked -p voice-cli --test record -- --test-threads=2`;
   `cargo clippy --all-targets --locked -- -D warnings`.

## Rules

- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md` (the sentence is
  user-facing; keep it as written).
- The repo is public: invented names only (Ari, Robin), no real person, member or folder. `AGENTS.md` holds.
- Do not edit `scripts/crew_decisions.py`, `voice-core`, `.ai/**`, or any other brief. Do not run
  `scripts/ci-local.sh` (the reviewer runs it).
- Commit nothing; leave the changes in the working tree. Summarise: files changed, the red result per test, and the
  green runs.
