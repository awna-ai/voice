# VL1.4: the egress bridge into the Linux sandbox

Card `MtTwQu0Y`. Plan `2026-12-02-voice-on-linux.md` § VL1.4. Verifier: yes (sandbox). Lane V.

## The problem

On Linux, `Launch` runs Claude Code in bubblewrap with `--unshare-all`, so the child has its own network namespace
with only `lo`. Voice's egress proxy (`builder/agent/src/egress.rs`, `Egress`) listens on the host's
`127.0.0.1:<port>`, which the child cannot reach. The child is told `HTTPS_PROXY=http://127.0.0.1:<port>`. So today
nothing inside can reach Claude at all. On macOS, Seatbelt lets the child reach only that one port.

## What to build

The child must reach the proxy at the same address it is told, and nothing else. Every connection still passes the
proxy's own host allow-list, so neither end below parses or filters anything: each one only copies bytes.

1. **The relay, in Voice (host side), `builder/agent/src/sandbox/linux.rs`: `Relay`.**
   - `Relay::start(socket: &Path, proxy_port: u16) -> io::Result<Relay>` binds a `UnixListener` at `socket`, sets
     the socket file's mode to `0600`, and spawns one accept thread. The run folder is already private (0700), so
     the moment between bind and chmod exposes nothing.
   - For each connection it accepts, it connects a `TcpStream` to `127.0.0.1:<proxy_port>` and copies both ways
     (two threads, each `io::copy`, then `shutdown(Write)` on the other side).
   - At most 64 connections are relayed at once (`AtomicUsize`); one more is closed at once. The proxy has its
     own caps; this one stops a child from making Voice spawn threads without end.
   - `Drop` sets a stop flag, wakes the accept thread by connecting to the socket once, joins it, and removes the
     socket file. Connection threads are not joined: they end when either side closes.
2. **The socket's name.** `egress-<pid>-<n>.sock` in the run folder, where `<n>` is a process-wide counter, so two
   launches on one given run folder never share or remove each other's socket. A name that already exists makes
   `bind` fail, and the launch is refused with `text::PROXY_FAILED`. A path longer than `sun_path` (108 bytes)
   fails the same way.
3. **`Launch::new` (Linux, not `direct`)** starts the relay after the run folder and the helper are ready and before
   the mask scan, and keeps it in `Launch` (`relay: Option<Relay>`), so it lives exactly as long as the launch.
   The fresh run folder's removal in `Drop` comes after the relay's own drop (field order or an explicit
   `take()`).
4. **The bridge, inside, in the starter (`voice-sandbox-start`).**
   - `start_arguments(starter, program, run, sign_in, bridge: Option<(u16, &Path)>)` adds
     `--bridge <port> <socket>` before `--`. `parse_start` accepts it at most once: the port is 1 to 65535 in
     decimal with no leading zero, and the socket an absolute path; anything else is the usage error.
   - In `start`, after the seccomp filter and just before `execv`: bind a `TcpListener` on `127.0.0.1:<port>`
     (inside the sandbox's own namespace; Rust sets close-on-exec, so the program never inherits it), then
     `fork`.
     - The child is the bridge: `prctl(PR_SET_PDEATHSIG, SIGKILL)`, point descriptors 0, 1 and 2 at `/dev/null`,
       then accept forever. For each connection it connects a `UnixStream` to the socket and copies both ways, as
       the relay does. It never returns; if accept fails for good, it `_exit(0)`s.
     - The parent becomes the program (`execv`), as before. So the program is still bubblewrap's direct child, and
       its exit status is still the launch's.
     - A failed bind or fork returns the error, and nothing starts (exit 126), as every other starter step does.
   - The bridge inherits the Landlock rule and the seccomp filter: it can start nothing and reach no key.
   - When the program exits, bubblewrap (pid 1 of the sandbox's pid namespace) exits, and the kernel kills the
     bridge with it.
5. **Nothing changes on macOS.** The relay, the socket and `--bridge` are Linux only. `direct` launches (the
   `test-stubs` path) get no bridge.

## Tests first

- Units in `sandbox/linux.rs`: `start_arguments` with and without the bridge; `parse_start` refuses a second
  `--bridge`, port `0`, `65536`, `080`, a relative socket path, and a missing value.
- A unit for `Relay`: a fake proxy (`TcpListener` on `127.0.0.1:0`) echoes; bytes sent through the socket come
  back; the socket's mode is `0600`; dropping the relay removes the socket; a 65th connection at once is closed
  without reaching the fake proxy.
- A new live test, `builder/agent/tests/egress_linux.rs` (`VOICE_REQUIRE_SANDBOX=1` makes a skip a failure, as in
  `launch.rs`): real `Egress::start()`, real bwrap, and a C probe built with `cc` that:
  - connects straight to `1.1.1.1:443` and prints the errno (expected `ENETUNREACH`: no route out);
  - connects to `127.0.0.1:<port>` (from `HTTPS_PROXY`), sends `CONNECT 127.0.0.1:1 HTTP/1.1\r\n\r\n`, and prints
    the status code (expected `403`: the proxy's allow-list refused it, so the request reached the proxy).
- `cargo test --locked -p voice-agent --test egress_descriptors` stays green.
- The existing live probe's `fds 0 1 2` line must still hold: the bridge's listener never reaches the program.
- Mutations: no bind inside (the probe's proxy line fails); the relay connecting to a wrong port; the socket left
  `0644`.

## Where it runs

Build and test on the Debian 13 build server as `ai`, `umask 022`, in a fresh copy (`git archive`):
`VOICE_REQUIRE_SANDBOX=1 cargo test --locked -p voice-agent -j 2`, then clippy `-D warnings`. On the Mac,
`cargo test --locked -p voice-agent`.

## Records

- `.ai/SECURITY.md`: the Linux sandbox row says that the only way out is the bridge to the proxy, and names the
  relay's cap and the socket's mode.
- Accepted: the child can remove or replace the socket file in its own run folder; that only breaks its own
  egress. It can also connect to the socket directly; that reaches the same proxy and its allow-list.
