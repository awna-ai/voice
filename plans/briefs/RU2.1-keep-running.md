# RU2.1 — Voice keeps running after its window closes

Brief for Codex. Lane V, runner V1, 2026-12-02. Card `6LYN6gjj` on the Persona Builder board. Spec: plan RU
§ RU2.1 (approved 2026-11-20) and its approved Voice mock (`pages/voice/assistants.html`).

## Goal

On macOS, closing Voice's window hides it instead of quitting, so Voice keeps running (macOS 27 then lists it as
running in the background, with **Stop Running in Background** in the Dock menu). Clicking the Dock icon shows the
window again. Quit Voice (Cmd-Q, from Tauri's default macOS menu) still ends it. The Assistants page carries the
mock's note. On Windows and Linux nothing changes: closing the window quits, as today, because there is no Dock to
bring the window back and Voice has no tray icon.

## Read first

- `AGENTS.md`, `CONTRIBUTING.md`, `.ai/PROJECT.md` (public repo: no real people, no fixed paths, invented fixtures).
- Skills: `~/.codex/skills/tdd-skill/SKILL.md` (red first, then green), `~/.codex/skills/frontend/SKILL.md`,
  `~/.codex/skills/plain-language/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`.
- `builder/app/src/main.rs`, `builder/app/tests/lockdown.rs`, `builder/api/src/lib.rs` (`app_info`),
  `builder/api/src/dto.rs` (`AppInfo`), `builder/ui/src/screens/Assistants.vue` and `Assistants.test.ts`,
  `builder/ui/src/test-support.ts`.
- Tauri 2.12.0's own source for the APIs used (in `~/.cargo/registry/src/*/tauri-2.12.0/`): `Builder::on_window_event`,
  `WindowEvent::CloseRequested { api, .. }` with `api.prevent_close()`, and `RunEvent::Reopen { has_visible_windows, .. }`
  (macOS only, `#[cfg(target_os = "macos")]`, `#[non_exhaustive]`). Tauri adds its default macOS menu (with Quit)
  because Voice sets no menu; keep it that way.

## Decisions (settled; do not re-decide)

1. **One source for "keeps running".** In `builder/api/src/lib.rs` add
   `pub const KEEPS_RUNNING_IN_BACKGROUND: bool = cfg!(target_os = "macos");` with a one-line doc comment saying why
   (macOS's Dock reopens the window; elsewhere nothing would). Both the app and `app_info` read this constant.
2. **The DTO.** `AppInfo` (`builder/api/src/dto.rs`) gains `pub keeps_running_in_background: bool` (serialised as
   `keepsRunningInBackground`). `app_info()` sets it from the constant. Regenerate
   `builder/ui/src/types/generated/AppInfo.ts` the way the repo does (`cargo test` writes it through ts-rs) and keep the
   generated file in the diff. Update every Rust or TypeScript place that builds an `AppInfo` (fixtures included).
3. **A pure decision module.** New `builder/app/src/lifecycle.rs`, declared `mod lifecycle;` in `main.rs`:
   - `pub const MAIN_WINDOW: &str = "main";` (the label in `tauri.conf.json`).
   - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum CloseAction { Hide, Close }`.
   - `pub fn on_close_requested(label: &str, keeps_running: bool) -> CloseAction`: `Hide` only when
     `keeps_running` and `label == MAIN_WINDOW`; otherwise `Close`.
   - `pub fn show_main_on_reopen(has_visible_windows: bool) -> bool`: `!has_visible_windows`. Mark it
     `#[cfg_attr(not(target_os = "macos"), allow(dead_code))]` since only macOS calls it.
   - Unit tests in the same file (`#[cfg(test)] mod tests`) cover every branch of both functions.
4. **The glue in `main.rs`**, kept thin:
   - Add `.on_window_event(...)` to the builder, after the `nav-guard` plugin and before `.setup(`. On
     `tauri::WindowEvent::CloseRequested { api, .. }`, when
     `lifecycle::on_close_requested(window.label(), voice_api::KEEPS_RUNNING_IN_BACKGROUND) == lifecycle::CloseAction::Hide`,
     call `api.prevent_close()` and then `window.hide()`; if `hide` returns an error, print
     `Voice couldn't hide its window: {error}` with `eprintln!` (the window then stays open, which is safe).
   - Change the `app.run` closure to a `match` on the event: keep the `tauri::RunEvent::Exit` arm exactly
     (`voice_api::claude_sign_in_shutdown(Duration::from_secs(1))`; the lockdown test reads that text), add a
     `#[cfg(target_os = "macos")] tauri::RunEvent::Reopen { has_visible_windows, .. }` arm that, when
     `lifecycle::show_main_on_reopen(has_visible_windows)`, gets `app.get_webview_window(lifecycle::MAIN_WINDOW)` and
     calls `unminimize()`, `show()` and `set_focus()` on it, printing `Voice couldn't show its window: {error}` for the
     first error; and `_ => {}`. Import `tauri::Manager` only where needed so no build has an unused import.
   - Do not change the command list, the setup hook, the capabilities, `tauri.conf.json` or `Cargo.toml`.
5. **The Assistants page note**, from the approved mock, directly under the `<h2>Your assistants</h2>`, shown only
   when `appInfo().keepsRunningInBackground` is true:
   `<div class="alert alert-info" role="note">Voice keeps your assistants available after you close its window. To
   stop it, right-click Voice in the Dock and choose <strong>Stop Running in Background</strong>.</div>`
   - `role="note"`, not the mock's `role="alert"`: it is a standing hint, and an alert role would make screen readers
     announce it on every visit. No icon: the UI loads no Tabler icon font.
   - Load it in `onMounted` alongside `listAssistants()`, independently: a failed `appInfo()` only leaves the note
     hidden (no error shown, nothing logged), and a failed `listAssistants()` still shows the note when `appInfo()` said
     true. Default the flag to `false` so nothing flashes on other systems.
   - `test-support.ts`: the default `appInfo` fake resolves `keepsRunningInBackground: false`.

## Tests first (watch each go red before the code)

- `builder/app/src/lifecycle.rs` unit tests: main + keeps running → `Hide`; main + not → `Close`; another label +
  keeps running → `Close`; reopen with no visible window → show; with one → don't.
- `builder/api`: a test that `app_info().keeps_running_in_background == cfg!(target_os = "macos")`.
- `builder/app/tests/lockdown.rs`: one new test, `closing_the_window_hides_it_where_voice_keeps_running`, reading
  `src/main.rs` like the neighbouring tests: it contains `.on_window_event(`, `api.prevent_close()`, `window.hide()`,
  `voice_api::KEEPS_RUNNING_IN_BACKGROUND`, `tauri::RunEvent::Reopen` and `lifecycle::show_main_on_reopen(`.
- `builder/ui/src/screens/Assistants.test.ts`: the note shows with the exact text above (and the bold
  "Stop Running in Background") when `keepsRunningInBackground` is true; is absent when it is false; is absent and the
  list still renders when `appInfo` rejects; and still shows when `listAssistants` rejects (with the existing error).
  Keep the existing tests passing unchanged in meaning.

## Run (this machine is loaded: use at most 2 test workers)

- `cargo fmt --check`
- `cargo test --locked -p voice-app -- --test-threads=2`
- `VOICE_REQUIRE_PARITY=1 cargo test --locked -p voice-api -- --test-threads=2`
- `cargo clippy -p voice-app -p voice-api --all-targets --locked -- -D warnings`
- `git status --porcelain -- builder/ui/src/types/generated` must list only `AppInfo.ts` as modified.
- `pnpm -C builder/ui typecheck` and `pnpm -C builder/ui test -- --maxWorkers=2`

## Don'ts

- No new dependency, no Tauri plugin, no tray icon, no change to the activation policy or the window config.
- Don't commit; leave the changes in the working tree. Don't touch `.ai/**` or `plans/**` (Claude writes those).
- No real names or paths in code, tests or comments.

## Report

One line per file changed, the red you saw for each new test, and the final output line of each command above.
