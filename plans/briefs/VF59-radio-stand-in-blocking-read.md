# VF59 brief: the Radio CLI test's stand-in reads in blocking mode

Card: VF59 (`1sO4klEf`) on the Persona Builder board. Test-only slice: change only
`builder/cli/tests/radio.rs`. Do not touch any file under `src/`, and do not touch any other test file.

Skills to follow: `~/.codex/skills/tdd-skill/SKILL.md` (red first) and `~/.codex/skills/code-quality/SKILL.md`.
Read the repo's `AGENTS.md` first. Invented fixtures only; no real names.

## The bug, already diagnosed

`with_history_radio` in `builder/cli/tests/radio.rs` (around lines 402 to 466) runs a stand-in Radio on a Unix
socket. It sets the listener non-blocking (`listener.set_nonblocking(true)`) so its accept loop can notice
`stopped`. **On macOS a socket returned by `accept()` inherits the listener's non-blocking mode.** The stand-in then
calls `set_read_timeout(2 s)` and `read_line(...).unwrap()` on that stream. Because the stream is non-blocking,
the read does not wait at all: if the `voice` client has connected but not yet written its request line, the read
returns `WouldBlock` (os error 35) at once and the `unwrap()` panics. Under heavy load the gap between the client's
connect and its write gets wider, so the test fails on a busy computer. The 2-second timeout never comes into
play.

Claude checked this on a Mac with a standalone probe: a non-blocking `UnixListener`, a client that connects, sleeps
300 ms and then writes; the accepted stream's `read_line` with a 2-second read timeout returned
`Err(WouldBlock, os error 35)` after 17 microseconds.

Every other stand-in in the repo already handles this by calling `set_nonblocking(false)` on the accepted stream
before setting its timeouts: `builder/cli/tests/self_hosted.rs` (around line 163), `builder/api/tests/ask.rs`
(around line 478), `builder/agent/tests/self_hosted.rs` (around line 232), `builder/agent/tests/sandbox_profile.rs`
(around line 576) and `builder/save/tests/ureq_wire.rs` (around line 35). Match that pattern.

## What to build

1. **Split the stand-in so a test can drive it directly.** Replace the inside of `with_history_radio` with a small
   private type in the same file:
   - `struct HistoryRadio { stopped: Arc<AtomicBool>, thread: std::thread::JoinHandle<()> }`
   - `fn start(home: &std::path::Path, arrivals: serde_json::Value) -> HistoryRadio`: everything
     `with_history_radio` does today before `history_command(...)` (create `.local/state/radio`, bind
     `radio.sock`, set the listener non-blocking, spawn the thread with the same answers for every op).
   - `fn stop(self)`: set `stopped`, then `self.thread.join().unwrap()`, so a panic inside the stand-in still fails
     the test.
   - `with_history_radio(home, command, arrivals)` keeps its signature and becomes: start, run
     `history_command(home, command)`, stop, return the output. The existing callers
     (`radio_send_prints_only_its_destination`, `radio_take_prints_totals_and_computers_without_history_or_keys`)
     do not change.
   Keep the `use` lists where they are needed; move them to wherever the code now lives so clippy stays clean.

2. **Red first: a test for a slow client.** Add
   `#[test] fn history_radio_stand_in_waits_for_a_client_that_writes_late()`:
   - `Scratch::new()`, `home = scratch.0.join("home")`, `let radio = HistoryRadio::start(&home, serde_json::json!([]));`
   - connect a `std::os::unix::net::UnixStream` to `home.join(".local/state/radio/radio.sock")`;
   - give the client stream a 10-second read timeout (`set_read_timeout`) so the test can never hang;
   - sleep 300 ms **before** writing (this is the slow client);
   - write `{"op":"hello"}` followed by a newline;
   - read one line back with `BufReader::read_line`, parse it as JSON, and assert `answer["ok"] == true` and
     `answer["radio"] == "0.3.0"`;
   - drop the client stream, then `radio.stop()`.
   Commit nothing yet. Run it on the current code and confirm it fails: the stand-in thread panics on
   `WouldBlock`, so the client reads an empty line (JSON parse fails) or `stop()`'s join panics. Write down the exact
   failure in your report.

3. **Green: the fix.** In the stand-in thread, right after a successful `accept()` and before
   `set_read_timeout`, call `stream.set_nonblocking(false).unwrap();` with a one-line comment saying why
   (macOS: an accepted socket inherits the listener's non-blocking mode, so without this the read gives up at once).
   Also raise the stream's read timeout from 2 to 10 seconds, and raise the thread's overall serving deadline
   (`let until = Instant::now() + Duration::from_secs(10);`) to 30 seconds: on a loaded computer the `voice` binary
   can take several seconds to start, and the loop still ends as soon as `stopped` is set, so a passing run is no
   slower. Run the new test and the whole file again: all green.

4. **Mutation check (report each result):** back up the file with `cp`, remove only the new
   `set_nonblocking(false)` line, run the new test and confirm it fails, then restore the file from the backup with
   `cp` and confirm with `cmp` that it matches. Never use `git checkout --` to restore.

## How to run (the env the gate gives voice-cli)

Load is high on this machine: run one cargo command at a time, and pass `-- --test-threads=2` to test runs.

```
VOICE_REQUIRE_PARITY=1 cargo test --locked -p voice-cli --test radio -- --test-threads=2
VOICE_REQUIRE_PARITY=1 cargo test --locked -p voice-cli --features claude-subscription --test radio -- --test-threads=2
cargo fmt --check
cargo clippy --locked -p voice-cli --all-targets -- -D warnings
cargo clippy --locked -p voice-cli --all-targets --features claude-subscription -- -D warnings
```

## Commit

One commit, message written to a file and committed with `git commit -F <file>`. Subject:
`test: VF59, the Radio CLI test's stand-in reads in blocking mode, so a client that writes late no longer fails it (macOS hands accept() the listener's non-blocking mode; written by Codex; lane: V1)`.
A body of two or three full sentences saying what was wrong and what changed. No AI attribution trailer.
Do not push.

## Report

The red failure text, the green results of every command above, and the mutation result.
