# VF70: the state lock's grace holds under heavy load

Card VF70 (`nssABolm`). Lane V. Written at pickup, 2026-12-16.

## Why

PB2.7 made `lock_state_folder_after` (`builder/ingest/src/private.rs`) retry a refused `flock` for
`INHERITED_LOCK_GRACE` (300 ms), because a child that another thread is starting holds a copy of the
lock's descriptor until it execs. A full `ci-local.sh` run under heavy load (load1 about 20) went red
once on `private::tests::a_lock_dropped_beside_a_starting_child_never_reads_busy`: "1 of the 2,000
locks read busy". The fork-to-exec window outlasted 300 ms. That test's own comment says what to do:
raise the bound, keep the test.

Measured at pickup on the same machine, load1 about 19, with the test's own shape (one thread
running `true` in a loop, 6,000 lock-and-drop rounds, the grace raised so nothing read busy): median
wait 0.2 ms, 99th percentile 130 ms, 99.9th 147 ms, longest 219 ms; 537 of 6,000 waits were 100 ms
or more. With four such threads (load1 about 11 to 17): median 117 ms, 99.9th 311 ms, longest
594 ms, and 7 of 6,000 waits past 300 ms, each of which would have read busy. So 300 ms turns a
land red whenever the machine is busy enough.

## Settled (do not re-decide)

- New bound: **2 seconds**. More than three times the longest wait measured with four starting
  threads, and about nine times the longest with one, so it holds at load1 25 and above. A lock that is really held still reads busy, after 2 s, well under the 5 s the
  existing test allows.
- Keep both existing tests as they are: `a_lock_dropped_beside_a_starting_child_never_reads_busy`
  (2,000 locks) and `a_held_lock_still_reads_busy_after_the_grace` (busy, `>= INHERITED_LOCK_GRACE`,
  `< 5 s`). Do not change their bodies.
- Add one deterministic test (below) that goes red at 300 ms and green at 2 s on any machine, at any
  load, because the existing 2,000-lock test only goes red by chance.

## Sources (checked 2026-12-16)

- `flock(2)` (macOS): "file descriptors duplicated through dup(2) or fork(2) do not result in multiple
  instances of a lock, but rather multiple references to a single lock". The child keeps the lock
  until its copy closes.
- `open(2)` `O_CLOEXEC`: the descriptor closes on a successful `execve`.
- Rust `std::os::unix::process::CommandExt::pre_exec`: the closure runs in the child after `fork` and
  before `exec`; it must only make async-signal-safe calls. `write(2)` and `nanosleep(2)` (what
  `std::thread::sleep` calls) are on that list. A `Command` with `pre_exec` always forks; `spawn` and
  `status` return only after the child has exec'd or failed.

## Skills

Read before writing: `~/.codex/skills/tdd-skill/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`, `~/.codex/skills/source-driven-development/SKILL.md`.
The repo's `AGENTS.md` holds: no real person, no fixed path, invented fixtures only.

## Step 1: the red test

In the `#[cfg(test)]` module of `builder/ingest/src/private.rs`, after
`a_lock_dropped_beside_a_starting_child_never_reads_busy`, add:

```rust
#[test]
fn a_lock_dropped_during_a_slow_child_start_still_locks() {
    use std::io::Read;
    use std::os::unix::{io::AsRawFd, net::UnixStream, process::CommandExt};

    // A child that takes a full second between fork and exec, as a loaded machine can.
    const SLOW_START: Duration = Duration::from_secs(1);
    let home = Home::new();
    let lock = lock_state(&home.0, "wren").unwrap();
    let (mut forked, signal) = UnixStream::pair().unwrap();
    let signal_fd = signal.as_raw_fd();
    let child = std::thread::spawn(move || {
        let mut command = std::process::Command::new("true");
        // SAFETY: the closure only calls write(2) and nanosleep(2), both async-signal-safe.
        unsafe {
            command.pre_exec(move || {
                libc::write(signal_fd, b"f".as_ptr().cast(), 1);
                std::thread::sleep(SLOW_START);
                Ok(())
            });
        }
        let status = command.status().unwrap();
        drop(signal);
        status
    });
    // The child has forked, so it holds a copy of the lock's descriptor until it execs.
    let mut byte = [0u8; 1];
    forked.read_exact(&mut byte).unwrap();
    drop(lock);
    let again = lock_existing_state(&home.0, "wren");
    assert!(child.join().unwrap().success());
    assert!(
        again.is_ok(),
        "a lock dropped while a child took {SLOW_START:?} to start read busy: {again:?}"
    );
}
```

If the compiler wants a different import path for `AsRawFd` (`std::os::fd::AsRawFd`), use the one it
accepts; change nothing else in the test. Run it and see it fail on its assertion (the busy text):

```
cargo test --locked -p voice-ingest --lib private::tests::a_lock_dropped_during_a_slow_child_start_still_locks -- --test-threads=2
```

## Step 2: green

Change only the constant and its doc comment:

```rust
/// How long a refused lock is tried again: a child another thread is starting shares the lock until
/// it execs, and under heavy load that window has passed 500 ms (VF70).
const INHERITED_LOCK_GRACE: Duration = Duration::from_secs(2);
```

Nothing else in `lock_state_folder_after` changes: the 2 ms sleep between tries, the same descriptor,
the `same_folder` check.

## Verify

Run, with two test threads (the machine is loaded):

```
cargo test --locked -p voice-ingest --lib private:: -- --test-threads=2
cargo test --locked -p voice-ingest --test private_folder -- --test-threads=2
cargo fmt --check
cargo clippy --locked -p voice-ingest --all-targets -- -D warnings
```

All must pass. Commit nothing; leave the changes in the worktree and report the commands' results.

## Fix-up 1 (the Verifier's first pass)

- The slow start is 600 ms, not 1 s: real fork-to-exec time adds to it, and 600 ms is still red at
  300 ms while leaving about 1.4 s of the 2 s grace (the test is green whenever that window stays
  under about 1.4 s, not at any load).
- The child waits with `libc::poll(std::ptr::null_mut(), 0, ms)`, not `std::thread::sleep`:
  `poll(2)` and `write(2)` are both on the async-signal-safe list; `nanosleep(2)` is not on macOS's.
- Accepted, not changed: a running panel's skills refresh (`refresh_held_in`, which expects BUSY
  because the panel holds each seat's lock) now waits the full 2 s per seat once before round 1, where
  it waited 300 ms. Nothing breaks; a no-grace probe for that one caller is a follow-up card.
