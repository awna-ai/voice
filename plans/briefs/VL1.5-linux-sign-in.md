# VL1.5: sign-in on Linux

Card `Y2WH23vs`. Plan `2026-12-02-voice-on-linux.md` § VL1.5. Verifier: yes (auth, sandbox). Lane V.

## The problem

On Linux, `Launch` runs Claude Code in bubblewrap with its own network namespace (only `lo`). For
`claude auth login`, Claude Code listens for the OAuth callback on `localhost:<port>` inside that namespace, and
hands the sign-in link to `BROWSER` (Voice's `open-sign-in` helper, which writes `sign-in-link` in the run folder).
Voice reads the link (`Launch::sign_in_link`, checked by `valid_link`) and opens it in the browser. Today on Linux:

1. The browser, outside, can't reach the callback port inside the sandbox, so the sign-in never completes.
2. The opener is `/usr/bin/open -u`, which does not exist on Linux.
3. A keyless Console sign-in writes an Anthropic profile under `ANTHROPIC_CONFIG_DIR` (default
   `~/.config/anthropic`), outside Voice's profile folder, where the sandbox can't write and the next launch can't
   read.

The VL1.1 spike (`docs/spikes/VL1-linux-sandbox.md`, *The answer* item 2) measured that the callback can be bridged
inward, and set one rule this brief follows: **Voice owns the channel.** Voice never connects to a path the child
can change, accepts only a checked port, and only for the sign-in launch.

## The design in one paragraph

For a sign-in launch, Voice listens on a Unix socket of its own in the run folder (`callback-<pid>-<n>.sock`, 0600,
made like VL1.4's egress socket). The starter forks a second small bridge inside, the *callback bridge*, which
connects to that socket and waits. When Voice reads a valid sign-in link, it takes the port from the link's
`redirect_uri`, binds a `TcpListener` on the host's `127.0.0.1:<port>`, and passes that listening socket, with the
port, to the callback bridge over the Unix connection (`SCM_RIGHTS`). Then Voice opens the browser. The callback
bridge accepts each browser connection on the passed listener and copies it to `127.0.0.1:<port>` (then `[::1]:<port>`)
inside the sandbox, where Claude Code is waiting. Voice keeps no copy of the listener, so the host port closes when
the sandbox ends. The child gets no way out: a listening socket can only receive connections.

## What to build

### 1. `builder/agent/src/sandbox.rs`

- `pub fn callback_port(link: &str) -> Option<u16>`: the port in the `redirect_uri` of a link, parsed exactly as
  `valid_link` parses it (`http://localhost:<port>/callback`, 1 to 5 digits, no leading zero, fits `u16`). Refactor
  `valid_link` to call one shared private parser for the query and the port, so the rule lives once. `valid_link`'s
  behaviour does not change (its existing tests must pass unchanged).
- `Launch` gains, Linux only: `callback: Option<linux::Callback>`.
- `Launch::new`, Linux, not `direct`, and `sign_in`: after the relay starts and before the mask scan, start
  `linux::Callback::start(&run.join(linux::callback_socket_name()))`. A failure returns
  `invalid(text::RUN_FOLDER_FAILED)`.
- `Launch::sandboxed` (Linux) passes `self.callback.as_ref().map(linux::Callback::socket)` to `start_arguments`.
- `pub fn open_callback(&self, link: &str) -> Result<()>`, on every platform:
  - off Linux, or a `direct` launch, or no callback: `Ok(())`, nothing done;
  - on Linux: `callback_port(link)`, then `callback.open(port, Duration::from_secs(5))`; any failure is
    `invalid(text::SIGN_IN_FAILED)`.
  - It takes `&self` (the link is read on another thread while the command runs), so `Callback` uses interior
    mutability (below).
- `Drop for Launch`: drop the callback (it removes its socket) before the fresh run folder is removed, as the relay
  is.
- `Launch::environment`, **Linux only** (`#[cfg(target_os = "linux")]`), every launch (not only sign-in):
  `ANTHROPIC_CONFIG_DIR=<profile>/anthropic`. Nothing else changes; macOS is untouched.

### 2. `builder/agent/src/sandbox/linux.rs`

- Factor the socket-making half of `Relay::start` (open the folder `O_PATH | O_DIRECTORY`, bind through
  `/proc/self/fd/<n>/<name>`, `private_socket`, `set_nonblocking(true)`, remove the name on any failure) into one
  private `fn listen_private(socket: &Path) -> io::Result<UnixListener>`, used by `Relay::start` and
  `Callback::start`. `Relay`'s behaviour does not change.
- `pub(crate) fn callback_socket_name() -> String`: `callback-<pid>-<n>.sock`, with `<n>` from the same
  `SOCKETS` counter as `egress_socket_name`.
- `pub(crate) struct Callback { socket: PathBuf, listener: Mutex<Option<UnixListener>> }`:
  - `start(socket) -> io::Result<Callback>`: `listen_private(socket)`.
  - `socket(&self) -> &Path`.
  - `open(&self, port: u16, wait: Duration) -> io::Result<()>`:
    1. Take the listener out of the mutex (`None` means already opened: return an error; a second call never does
       anything).
    2. Refuse `port < 1024` with an error (a sign-in callback port is never a privileged port; Voice must not be
       made to bind one).
    3. Bind `TcpListener::bind((Ipv4Addr::LOCALHOST, port))`. Failure (the port is taken outside) is an error.
    4. Poll `accept` on the Unix listener every 10 ms until `wait` passes. For each connection: read its peer's
       uid with `getsockopt(SOL_SOCKET, SO_PEERCRED)` and keep it only when it equals `libc::getuid()`; drop any
       other and go on polling. Nothing connected within `wait` is an error.
    5. `send_listener(&connection, port, &tcp_listener)`.
    6. Drop the TCP listener (Voice keeps no copy), the connection and the Unix listener, and remove the socket's
       name. Return `Ok(())`.
  - `Drop`: remove the socket's name (ignore errors).
- `fn send_listener(stream: &UnixStream, port: u16, listener: &TcpListener) -> io::Result<()>`: one `sendmsg` with
  2 data bytes (`port.to_be_bytes()`) and one `SCM_RIGHTS` control message holding `listener.as_raw_fd()`. A short
  send is an error. Use `libc::CMSG_SPACE`, `CMSG_FIRSTHDR`, `CMSG_DATA`, `CMSG_LEN` with a correctly aligned
  buffer (a `#[repr(C)]` union or a `u64` array, never a plain `[u8; N]` cast). Each `unsafe` block gets a
  `// SAFETY:` comment, as the file does today.
- `fn receive_listener(stream: &UnixStream) -> io::Result<(u16, TcpListener)>`: one blocking `recvmsg` with
  `MSG_CMSG_CLOEXEC`. Accept only: exactly 2 data bytes, no `MSG_CTRUNC`, exactly one `SCM_RIGHTS` control message
  holding exactly one descriptor, a port of at least 1024, and a descriptor that is a listening TCP socket
  (`getsockopt(SOL_SOCKET, SO_ACCEPTCONN)` is 1). Anything else: close every descriptor received and return an
  error.
- `start_arguments(starter, program, run, sign_in, bridge, callback: Option<&Path>)`: adds `--callback <socket>`
  after `--bridge …` and before `--`. Update every caller.
- `parse_start` / `Start`: `callback: Option<&Path>`; `--callback` at most once, an absolute path; anything else is
  the usage error. Add `[--callback <socket>]` to the usage string.
- `start`: after the egress bridge starts and before `execv`, if `callback` is set, `start_callback(socket)`; an
  error returns it (nothing starts, as every other starter step).
- Factor the fork boilerplate of `start_bridge` (getpid, fork, `PR_SET_PDEATHSIG`, the parent-gone check,
  `quiet_standard_descriptors`, `_exit(0)` after the work) into one private
  `fn fork_helper(work: impl FnOnce()) -> io::Result<()>`, used by `start_bridge` and `start_callback`.
  `start_bridge`'s behaviour does not change.
- `fn start_callback(socket: &Path) -> io::Result<()>`: `fork_helper` with this work: connect a `UnixStream` to
  the socket through `through_folder` (one try; failure ends the helper), `receive_listener`, then
  `serve_callback(&listener, port)`.
- `fn serve_callback(listener: &TcpListener, port: u16)`: accept forever as `serve_bridge` does. At most
  `RELAYED` (16) connections at once (an `Arc<AtomicUsize>`; one more is closed at once). For each: connect a
  `TcpStream` to `(Ipv4Addr::LOCALHOST, port)`, and when that is refused, to `(Ipv6Addr::LOCALHOST, port)`; then
  `copy_both_ways`. (Whether Claude Code listens on IPv4 or IPv6 inside is not measured; trying both costs
  nothing.)
- Update the module's doc comment: the sign-in callback is here now.

### 3. `builder/agent/src/claude.rs`

- `open_command(link)`: on Linux, `Command::new("/usr/bin/xdg-open").arg(link)`; on macOS as today. Both keep
  `current_dir("/")` and null stdin, stdout and stderr. A missing `xdg-open` is an `io::Error` from `status()`, which
  `sign_in_with` already turns into `SIGN_IN_FAILED`. The environment is Voice's own (the desktop session's
  `DISPLAY`, `WAYLAND_DISPLAY`, `DBUS_SESSION_BUS_ADDRESS` reach `xdg-open`); do not clear it.
- `sign_in_with`, on `Link::Ready(link)`: call `launch.open_callback(&link)` first; on error set `refused` and
  `abort` and break, exactly as a failed `open` does; then `open(&link)` as today.
- Do not change `sign_in_status`, `starts`, `takes_key` or `login_args`.

### 4. `.ai/SECURITY.md`

In the Linux sandbox row (the one starting `Claude Code escaping its sandbox on Linux`), add a paragraph
**The sign-in callback (VL1.5):** what is built above, in the row's style, and these accepted gaps:

- Voice binds the host's `127.0.0.1:<port>` at a port the child chose (through the link), for the sign-in launch
  only, from the link until the sandbox ends; a port below 1024 is refused. A child could make Voice hold an
  unprivileged port on the host's loopback for up to the sign-in's 10 minutes, or fail its own sign-in by choosing a
  port that is in use.
- Any process on the computer can connect to that port while it is open, as any process can reach Claude Code's own
  callback port on macOS; it reaches only Claude Code's callback inside.
- The child could take the passed listener from the callback bridge (same user inside the sandbox); a listening
  socket can only accept, so it gives no way out.
- `SO_PEERCRED` checks only the user: another process of the person's that connects to the socket first gets the
  listener instead of the sandbox. It could already bind that port itself.

And one sentence: on Linux `ANTHROPIC_CONFIG_DIR` points at `<profile>/anthropic`, so a keyless Console sign-in's
profile (`configs/`, `credentials/`, `active_config`, per the
[WIF reference](https://platform.claude.com/docs/en/manage-claude/wif-reference#configuration-directory)) stays in
Voice's 0700 folder, and no name there is on the deny list, so the next launch can read it. Add the new tests to the
row's test column.

## Tests first (red, then green)

Write each test first and see it fail on its assertion.

- `sandbox.rs` units (every platform): `callback_port` gives the port of a valid Console link and a valid
  subscription link; `None` for a link with no `redirect_uri`, port `0`, `080`, `65536`, and a non-`localhost`
  host. `valid_link`'s existing tests pass unchanged.
- `linux.rs` units:
  - `start_arguments` with and without `--callback` (its place: after `--bridge …`, before `--`);
  - `parse_start` refuses a second `--callback`, a relative socket, a missing value;
  - `send_listener` / `receive_listener` round trip over `UnixStream::pair()`: the port comes back, and a
    `TcpStream` to `127.0.0.1:<port>` is accepted on the received listener;
  - `receive_listener` refuses: a plain file's descriptor, a connected (non-listening) TCP socket, a port of 80,
    and a message with no descriptor;
  - `Callback`: the socket is mode 0600; `open` binds the port, a fake inside (a thread that connects to the socket
    and calls `receive_listener`) gets it, and bytes from an outside `TcpStream` to `127.0.0.1:<port>` reach a
    stand-in listener the fake connects on to; after `open` the socket's name is gone; a second `open` is an error;
    `open` with port 80 is an error and binds nothing; `open` with nothing connected returns an error after the wait
    (use 200 ms in the test); dropping an unopened `Callback` removes its socket.
- `claude.rs` unit, Linux only: `open_command` runs `/usr/bin/xdg-open` with the link as its one argument, from `/`.
- `builder/agent/tests/launch.rs`: the exact-environment test expects `ANTHROPIC_CONFIG_DIR=<profile>/anthropic` on
  Linux; the exact-arguments test expects `--callback <socket>` for a sign-in launch and none otherwise.
- The masks: a unit that a profile holding `anthropic/configs/default.json`, `anthropic/credentials/default.json`
  and `anthropic/active_config` gets no mask.
- A new live test, `builder/agent/tests/callback_linux.rs`, Linux only, built like `egress_linux.rs` (its `skip`
  and `ready` helpers; `VOICE_REQUIRE_SANDBOX=1` makes a skip a failure). A C probe built with `cc`:
  - takes its port as the last argument (the launch puts `--setting-sources project,local` first);
  - listens on `127.0.0.1:<port>` inside;
  - runs `$BROWSER` with a Console-shaped link
    (`https://platform.claude.com/oauth/authorize?client_id=<CLAUDE_CODE_CLIENT_ID>&response_type=code&redirect_uri=http%3A%2F%2Flocalhost%3A<port>%2Fcallback&state=x`)
    by `fork` and `execv` (never `system()`: `/bin/sh` may not start under the starter);
  - accepts one connection, reads the request line, replies `HTTP/1.0 200 OK\r\n\r\nprobe got <path>`, exits 0.
  The test: pick a free port (bind `127.0.0.1:0`, read it, drop it), make a real sign-in `Launch` with a real
  `Egress`, spawn its command, poll `sign_in_link(SignIn::Console)` until `Link::Ready`, call `open_callback`, then
  from outside send `GET /callback?code=made-up&state=x HTTP/1.0\r\n\r\n` to `127.0.0.1:<port>` and assert the reply
  holds `probe got /callback?code=made-up&state=x`, the probe exits 0, and the callback socket's name is gone.
- Mutations to check by hand afterwards (the reviewer runs them): the bridge dialling another port; `open` taking a
  port below 1024; no peer-uid check; the socket left 0644; Voice keeping its copy of the TCP listener.

## Where it runs

Your sandbox can't bind sockets, and this Mac can't compile for Linux (`ring`'s build needs a Linux C compiler,
measured), so you can't run or compile the Linux tests. Write all the code and every test anyway, carefully, as if
they will run, because Claude runs them on the Debian build server right after you. On this Mac run only
`cargo fmt --check` and `cargo check --locked -p voice-agent -p voice-api --tests` (macOS), which must pass.

## Rules

- Follow the repo's `AGENTS.md`: no real person, no fixed paths of anyone's computer, invented fixtures only.
- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/security-and-hardening/SKILL.md`,
  `~/.codex/skills/code-quality/SKILL.md`.
- Match the surrounding code: its comments explain why, in plain words; every `unsafe` has a `SAFETY:` comment.
- Change nothing on macOS beyond the shared refactors named above.
- Commit nothing; leave the changes in the working tree.
