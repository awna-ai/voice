# RU2.5 fix-up 1 — a real hidden start, and the review's should-fixes

Brief for Codex. Lane V, runner V1, 2026-12-02. Follows `plans/briefs/RU2.5-services-manifest.md` (read it first;
its decisions stand except where this brief changes them). Branch `lane-v1/RU2.5`, on top of `2a0e97cf`.

## Why

The Verifier found that `open -g -j` can't keep Voice hidden: Voice's main window is created visible (no
`"visible"` key in `builder/app/tauri.conf.json`), and at launch tao 0.37.1 (`src/platform_impl/macos/app_state.rs`,
`launched`) calls `makeKeyAndOrderFront` on every visible window and then
`activateIgnoringOtherApps(true)` (Tauri's default), which un-hides the app and steals focus. So "start opens Voice
hidden" needs the app's help. This fix-up touches the app crate; the first brief's "don't touch the app crate" no
longer holds for the files named here.

## Decisions (settled; do not re-decide)

1. **`builder/app/tauri.conf.json`:** the `main` window gains `"visible": false`. Nothing else in the file changes.
2. **`builder/app/src/lifecycle.rs`:** add
   - `pub const BACKGROUND_ARG: &str = "--background";`
   - `pub fn shows_window_at_launch<I, S>(args: I, keeps_running: bool) -> bool where I: IntoIterator<Item = S>,
     S: AsRef<std::ffi::OsStr>`: `false` only when `keeps_running` is true and some argument after the first
     (skip the program name) equals `BACKGROUND_ARG` exactly; otherwise `true`. Doc comment: Voice opens without its
     window only when it keeps running in the background, since elsewhere nothing could show the window again.
   - Unit tests for: no args → true; `--background` with keeps_running → false; `--background` without
     keeps_running → true; the program name itself being `--background` → true; a near miss (`--background=1`,
     `--BACKGROUND`) → true.
3. **`builder/app/src/main.rs`:**
   - At the top of `main`, before the builder:
     `let shows_window = lifecycle::shows_window_at_launch(std::env::args_os(), voice_api::KEEPS_RUNNING_IN_BACKGROUND);`
   - On macOS only, the builder chain gets `.activate_ignoring_other_apps(shows_window)` (the method is
     `#[cfg(target_os = "macos")]` in Tauri 2.12.0, `src/app.rs`). Build the builder into a `let builder = …;`, then
     `#[cfg(target_os = "macos")] let builder = builder.activate_ignoring_other_apps(shows_window);`, then continue
     with `.setup(…)`/`.invoke_handler(…)`/`.build(…)` as today (keep the existing order of the other calls).
   - In `.setup(|app| { … })` (rename `_` to `app`), before the Radio line: when `shows_window`, get
     `app.get_webview_window(lifecycle::MAIN_WINDOW)` and call `show()` then `set_focus()`, printing
     `Voice couldn't show its window: {error}` with `eprintln!` for the first error (same sentence as the Reopen arm).
     When not `shows_window`, do nothing: the window stays invisible and the Dock's Reopen arm (unchanged) shows it.
     `use tauri::Manager;` where needed, with no unused import on any platform.
4. **`builder/api/src/services.rs`:**
   - `System::open_hidden` runs `/usr/bin/open -g -j <bundle> --args --background`. Add `pub const BACKGROUND_ARG:
     &str = "--background";` in `services.rs` too, with a comment that it must equal the app's
     `lifecycle::BACKGROUND_ARG`; `builder/app/tests/lockdown.rs` checks both sources hold the same literal (point 6).
   - `System::terminate` refuses `pid <= 0` with an `InvalidInput` error before calling `kill`.
   - `stop_with` signals every pid before deciding: collect whether any `terminate` failed (other than ESRCH), and
     return the quit failure after the loop if one did.
   - The timeout sentence is built from `wait`: `Voice didn't quit within {n} seconds. Quit it from its menu
     instead.` with `n = wait.as_secs()` (the CLI still passes 10, so the text is unchanged).
5. **Tests in `builder/api/src/services/tests.rs`:**
   - `install_in` refuses a `services.d` at `0o775` (group-writable) with the same `writable by other people`
     message, beside the existing `0o777` case.
   - `stop_with` with pids 11 and 12 where terminating 11 fails: 12 is still terminated, and the result is the quit
     failure.
   - The fake `Processes` records the bundle passed to `open_hidden`; no change in what it asserts.
   - A macOS-only test that `System.terminate(0)` and `System.terminate(-1)` return an error (they must never reach
     `kill`).
6. **`builder/app/tests/lockdown.rs`**, one new test `background_start_keeps_the_window_hidden`, in the style of
   `closing_the_window_hides_it_where_voice_keeps_running`: `tauri.conf.json`'s main window has `"visible": false`;
   `src/main.rs` contains `lifecycle::shows_window_at_launch(`, `.activate_ignoring_other_apps(shows_window)` and
   `set_focus()`; and `../api/src/services.rs` and `src/lifecycle.rs` both contain `"--background"`.

## Tests first

Watch each new test go red before its code: the lifecycle unit tests, the lockdown test, the 0o775 case, the
signal-every-pid case and the `terminate(0)` case.

## Run (the machine is loaded: at most 2 test workers)

- `cargo fmt --check`
- `cargo test --locked -p voice-app -- --test-threads=2`
- `cargo test --locked -p voice-api services -- --test-threads=2`
- `cargo test --locked -p voice-cli --test services -- --test-threads=2`
- `cargo clippy -p voice-app -p voice-api -p voice-cli --all-targets --locked -- -D warnings`

## Don'ts

- No new dependency, no Tauri plugin, no change to the activation policy, the capabilities or the command list.
- Don't commit; leave changes in the working tree. Don't touch `.ai/**` or `plans/**`.
- No real names, fixed home paths or other products' names.

## Report

One line per file changed, the red you saw for each new test, and the last output line of each command above.
