# Voice screens

`@voice/screens` is the app's Vue screens as a source package that another app can mount.
It uses Tabler's CSS and a host-provided `Backend` for the app's commands.

The screens so far: assistants, a new one, suggested roles, managing roles and taste notes, permission, connect Claude, your history, build and the interview, the report and review, panels, save a copy, turn it on, the claude.ai files, your skills, what your assistant may read and its log, forget, asking one assistant a question, and Radio.

Radio's screen is `radio-ui`, a package from `awna-ai/radio` pinned to a commit in `package.json`: install it only by
that `github:` line, since the npm name `radio-ui` is someone else's. When you move the pin, compare the list of
requests in Radio's README ("A screen for your app") with `SCREEN_OPS` in `builder/api/src/radio/screen.rs`.

Node and pnpm 11.5.3 or later are needed: earlier 11 releases can't read this folder's `allowBuilds`, and before 10.26
pnpm runs a git package's build script without asking. From the repo root, run the desktop app with:

```sh
pnpm -C builder/ui tauri dev
```

A host calls `provideBackend(backend)` in its parent component's setup, then mounts
`VoiceApp` as a child. It loads Tabler's CSS, then
`@voice/screens/theme.css` (the app's colours and readable form fields), and chooses its
theme by setting `data-bs-theme` to `light` or `dark` on `<html>`. The standalone app
provides the Tauri backend and follows the system's light or dark theme.

The webview never names a file or folder. A request carries an assistant's slug or an id the Rust
side handed out; Rust finds every path itself and opens every native picker itself. A host app must
keep the same rule.

Run the screens' checks from the repo root:

```sh
pnpm -C builder/ui typecheck
pnpm -C builder/ui test
pnpm -C builder/ui build
```

The types in `src/types/generated/` come from `cargo test`; never edit them by hand.
