# RU2.5 — Voice's services manifest

Brief for Codex. Lane V, runner V1, 2026-12-02. Card `Oraura9f` on the Persona Builder board. Spec: plan RU § RU2.5
(approved 2026-11-20) and its approved mock (the Services page's Voice card: rows **Assistant host** and **Weekly
learning**, grouped under **Voice**).

## Goal

Other apps on a Mac list the background services each installed product runs by reading one TOML file per product
in `~/.config/awna/services.d/`. Voice's installer writes `voice.toml` there, naming one provider command,
`<voice> services --json`. That command prints two rows, each with its own on and off command:

- **Assistant host**: on is `voice service start` (opens Voice hidden), off is `voice service stop` (quits it).
- **Weekly learning**: on is `voice growth resume`, off is `voice growth pause` (both already exist, RU2.6b).

Removing Voice removes the file (`voice services uninstall`, named in the install guide's removal steps).

## The contract (fixed by the reader; do not change it)

The reader skips a manifest file that is not a regular file, is over 64 KiB, is not owned by the current user, or is
group- or world-writable, and skips the whole folder when the folder is any of those (it follows a symlinked folder,
then checks the folder it reaches). A provider manifest is:

```toml
product = "Voice"

[provider]
argv = ["/absolute/path/to/voice", "services", "--json"]
```

`argv[0]` must be an absolute path (or start `~/`; Voice always writes an absolute one). The provider prints one line
of JSON, exactly this shape:

```json
{"services":[{"id":"…","name":"…","group":"…","state":"…","logs":[],"on":["…"],"off":["…"]}]}
```

`state` is one of `running|on|off|paused|finishing`; `on` and `off` are argv arrays the reader runs as given; there is
an optional `stop` field Voice never sends.

## Read first

- `AGENTS.md`, `CONTRIBUTING.md`, `.ai/PROJECT.md`, `.ai/SECURITY.md`. Public repo: no real people, no fixed paths,
  invented fixtures only. Never name any other product in Voice's code, text or comments: say "other apps".
- Skills: `~/.codex/skills/tdd-skill/SKILL.md` (red first), `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/plain-language/SKILL.md`, `~/.codex/skills/security-and-hardening/SKILL.md`.
- `builder/api/src/weekly.rs` (`pause`, `resume`, `paused_in`, the `Failure` it returns and how it finds `HOME`),
  `builder/api/src/radio.rs` and `builder/api/src/radio/tests.rs` (module-with-tests layout to copy),
  `builder/api/src/lib.rs`, `builder/api/src/dto.rs` (`Failure { message }`).
- `builder/cli/src/main.rs` (the `Command` enum and `run`), `builder/cli/src/growth.rs` (how a subcommand prints a
  sentence and exits), `builder/cli/tests/growth.rs` and `builder/cli/tests/common/` (the `Fixture` and `run` helpers).
- `builder/install/install.sh`, `builder/install/How to install.txt`, `tests/mac_install_test.sh`.

## Decisions (settled; do not re-decide)

### 1. New module `builder/api/src/services.rs` (`pub mod services;` in `lib.rs`), tests in `builder/api/src/services/tests.rs`

Constants: `pub const FILE: &str = "voice.toml";`, row ids `voice.host` and `voice.weekly-learning`, names
`Assistant host` and `Weekly learning`, group `Voice`.

- `pub fn services_dir(home: &Path) -> PathBuf` → `home/.config/awna/services.d`.
- `pub fn manifest_text(voice: &Path) -> Result<String, Failure>`: refuses (a `Failure` with a plain sentence) a path
  that is not absolute, not UTF-8, or holds any `char::is_control` character. Otherwise returns exactly:

  ```
  # Written by Voice's installer. To remove it: voice services uninstall
  product = "Voice"

  [provider]
  argv = ["<voice>", "services", "--json"]
  ```

  with `<voice>` written as a TOML basic string: `\` becomes `\\` and `"` becomes `\"`; nothing else changes. One
  trailing newline. Write a small private `toml_string(&str) -> String` for this; no new dependency.
- `pub fn install_in(home: &Path, voice: &Path) -> Result<PathBuf, Failure>`, returns the file's path:
  1. Build the text first (so a bad path writes nothing).
  2. `fs::DirBuilder::new().recursive(true).mode(0o755).create(services_dir(home))`.
  3. `fs::metadata` of the folder (follows a symlink, as the reader does): refuse unless it is a directory owned by
     `libc::getuid()` with neither `0o020` nor `0o002` set.
  4. Write the text to a temp file in that folder, named `.voice.toml.<pid>.tmp`, opened with
     `create_new(true)` and mode `0o644`; `write_all`, `sync_all`, then `fs::rename` onto `voice.toml` (the rename
     replaces whatever is there, a symlink included, without following it). Remove the temp file on any error after it
     was created. After the rename, check the file's `symlink_metadata` is a regular file with neither `0o020` nor
     `0o002` set, and refuse otherwise (the open mode plus the user's umask gives at most `0o644`).
  - Every refusal is one `Failure` whose message starts `Voice couldn't write its services file` and says what to
    check, for example `Voice couldn't write its services file: ~/.config/awna/services.d is writable by other
    people. Remove their write access, then try again.` Show the folder with `~/` in place of the home folder.
- `pub fn uninstall_in(home: &Path) -> Result<bool, Failure>`: `fs::remove_file(services_dir(home).join(FILE))`;
  `Ok(true)` when removed, `Ok(false)` when it was not there (`NotFound`), else a `Failure` starting `Voice couldn't
  remove its services file`. Never removes the folder.
- `#[derive(Serialize)] pub struct Services { pub services: Vec<Row> }` and
  `#[derive(Serialize)] pub struct Row { pub id: &'static str, pub name: &'static str, pub group: &'static str,
  pub state: &'static str, pub logs: Vec<String>, pub on: Vec<String>, pub off: Vec<String> }` (field order as written;
  no `stop`).
- `pub fn rows(voice: &Path, host_running: bool, learning_paused: bool) -> Services`: the host row first (state
  `running` or `off`; on `[voice, "service", "start"]`; off `[voice, "service", "stop"]`), then weekly learning (state
  `paused` or `on`; on `[voice, "growth", "resume"]`; off `[voice, "growth", "pause"]`). `logs` is empty for both.
  `voice` is written with `to_string_lossy` (the CLI has already canonicalised it).

### 2. Voice's app and its process (same module)

- `pub struct App { pub bundle: PathBuf, pub executable: PathBuf }`.
- `pub fn app_of(voice: &Path) -> Option<App>`: `voice` is canonicalised by the caller. Returns `Some` only when its
  parent is a folder named `MacOS` whose parent is `Contents` whose parent's name ends `.app`, and
  `Contents/Info.plist` is a regular file. The executable is `Contents/MacOS/<CFBundleExecutable>`, read by running
  `/usr/libexec/PlistBuddy -c "Print :CFBundleExecutable" <Info.plist>` (argv, never a shell; the installer and
  updater read it the same way): its trimmed output must be non-empty and hold no `/`, else `None`. Off macOS
  (`#[cfg(not(target_os = "macos"))]`) it always returns `None`.
- A seam trait, so tests never touch real processes:

  ```rust
  pub trait Processes {
      /// Process ids of this user's processes whose kernel executable path is exactly `executable`.
      fn find(&self, executable: &Path) -> std::io::Result<Vec<i32>>;
      fn terminate(&self, pid: i32) -> std::io::Result<()>;
      fn open_hidden(&self, bundle: &Path) -> std::io::Result<()>;
      fn sleep(&self, how_long: Duration);
  }
  ```

- `pub struct System;` implements it on macOS only:
  - `find`: `libc::proc_listallpids` (call once with a null buffer for the count, allocate count + 64, call again),
    then for each pid `libc::proc_pidpath` into a `PROC_PIDPATHINFO_MAXSIZE` buffer and `libc::proc_pidinfo(pid,
    PROC_PIDTBSDINFO, 0, &mut proc_bsdinfo, size)`; keep a pid only when the path equals `executable` byte for byte
    and `pbi_uid == libc::getuid()`. A pid whose path or info can't be read (it ended, or isn't ours) is skipped,
    never an error. Each `unsafe` block gets a `// SAFETY:` line, as in `weekly.rs`.
  - `terminate`: `libc::kill(pid, libc::SIGTERM)`; `ESRCH` counts as success.
  - `open_hidden`: `Command::new("/usr/bin/open").args(["-g", "-j"]).arg(bundle)` with null stdin, stdout and
    stderr; a non-zero exit is an error.
  - `sleep`: `std::thread::sleep`.
  Off macOS, `System` exists but `find` returns an empty list and the other three return an `Unsupported` error.
- `pub enum Started { AlreadyRunning, Started }` and `pub fn start_with(p: &dyn Processes, app: &App) ->
  Result<Started, Failure>`: if `find` returns any pid, `AlreadyRunning` and nothing is opened (opening a running app
  would show its window); else `open_hidden(bundle)` → `Started`. A `find` or `open_hidden` error → `Failure("Voice
  couldn't start. Open it from your Applications folder instead.")`.
- `pub enum Stopped { NotRunning, Stopped }` and `pub fn stop_with(p: &dyn Processes, app: &App, wait: Duration,
  poll: Duration) -> Result<Stopped, Failure>`: no pid → `NotRunning`; else `terminate` each pid, then re-`find` every
  `poll` until none is left (`Stopped`) or `wait` has passed in total sleeps (`Failure("Voice didn't quit within 10
  seconds. Quit it from its menu instead.")`). A `terminate` error other than ESRCH → `Failure("Voice couldn't quit.
  Quit it from its menu instead.")`. The CLI passes `wait` 10 s and `poll` 100 ms.
- `pub fn host_running(p: &dyn Processes, app: Option<&App>) -> bool`: `false` for `None` or a `find` error.

### 3. The CLI (`builder/cli/src/services.rs`, declared in `main.rs`)

Two new top-level commands in the `Command` enum, next to `Growth`:

- `Services` — doc `/// The background services Voice runs on this computer, for other apps to list`:
  `#[command(args_conflicts_with_subcommands = true)] Services { #[arg(long)] json: bool, #[command(subcommand)]
  command: Option<ServicesCommand> }` with `ServicesCommand::Install` (doc `/// Write the file that lets other apps
  list Voice's background services`) and `ServicesCommand::Uninstall` (doc `/// Remove that file`).
  - No subcommand: `voice` = `std::env::current_exe()` then `fs::canonicalize`; home = `$HOME` (non-empty, else exit 1
    with `Voice couldn't find your home folder.`); `rows(&voice, host_running(&System, app_of(&voice).as_ref()),
    voice_api::weekly::paused_in(&home))`. With `--json` print `serde_json::to_string` of it on one line; without,
    print one line per row, `Assistant host: running` / `Weekly learning: on`. Exit 0.
  - `Install`: `install_in(&home, &voice)`; print `Other apps can now list Voice's background services: <path with
    ~/>`; exit 0. A `Failure` prints its message to stderr, exit 1.
  - `Uninstall`: print `Removed Voice's services file.` or `Voice's services file wasn't there.`; exit 0, or the
    `Failure` on stderr, exit 1.
- `Service` — doc `/// Start or stop Voice in the background`: `Service { command: ServiceCommand }` with `Start`
  (doc `/// Open Voice without showing its window`) and `Stop` (doc `/// Quit Voice`).
  - Both first need `app_of(&voice)`; `None` → stderr `This voice isn't inside Voice's app, so it can't start or stop
    Voice. Use the one in Voice.app/Contents/MacOS.`, exit 1.
  - `Start` prints `Voice is already running.` or `Voice is running in the background.`; `Stop` prints `Voice isn't
    running.` or `Voice has quit.`; exit 0. A `Failure` prints to stderr, exit 1.

### 4. The installer and the guide

- `builder/install/install.sh`, straight after the Radio block and before `open`:

  ```bash
  # Lets other apps list Voice's background services. Voice works without it: its failure never fails this install.
  if ! "$installed/Contents/MacOS/voice" services install; then
    echo "Voice is installed. To let other apps list its background services, run: $installed/Contents/MacOS/voice services install" >&2
  fi
  ```

- `builder/install/How to install.txt`, removal step 2 becomes: `2. Quit Voice, then turn Radio off for it and remove
  its services file: in Terminal, type` / `~/Applications/Voice.app/Contents/MacOS/radio uninstall --app voice` /
  `then press Return, then type` / `~/Applications/Voice.app/Contents/MacOS/voice services uninstall` / `and press
  Return.` Keep the file's line wrapping style.

## Tests first (watch each go red before the code)

`builder/api/src/services/tests.rs` (no `tempfile` crate here: make scratch folders the way `radio/tests.rs`'s
`Scratch` does, and a fake `Processes` with `RefCell` state recording calls):

- `manifest_text` gives the exact text above for `/tmp/x/Voice.app/Contents/MacOS/voice`; escapes a path holding `"`
  and `\`; refuses a relative path and a path with `\n`.
- `install_in` into a temp home: creates `services.d`, the file reads back byte for byte as `manifest_text`, mode has no
  `0o022` bits, folder mode has no `0o022` bits, no `.tmp` file is left; a second install replaces the file; an
  existing `voice.toml` symlink is replaced by a regular file and its target is untouched; a `services.d` set to
  `0o777` is refused with the `writable by other people` message and no file is written; a relative voice path writes
  nothing (the folder is not even created).
- `uninstall_in`: removes the file and returns true; returns false when absent; leaves other `.toml` files alone.
- `rows`: `serde_json::to_string` equals the exact expected line for both state combinations (write the four strings
  out in full).
- `app_of`: a temp `Voice.app/Contents/{Info.plist,MacOS/voice,MacOS/voice-app}` with an invented XML plist naming
  `voice-app` → `Some` with that executable (macOS only, `#[cfg(target_os = "macos")]`); `None` for a binary not under
  `.app/Contents/MacOS`, for a missing plist, and for a plist whose `CFBundleExecutable` holds `/`.
- `start_with`: running → `AlreadyRunning` and `open_hidden` never called; not running → `open_hidden` called once
  with the bundle; `open_hidden` error → the start failure message.
- `stop_with`: not running → `NotRunning`, nothing terminated; running pids 11 and 12 → both terminated, then gone
  after two polls → `Stopped`; never gone → the 10-second failure after exactly `wait / poll` sleeps; `terminate`
  error → the quit failure.
- `System::find` (macOS only): finds the test process itself by `std::env::current_exe()` canonicalised (its own pid
  is in the list) and finds nothing for a path that doesn't exist.

`builder/cli/tests/services.rs` (the binary is not inside an app, which is what these exercise):

- `voice services --json` with `HOME` at a temp folder: exit 0, one line, parses as JSON; `services[0]` is the host
  row with state `off` and `on`/`off` argv starting with the canonical path of the `voice` binary under test;
  `services[1]` is weekly learning, state `on`; after `voice growth pause` it is `paused`.
- `voice services` (no flag) prints the two plain lines.
- `voice services install` writes `HOME/.config/awna/services.d/voice.toml` whose `argv` line names the canonical
  binary path, prints the `~/` sentence, exit 0; `voice services uninstall` removes it and prints `Removed Voice's
  services file.`; a second uninstall prints `Voice's services file wasn't there.`
- `voice services --json install` is a usage error (exit 2).
- `voice service start` and `voice service stop` exit 1 with the `isn't inside Voice's app` sentence and start
  nothing.

`tests/mac_install_test.sh`: the happy-path case asserts `voice-ran` lists the installed `voice` run with `radio
install` and then with `services install`, in that order; the case with `FAKE_VOICE_EXIT` set still installs, exits
0, and its stderr holds both the Radio sentence and the services sentence.

## Run (this machine is loaded: at most 2 test workers)

- `cargo fmt --check`
- `cargo test --locked -p voice-api services -- --test-threads=2`
- `cargo test --locked -p voice-cli --test services --test growth -- --test-threads=2`
- `bash tests/mac_install_test.sh`
- `cargo clippy -p voice-api -p voice-cli --all-targets --locked -- -D warnings`
- `shellcheck builder/install/install.sh tests/mac_install_test.sh`

## Don'ts

- No new dependency (no `toml`, no `plist`, no `sysinfo`). No environment-variable seam in production code.
- Never run a shell; every external program is an absolute path with argv.
- Don't touch the app crate, the UI, `weekly.rs`'s behaviour, or the parity table (these are CLI-only commands).
- Don't commit; leave changes in the working tree. Don't touch `.ai/**` or `plans/**`.
- No real names, no fixed home paths, and no other product's name in code, tests, comments or text.

## Report

One line per file changed, the red you saw for each new test, and the final output line of each command above.
