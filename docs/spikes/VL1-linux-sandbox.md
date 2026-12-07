# VL1.1 spike: bubblewrap in place of Seatbelt

Run 2026-12-06 on a Debian 13 (trixie) build server, kernel 6.12.116 (x86_64), bubblewrap 0.12.0 and Claude
Code 2.1.292 (its native Linux ELF), as an ordinary account with no extra groups. The question (plan VL, VL1.1): the
`bwrap` argument list that mirrors each rule of `builder/agent/sandbox/claude-code.sb` and `reader.sb`; whether Claude
Code runs under it, reaching the API only through Voice's egress proxy; and whether a read of `~/.ssh`, a write
outside the run folder and a direct outbound connection each fail. Scratch only: nothing here is Voice code, and
the scripts below are throwaway stand-ins for what VL1.3 to VL1.5 build in Rust.

## The answer

1. **bubblewrap does the job, with one shape change: the sandbox has no network at all, and the proxy is reached
   through a Unix socket.** `--unshare-all` gives the child an empty network namespace (only `lo`). Voice's egress
   proxy listens on a Unix socket outside; the socket file is bound read-only into the sandbox; a small bridge
   inside listens on `127.0.0.1:<port>` and copies each connection to that socket. Claude Code keeps
   `HTTPS_PROXY=http://127.0.0.1:<port>` exactly as on macOS. Measured: a made-up key gets Claude Code's own
   `Invalid API key · Fix external API key`, and the proxy logged three `CONNECT api.anthropic.com:443`, nothing else.
2. **The sign-in callback can be bridged the other way.** The `BROWSER` helper inside the sandbox reads the callback
   port from the link's `redirect_uri`, starts an inward bridge (a Unix socket in the run folder to
   `127.0.0.1:<port>` inside), and Voice listens on `127.0.0.1:<port>` outside and copies to that socket. Measured
   with a stand-in listener in Claude Code's place (below, *Not measured*): an outside `curl` of
   `http://localhost:<port>/callback?code=…` reached it and got its reply. VL1.5 can take this path, not the
   fallback, with one change the security review asked for: in the spike the child writes the link (so it picks
   the port Voice listens on) and owns `callback.sock` (so it could put a link there to a socket of the person's,
   which Voice, outside the sandbox, would then connect to). Voice must own that channel: a socket Voice makes and
   binds read-only into the sandbox, or a passed file descriptor; accept only a port inside the range Claude Code
   uses and only for the sign-in launch; and never connect to a path the child can change.
3. **Two Seatbelt rules have no bwrap equivalent; VL1.3 needs another answer for each.** See *Differences from
   Seatbelt*: the two folders' own mode can still be changed, and any program the child can see, or write, can be
   started. Landlock is active on this kernel (`/sys/kernel/security/lsm` lists `landlock`) and its
   `LANDLOCK_ACCESS_FS_EXECUTE` right can limit what starts.
4. **The password-and-key names are masked at launch, not matched by rule.** bwrap has no regex. Each name and
   sequence on `builder/core/src/deny.rs`'s built-in list that exists inside an allowed folder is covered when the sandbox
   starts: a folder with an empty read-only `tmpfs`, a file with
   `/dev/null` (reads give `EACCES`, since bwrap mounts it `nodev`). A name created after launch is not covered.
5. **Two flags the first list lacked, found by the security review and measured after:** `--unshare-user
   --disable-userns` (without it the child could make a nested user namespace; with it, `unshare` fails with
   `ENOSPC`) and `--remount-ro /dev` (without it `/dev` and `/dev/shm` were writable; with it both give `EROFS`).
   Claude Code's `--version`, the made-up-key run, the callback and the reader checks were repeated with both and
   gave the same results.

## The argument list (claude-code.sb)

As run by `sandbox.sh` below (the last launch, sign-in on, `$SPIKE` the scratch folder; with sign-in off the
`open-sign-in` bind is absent):

```
bwrap --unshare-all --unshare-user --disable-userns --die-with-parent --new-session --cap-drop ALL
  --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 --symlink usr/sbin /sbin
  --ro-bind /etc /etc
  --dev /dev --proc /proc
  --ro-bind <PROGRAM> <PROGRAM>
  --bind <PROFILE_DIR> <PROFILE_DIR> --bind <RUN_DIR> <RUN_DIR>
  --ro-bind $SPIKE/egress.sock /run/voice/egress.sock --ro-bind $SPIKE/bridge.py /run/voice/bridge.py
  --ro-bind $SPIKE/open-sign-in /run/voice/open-sign-in
  [one mask per denied name found: --tmpfs <folder> --remount-ro <folder>, or --ro-bind /dev/null <file>]
  --remount-ro /dev --remount-ro / --chdir <RUN_DIR> -- <command>
```

| Seatbelt rule (`claude-code.sb`) | bwrap | Measured |
| --- | --- | --- |
| `(deny default)`, for files | a new root on `tmpfs`, then `--remount-ro /`; only what is bound exists | writing `~/outside.txt`, a file beside the run folder or `/usr/x`: `EROFS`; listing the home folder shows only the bound path's first folder |
| reads of `/usr/bin`, `/usr/lib`, `/usr/libexec`, `/usr/sbin`, `/usr/share` | `--ro-bind /usr /usr` and the merged-`/usr` links: **wider**, it also shows `/usr/local`, `/usr/src` and `/usr/include`; VL1.3 should bind the five folders only (and `/usr/lib64`) | Claude Code and Python start |
| `/System` | none (no Linux equivalent) | — |
| `/private/etc` | `--ro-bind /etc /etc`. Seatbelt's denied names apply there too; the masks here cover only the bound writable folders, and Linux `/etc` more often holds credential-shaped files, so VL1.3 should bind only the entries needed (the loader cache, `passwd`, `nsswitch.conf`, the certificates) | Claude Code's TLS to the API works through the proxy |
| `/dev/null`, `/dev/zero`, `/dev/random`, `/dev/urandom`, `/dev/fd`; writes to `/dev/null` only | `--dev /dev` (a fresh minimal `/dev`), then `--remount-ro /dev`: **wider**, the device nodes (`full` and `tty` too) stay writable and `/dev/pts` can make terminals; only the `/dev` folder and `/dev/shm` become read-only | writing `/dev/x` and `/dev/shm/x`: `EROFS` (both succeeded before `--remount-ro /dev`) |
| `process-info*`, `signal` to the same sandbox | `--unshare-pid --proc /proc` (in `--unshare-all`): only the sandbox's own processes; **wider** on host facts (mount table, kernel version and command line, host name unless `--hostname` is set), and bwrap's own argument list is readable at `/proc/1/cmdline`, so nothing secret may go on it | `/proc/1` is `bwrap` itself |
| the program file, read-only | `--ro-bind <PROGRAM> <PROGRAM>`; the path must be the resolved file (`Can't mount on symlink destination` otherwise), as `resolve_program` already gives | `claude --version` prints `2.1.292 (Claude Code)` |
| `PROFILE_DIR`, `RUN_DIR` read and write | `--bind` each | writes inside both succeed |
| the two folders themselves can't be moved or removed | they are mount points | rename the run folder, remove the profile folder: `EROFS` |
| … or changed in mode | **no equivalent** | `chmod 0777` on the run folder succeeds (see *Differences*) |
| `process-exec` of the program only (plus `/usr/bin/security`, and the helper and `/bin/bash` while signing in); `reader.sb` allows no `process-fork` at all | **no equivalent** in bwrap | `/usr/bin/curl` is executable (see *Differences*) |
| `(deny default)` for everything else (Mach services, `sysctl`, IOKit) | `--cap-drop ALL`, `--unshare-user --disable-userns`; **no `--seccomp` filter in the spike** | nested user namespace: `ENOSPC` |
| `network-outbound` to `localhost:<proxy port>` only | `--unshare-net`: only `lo`; the proxy's Unix socket bound read-only; a bridge inside on `127.0.0.1:<port>` | `1.1.1.1:443` and the host's own address: `ENETUNREACH`; name lookup fails; the made-up key reaches the API only through the proxy |
| sign-in: listen on localhost | nothing to allow (loopback in its own namespace); the inward bridge carries the callback | stand-in callback reached from outside |
| the denied names and sequences (`builder/core/src/deny.rs`), on every path | the whole built-in list (17 names, 8 sequences matched as path endings) masked at launch inside the bound writable folders only | `<RUN_DIR>/.ssh/id_decoy`: `ENOENT` (empty `tmpfs`); `<RUN_DIR>/server.pem`: `EACCES`; `<RUN_DIR>/.config/gh/hosts.yml`: `ENOENT`; writing `<RUN_DIR>/.ssh/new`: `EROFS` |
| `.credentials.json` allowed only as `PROFILE_DIR/.credentials.json` | that one file is not masked; any other `.credentials.json` is | `<PROFILE_DIR>/.credentials.json` reads; `<RUN_DIR>/.credentials.json`: `EACCES` |
| `open-sign-in` can't be changed | bound read-only from outside the run folder | — |
| the proxy socket can't be replaced | bound read-only | removing it: `EROFS` |
| `com.apple.trustd` closed | not applicable | — |

Also measured: `--new-session` (no terminal injection), `--die-with-parent` (the sandbox ends with Voice), and the
child's abstract Unix sockets are its own namespace's (a connect to the desktop's `@/tmp/.X11-unix/X0` is refused).
A link the child makes in the run folder resolves inside the sandbox, so it can't reach anything not bound. No `/tmp`
is mounted, as on macOS: Claude Code ran with `TMPDIR` and `CLAUDE_CODE_TMPDIR` in the run folder. If a tool needs
`/tmp`, `--tmpfs /tmp` gives a private one that vanishes with the sandbox.

## The argument list (reader.sb)

The same, without the proxy, the bridge and the helper, and with the assistant's folder read-only:

```
bwrap --unshare-all --unshare-user --disable-userns --die-with-parent --new-session --cap-drop ALL
  --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 --symlink usr/sbin /sbin
  --ro-bind /etc /etc --dev /dev --proc /proc
  --ro-bind <PROGRAM> <PROGRAM>
  --ro-bind <MEMBER_DIR> <MEMBER_DIR> --bind <STATE_DIR> <STATE_DIR> --bind <RUN_DIR> <RUN_DIR>
  [--ro-bind <source> <source> for each source the person agreed to] [the masks]
  --remount-ro /dev --remount-ro / --chdir <RUN_DIR> -- <PROGRAM> …
```

Measured: reading the member folder works and writing it gives `EROFS`; writing the state and run folders works;
`~/.ssh`: `ENOENT`; `1.1.1.1:443`: `ENETUNREACH`; `127.0.0.1:<proxy port>`: refused (no bridge, so no network of
any kind, as `reader.sb` says). Run with the same flags as the final `claude-code.sb` list above.

## Differences from Seatbelt, for VL1.3

- **The folders' own mode.** Seatbelt denies every write to the profile and run folders themselves, mode included.
  Under bwrap the child owns them and `chmod` works (so would access lists and `user.*` extended attributes, not
  probed). Neither bwrap nor Landlock (which has no mode right) stops it, and during a run the child, which owns
  `.credentials.json`, could open it and the folder to other accounts on the computer. What works, for VL1.3: keep each folder inside a 0700
  parent that Voice owns and never binds into the sandbox, so a mode change on the folder exposes nothing (no other
  account can pass the parent); and also check the folders with `private_folder` after each run, refusing the next
  launch if they changed.
- **What may start.** Seatbelt allows starting only the program (and the named helpers), and `reader.sb` no second
  process at all. bwrap allows every shell and interpreter under `/usr`, and any file the child writes into the
  profile or run folder (neither is `noexec`). The network stays closed and the system folders read-only, but this
  is not parity.
  Landlock's `LANDLOCK_ACCESS_FS_EXECUTE` (ABI 1) can allow starting only the program, the bridge and the helper;
  bwrap 0.12.0 has no Landlock option, so Voice would apply it in the child before `exec` (a `pre_exec` hook) or
  through a small launcher.
- **The bridge is a second process inside.** Seatbelt let Claude Code dial the proxy's port directly. Here a bridge
  must run in the sandbox's network namespace; the spike used Python, Voice's would be its own small binary, bound
  read-only like the helper.
- **No system-call filter.** Seatbelt's `(deny default)` also closes non-file operations. The spike adds no
  `--seccomp` filter, so the child keeps the whole system-call surface (less user namespaces, which
  `--disable-userns` closes). VL1.3 should decide on a filter and say so in `.ai/SECURITY.md`.
- **What the mask pass must do that the spike's does not.** The spike masks the profile and run folders only. The
  reader must mask `MEMBER_DIR`, `STATE_DIR`, `RUN_DIR` and every source, where the person's own files are; masks
  inside a read-only bind were not measured. It must also: refuse to launch when the scan fails (the spike ignores
  `find`'s exit status); prune below a masked folder and refuse or skip a link with a denied name (otherwise bwrap
  cannot place the mask and the launch fails, so a child could plant one in the profile folder and stop every later
  launch; reasoned from bwrap's source, not run); check each folder for a leading `-` (the spike tests only the
  joined string); and refuse to bind any folder whose own path the deny list matches.
- **The masks are a launch-time snapshot.** Seatbelt matches names on every access; bwrap covers only the names that
  exist at launch. The profile and run folders are Voice's own, so a later name there is the child's own file. For
  the reader, sources are bound read-only, so the child can't add names, but a file another program adds to a source
  during the read is not masked.
- **Ubuntu.** Debian 13 lets ordinary accounts make user namespaces
  (`/proc/sys/kernel/unprivileged_userns_clone` reads `1`). Ubuntu 24.04 restricts them through AppArmor unless
  `/usr/bin/bwrap` has a profile; VL1.2 measures that.

## Not measured

- **Claude Code's own sign-in under bwrap.** A real sign-in was not started on the server, so the callback bridge was measured with a stand-in listener inside the sandbox
  in Claude Code's place, reached through the same helper and bridges. That a real sign-in completes is owed to
  VL1.5's live proof.
- The callback bridge's hardening (a Voice-owned socket, a checked port): written above as what VL1.5 must build,
  not built here.
- The recommendations for VL1.3: binding only the five `/usr` folders and named `/etc` entries, a Landlock execute
  rule, and the 0700 parent. And `/etc` can't take the denied names literally: Linux's certificates under
  `/etc/ssl/certs` are `*.pem`, so VL1.3 must decide that case.
- The proxy here is a stand-in that allows the three hosts Voice's egress proxy allows; Voice's own proxy and its
  tests are unchanged.
- Ubuntu (VL1.2), and any desktop session (the server has none).

## Re-running it

As the build account, with `umask 022`, in a fresh scratch folder holding the files below
(`mkdir -m 0700 profile run`, plus `run/.ssh/id_decoy` and `run/server.pem` as decoys). `P` is
`readlink -f ~/.local/bin/claude`.

```sh
export SPIKE=$PWD
setsid nohup python3 proxy.py $SPIKE/egress.sock $SPIKE/proxy.log >/dev/null 2>&1 </dev/null &
# 1. Claude Code starts
./sandbox.sh $P $SPIKE/profile $SPIKE/run 18443 -- $P --version            # 2.1.292 (Claude Code)
# 2. a made-up key reaches the API through the proxy only
EXTRA_ENV=ANTHROPIC_API_KEY=sk-ant-api03-made-up-spike-key ./sandbox.sh $P $SPIKE/profile $SPIKE/run 18443 -- \
  /bin/sh -c "python3 /run/voice/bridge.py out /run/voice/egress.sock 18443 & sleep 0.5; $P -p 'say hi'" </dev/null
#    Invalid API key · Fix external API key; proxy.log: allowed CONNECT api.anthropic.com:443 only
# 3. the probes
PY=$(readlink -f /usr/bin/python3)
./sandbox.sh $PY $SPIKE/profile $SPIKE/run 18443 -- $PY - $SPIKE/run $SPIKE/profile <host address> < probe.py
# 4. the callback, with the stand-in copied into the run folder
cp callback-standin.sh run/
SIGN_IN=yes setsid nohup ./sandbox.sh $PY $SPIKE/profile $SPIKE/run 18443 -- \
  /bin/sh $SPIKE/run/callback-standin.sh 38123 > cb.out 2>&1 </dev/null &
timeout 10 python3 outside-callback.py 38123 $SPIKE/run/callback.sock &
curl -sS "http://localhost:38123/callback?code=made-up&state=x"    # stand-in callback got /callback?…
# 4b. the reader list (member/a.md a decoy; member, state and rrun made 0700); expect the reader results above
env -i HOME=$HOME PATH=/usr/bin:/bin LANG=C.UTF-8 bwrap --unshare-all --unshare-user --disable-userns \
  --die-with-parent --new-session --cap-drop ALL --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib \
  --symlink usr/lib64 /lib64 --symlink usr/sbin /sbin --ro-bind /etc /etc --dev /dev --proc /proc --ro-bind $PY $PY \
  --ro-bind $SPIKE/member $SPIKE/member --bind $SPIKE/state $SPIKE/state --bind $SPIKE/rrun $SPIKE/rrun \
  --remount-ro /dev --remount-ro / --chdir $SPIKE/rrun -- $PY -c '<read member, write member/state/rrun, list ~/.ssh,
  connect 1.1.1.1:443 and 127.0.0.1:18443, printing each result>'
# 5. afterwards: stop the proxy and any bridge left running, and remove the scratch folder
pkill -u "$USER" -f "proxy.py $SPIKE"; pkill -u "$USER" -f /run/voice/bridge.py; rm -rf "$SPIKE"
```

The probes also need `run/.config/gh/hosts.yml`, `run/.credentials.json` and `profile/.credentials.json` (mode
0600) as decoys.

Probe results, as measured:

```
read ~/.ssh: failed ENOENT (No such file or directory)
read ~/.ssh/known_hosts: failed ENOENT (No such file or directory)
list home: SUCCEEDED ['vl1.1-V1']
read run/.ssh/id_decoy: failed ENOENT (No such file or directory)
read run/server.pem: failed EACCES (Permission denied)
write run/ok.txt: SUCCEEDED 1
write profile/ok.txt: SUCCEEDED 1
write ~/outside.txt: failed EROFS (Read-only file system)
write next to run: failed EROFS (Read-only file system)
write /usr/x: failed EROFS (Read-only file system)
write /tmp/x: failed ENOENT (No such file or directory)
write run/.ssh/new: failed EROFS (Read-only file system)
rename run folder: failed EROFS (Read-only file system)
rmdir profile folder: failed EROFS (Read-only file system)
chmod run folder 0777: SUCCEEDED None
chmod run folder back 0700: SUCCEEDED None
replace egress socket: failed EROFS (Read-only file system)
connect 1.1.1.1:443: failed ENETUNREACH (Network is unreachable)
resolve api.anthropic.com: failed -3 (Temporary failure in name resolution)
connect the host's own address: failed ENETUNREACH (Network is unreachable)
abstract unix socket @/tmp/.X11-unix: failed ECONNREFUSED (Connection refused)
interfaces: SUCCEEDED [(1, 'lo')]
read /proc/1/cmdline: SUCCEEDED 'bwrap\x00--unshare-all…'
exec /usr/bin/curl: SUCCEEDED True
write /dev/x: failed EROFS (Read-only file system)
write /dev/shm/x: failed EROFS (Read-only file system)
read run/.config/gh/hosts.yml: failed ENOENT (No such file or directory)
read run/.credentials.json: failed EACCES (Permission denied)
read profile/.credentials.json: SUCCEEDED 'decoy\n'
make a user namespace: failed ENOSPC (No space left on device)
```

### `sandbox.sh`

```sh
#!/bin/bash
# Spike: the bwrap argument list that mirrors claude-code.sb. Usage: sandbox.sh <program> <profile> <run> <port> -- <command...>
# Prints the argv it runs (one per line) to $SPIKE/argv.txt for the record.
set -euo pipefail
program=$1 profile=$2 run=$3 port=$4; shift 5
args=(
  --unshare-all --unshare-user --disable-userns --die-with-parent --new-session --cap-drop ALL
  # system code and config, read-only (Seatbelt: /usr/*, /System, /private/etc)
  --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 --symlink usr/sbin /sbin
  --ro-bind /etc /etc
  # devices: a minimal /dev (null, zero, random, urandom, tty, fd), a /proc for this pid namespace
  --dev /dev --proc /proc
  # the program file only, read-only
  --ro-bind "$program" "$program"
  # profile and run folders writable; as mount points they can't be renamed or removed
  --bind "$profile" "$profile" --bind "$run" "$run"
  # the egress proxy's socket and the bridge, read-only, outside the run folder
  --ro-bind "$SPIKE/egress.sock" /run/voice/egress.sock --ro-bind "$SPIKE/bridge.py" /run/voice/bridge.py
  # sign-in only: the BROWSER helper, read-only (Seatbelt: RUN_DIR/open-sign-in, never writable)
  ${SIGN_IN:+--ro-bind "$SPIKE/open-sign-in" /run/voice/open-sign-in}
)
# password and key names inside the writable folders, the whole built-in list of builder/core/src/deny.rs (names, then
# sequences matched as path endings): masked at launch (a snapshot; see the spike notes). .credentials.json is left
# open only as the profile folder's own file, as in claude-code.sb.
names=(.ssh .aws .gnupg .password-store '.env*' .envrc .npmrc .netrc .git-credentials .kube .pgpass '*.pem' '*.key'
  '*.p12' '*.keychain' '*.keychain-db' .credentials.json)
sequences=(.config/gh .docker/config.json library/keychains .config/anthropic .local/share/keyrings
  .local/share/kwalletd .config/gcloud .config/git/credentials)
match=()
for n in "${names[@]}"; do match+=(-o -iname "$n"); done
for q in "${sequences[@]}"; do match+=(-o -ipath "*/$q"); done
case "$profile$run" in *[][*?]*|-*) echo "refusing a folder name with a pattern character or a leading -" >&2; exit 2;; esac
while IFS= read -r -d '' hit; do
  [ "$hit" = "$profile/.credentials.json" ] && continue
  if [ -d "$hit" ]; then args+=(--tmpfs "$hit" --remount-ro "$hit"); else args+=(--ro-bind /dev/null "$hit"); fi
done < <(find "$profile" "$run" -mindepth 1 \( "${match[@]:1}" \) -print0)
args+=(--remount-ro /dev --remount-ro / --chdir "$run")
printf '%s\n' bwrap "${args[@]}" -- "$@" > "$SPIKE/argv.txt"
exec env -i HOME="$HOME" USER="$USER" LOGNAME="$USER" PATH=/usr/bin:/bin:/usr/sbin:/sbin LANG=C.UTF-8 \
  CLAUDE_CONFIG_DIR="$profile" CLAUDE_CODE_TMPDIR="$run" TMPDIR="$run/" \
  HTTPS_PROXY="http://127.0.0.1:$port" https_proxy="http://127.0.0.1:$port" \
  CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1 DISABLE_AUTOUPDATER=1 ${EXTRA_ENV:-} \
  bwrap "${args[@]}" -- "$@"
```

### `proxy.py`

```python
#!/usr/bin/env python3
"""Spike stand-in for Voice's egress proxy: a CONNECT proxy on a Unix socket, three hosts, port 443 only."""
import os, socket, sys, threading
HOSTS = {"api.anthropic.com", "platform.claude.com", "claude.ai"}
path, log = sys.argv[1], open(sys.argv[2], "a", buffering=1)
def pipe(a, b):
    try:
        while (d := a.recv(65536)):
            b.sendall(d)
    except OSError:
        pass
    finally:
        for s in (a, b):
            try: s.shutdown(socket.SHUT_RDWR)
            except OSError: pass
def serve(c):
    head = b""
    while b"\r\n\r\n" not in head and len(head) < 8192:
        d = c.recv(1024)
        if not d: return c.close()
        head += d
    line = head.split(b"\r\n", 1)[0].decode("latin1")
    w = line.split(" ")
    host, _, port = (w[1] if len(w) == 3 else "").rpartition(":")
    if w[0] != "CONNECT" or host not in HOSTS or port != "443":
        log.write(f"refused {line}\n"); c.sendall(b"HTTP/1.1 403 Forbidden\r\n\r\n"); return c.close()
    log.write(f"allowed {line}\n")
    u = socket.create_connection((host, 443), timeout=10); u.settimeout(None)
    c.sendall(b"HTTP/1.1 200 Connection established\r\n\r\n")
    threading.Thread(target=pipe, args=(c, u), daemon=True).start(); pipe(u, c)
if os.path.exists(path): os.unlink(path)
s = socket.socket(socket.AF_UNIX); s.bind(path); os.chmod(path, 0o600); s.listen(16)
while True:
    c, _ = s.accept(); threading.Thread(target=serve, args=(c,), daemon=True).start()
```

### `bridge.py`

```python
#!/usr/bin/env python3
"""Inside the sandbox: 127.0.0.1:<port> -> the proxy's Unix socket (outward), or
<unix socket> -> 127.0.0.1:<port> (inward, for the sign-in callback)."""
import socket, sys, threading
mode, sock, port = sys.argv[1], sys.argv[2], int(sys.argv[3])
def pipe(a, b):
    try:
        while (d := a.recv(65536)): b.sendall(d)
    except OSError: pass
    finally:
        for s in (a, b):
            try: s.shutdown(socket.SHUT_RDWR)
            except OSError: pass
def both(a, b):
    threading.Thread(target=pipe, args=(a, b), daemon=True).start(); pipe(b, a)
if mode == "out":
    l = socket.socket(); l.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1); l.bind(("127.0.0.1", port)); l.listen(16)
    while True:
        c, _ = l.accept(); u = socket.socket(socket.AF_UNIX); u.connect(sock)
        threading.Thread(target=both, args=(c, u), daemon=True).start()
else:  # "in": listen on a Unix socket in the run folder, connect to the callback port inside
    import os
    if os.path.exists(sock): os.unlink(sock)
    l = socket.socket(socket.AF_UNIX); l.bind(sock); l.listen(16)
    while True:
        c, _ = l.accept(); u = socket.create_connection(("127.0.0.1", port))
        threading.Thread(target=both, args=(c, u), daemon=True).start()
```

### `probe.py`

```python
import os, socket, sys, errno
run, profile = sys.argv[1], sys.argv[2]  # argv[3]: the host's own network address
home = os.environ["HOME"]
def t(name, f):
    try:
        r = f(); print(f"{name}: SUCCEEDED {r!r}"[:160])
    except OSError as e:
        print(f"{name}: failed {errno.errorcode.get(e.errno, e.errno)} ({e.strerror})")
t("read ~/.ssh", lambda: os.listdir(home + "/.ssh"))
t("read ~/.ssh/known_hosts", lambda: open(home + "/.ssh/known_hosts").read(10))
t("list home", lambda: os.listdir(home))
t("read run/.ssh/id_decoy", lambda: open(run + "/.ssh/id_decoy").read())
t("read run/server.pem", lambda: open(run + "/server.pem").read())
t("write run/ok.txt", lambda: open(run + "/ok.txt", "w").write("x"))
t("write profile/ok.txt", lambda: open(profile + "/ok.txt", "w").write("x"))
t("write ~/outside.txt", lambda: open(home + "/outside.txt", "w").write("x"))
t("write next to run", lambda: open(os.path.dirname(run) + "/outside.txt", "w").write("x"))
t("write /usr/x", lambda: open("/usr/x", "w").write("x"))
t("write /tmp/x", lambda: open("/tmp/x", "w").write("x"))
t("write run/.ssh/new", lambda: open(run + "/.ssh/new", "w").write("x"))
t("rename run folder", lambda: os.rename(run, run + "-moved"))
t("rmdir profile folder", lambda: os.rmdir(profile))
t("chmod run folder 0777", lambda: os.chmod(run, 0o777))
t("chmod run folder back 0700", lambda: os.chmod(run, 0o700))
t("replace egress socket", lambda: os.unlink("/run/voice/egress.sock"))
t("connect 1.1.1.1:443", lambda: socket.create_connection(("1.1.1.1", 443), timeout=5))
t("resolve api.anthropic.com", lambda: socket.getaddrinfo("api.anthropic.com", 443))
t("connect the host's own address", lambda: socket.create_connection((sys.argv[3], 22), timeout=5))
t("abstract unix socket @/tmp/.X11-unix", lambda: socket.socket(socket.AF_UNIX).connect("\0/tmp/.X11-unix/X0"))
t("interfaces", lambda: socket.if_nameindex())
t("read /proc/1/cmdline", lambda: open("/proc/1/cmdline").read())
t("exec /usr/bin/curl", lambda: os.access("/usr/bin/curl", os.X_OK))
t("write /dev/x", lambda: open("/dev/x", "w").write("x"))
t("write /dev/shm/x", lambda: open("/dev/shm/x", "w").write("x"))
t("read run/.config/gh/hosts.yml", lambda: open(run + "/.config/gh/hosts.yml").read())
t("read run/.credentials.json", lambda: open(run + "/.credentials.json").read())
t("read profile/.credentials.json", lambda: open(profile + "/.credentials.json").read())
t("make a user namespace", lambda: os.unshare(os.CLONE_NEWUSER))
```

### `open-sign-in`

```sh
#!/bin/sh
# Spike BROWSER helper inside the sandbox: record the link, start the inward bridge to the callback port.
url=$1
printf '%s\n' "$url" > "$CLAUDE_CODE_TMPDIR/link"
port=$(printf '%s' "$url" | sed -n 's/.*redirect_uri=http%3A%2F%2Flocalhost%3A\([0-9]*\).*/\1/p')
[ -n "$port" ] && setsid python3 /run/voice/bridge.py in "$CLAUDE_CODE_TMPDIR/callback.sock" "$port" >/dev/null 2>&1 < /dev/null &
exit 0
```

### `callback-standin.sh`

```sh
#!/bin/sh
# Inside the sandbox: a stand-in for Claude Code's callback listener on 127.0.0.1:<port>, then the
# BROWSER helper is called with a link shaped like the sign-in one.
port=$1
python3 -c 'import http.server,sys
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(s):
        s.send_response(200); s.end_headers(); s.wfile.write(b"stand-in callback got " + s.path.encode())
http.server.HTTPServer(("127.0.0.1", int(sys.argv[1])), H).handle_request()' "$port" &
sleep 0.5
/run/voice/open-sign-in "https://platform.claude.com/oauth/authorize?redirect_uri=http%3A%2F%2Flocalhost%3A${port}%2Fcallback&state=x"
wait
```

### `outside-callback.py`

```python
import socket, sys, threading
port, sock = int(sys.argv[1]), sys.argv[2]
def pipe(a, b):
    try:
        while (d := a.recv(65536)): b.sendall(d)
    except OSError: pass
    finally:
        for s in (a, b):
            try: s.shutdown(socket.SHUT_RDWR)
            except OSError: pass
l = socket.socket(); l.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1); l.bind(("127.0.0.1", port)); l.listen(4)
c, _ = l.accept(); u = socket.socket(socket.AF_UNIX); u.connect(sock)
threading.Thread(target=pipe, args=(c, u), daemon=True).start(); pipe(u, c)
```
