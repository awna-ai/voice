# voice: a kit for building AI assistants

An AI assistant built with this kit answers a decision the way its principal would, says how sure it
is, and hands the question back when it is the principal's. This repo is the kit: the member
template, the guided build, and the shared miners and their tests. It is public, so it holds no
member and no real person's data.

| Path | What | Test |
| --- | --- | --- |
| `crew/_template/` | Member template, filled by `bootstrap/install.sh --name <Name>` | `tests/crew_install_test.sh` |
| `bootstrap/` | The guided build (`PROMPT.md`) and its installer | `tests/crew_install_test.sh` |
| `scripts/ci-local.sh` | The gate: `--tier full` (default) runs everything; `--tier touched` runs the changed crates and their dependents plus the repo-wide scans, and falls back to full for anything it can't map; `--list` prints the steps | `tests/ci_local_test.sh` |
| `scripts/verify-main.sh` | Checks the remote's `main` with the full gate, moves `refs/green/main` on a pass, reruns a red once, and freezes releases with `refs/green/frozen` on a second red | `tests/verify_main_test.sh` |
| `scripts/release-check.sh` | Refuses a release of a commit that is not green, or any release while frozen | `tests/verify_main_test.sh` |
| `scripts/crew_decisions.py` | Mine, split, tally, label, score, record, privacy-check | `tests/crew_*_test.py` |
| `scripts/crew_documents.py` | Read text, Word and PDF inputs for the lens | `tests/crew_documents_test.py` |
| `scripts/crew_mail.py`, `crew_decisions.py sources` | Extra sources listed in `private.json`, each read only with a consent date: sent mail from an mbox, the live log, project folders reviewed file by file for the lens | `tests/crew_extra_sources_test.py` |
| `scripts/slack_mine.py`, `slack_select.py` | Optional Slack export miners, driven by `--config` | `tests/slack_*_test.py` |
| `scripts/crew_personas.py` | Optional decision cards, per-person models, blind backtests, panels | `tests/crew_personas_test.py` |
| `docs/spec/growth-loop.md` | The growth loop spec any persona app implements, with its JSON Schemas | `tests/growth_loop_spec_test.py`, `builder/grow/tests/` |
| `builder/core/` | The Voice core library (voice_core): the member format, roles (`facets.rs`), the dial, field packs, turning an assistant on and off in Claude Code, the claude.ai Project pack, forget, the template compiled in, the command an assistant's SKILL.md runs (`cli_command.rs`), where the app keeps assistants (`~/.claude/crew/<slug>/`), and the files it never opens (`deny.rs`) | `builder/core/src/`, `builder/core/tests/` |
| `crew/_fields/` | Field packs: starter decisions and words per kind of work | `builder/core/tests/` |
| `builder/cli/` | The `voice` command | `builder/cli/tests/` |
| `builder/save/` | Saving an assistant (voice_save): an existing repo, a private GitHub repo, or this computer only; GitHub sign-in, the computer's password store, git | `builder/save/tests/` |
| `builder/save/Cargo.toml` | The password store uses `awna-keystore` pinned at `awna-keystore-v0.2.2`; the kit owns the keyring path: Windows' Credential Manager and the Secret Service on Linux. It brings its own copy of `awna-run` 0.4.0, the same commit under its own tag; on a Mac both copies share one start lock | `builder/save/tests/keychain.rs`, `keychain_inheritance.rs`, the cross-target checks in `ci-local.sh` |
| `builder/ingest/` | Reading histories into the corpus (voice_ingest): the privacy filters, the privacy check, mining Claude Code transcripts and the claude.ai export, merging and splitting the corpus; the anonymizer (`anonymize.rs`: rules, placeholders, the re-scan) and the person's skills (`skills.rs`: finding them, the yes per skill, the private copy), run by `voice skills` and `anonymize`; `voice_ingest::calendar` reads exported `.ics` calendars only through the sandboxed reader, under a `calendar.read` grant, chosen and shown with `voice calendar choose\|show` | `builder/ingest/tests/`, `builder/cli/tests/anonymize.rs`, `builder/cli/tests/calendar.rs`, `builder/api/src/calendar.rs` (tests) |
| `builder/agent/` | The model calls (voice_agent): the agent list, the person's own Claude Code checked and called with no tools, the print-mode argv and reply stream read with `awna-agents` pinned at `awna-agents-v0.1.0`, its `claude` children, and every other child Voice's code starts, take turns under `awna-run`'s start lock, pinned at `awna-run-v0.4.0`, and on a Mac hold only their own stdin, stdout and stderr, with the history reader's pipes, though not its own start, made under the lock too (clippy refuses a bare pipe as well as a bare start; the keychain's `security` starts under it too, through `awna-keystore`), the ledger of what each call cost, the daily cap, set per assistant; the macOS sandbox profile every `claude` child runs under (`sandbox/claude-code.sb`) | `builder/agent/tests/`, `builder/agent/tests/sandbox_profile.rs` |
| `scripts/claude_sandbox_probe.py` | Runs the person's own Claude Code inside the sandbox profile, behind a small proxy, and reports in fixed lines (VO11's attended check) | `tests/claude_sandbox_probe_test.py` |
| `scripts/read_fence_probe.py` | Checks that a read-only Claude Code turn can't read password and key files inside a folder it was given, and is offered no other tool (VO1's attended check; `check` needs no sign-in) | `tests/read_fence_probe_test.py` |
| `builder/panel-runner/` | Panels on this computer (voice_panel_runner), each a deliberation in this computer's Radio, reached through the `Rooms` trait: the protocol is radio_panels, from awna-ai/radio at tag v0.4.0; running turns without tools, private panel files, the leak guard, spending limits, pause, stop and resume, bringing each seat's skill mirror up to date before the first round, and one assistant's turn in a panel another app convened (`guest.rs`) | `builder/panel-runner/tests/` |
| `builder/steps/` | The build's steps that need no model (voice_steps): chunking the corpus, checking labels, the tally, the distiller's input, scoring the backtest, finding similar past decisions, the shingle check, importing a question round | `builder/steps/tests/`, `builder/cli/tests/steps_parity.rs` |
| `builder/build/` | The build's steps that call a model (voice_build): the interview when the history is thin, or a short one on the thin kinds, drafted through the person's own Claude Code and answered into training records; the shared `run.rs` path for the CLI and app, and the build itself (`voice build`: label, distil, the blind backtest, then the member's `decisions.md` and `measurements.md`) | `builder/build/tests/`, `builder/cli/tests/interview.rs`, `builder/cli/tests/build.rs` |
| `builder/grow/` | Kept answers (voice_grow): the growth loop's records, its rule checks and the private store of signals and cases; drafts refreshes, takes the person's answer, then tests an approved change and keeps or undoes it | `builder/grow/tests/`, `builder/cli/tests/keep.rs`, `builder/cli/tests/refresh.rs` |
| `builder/api/` | The app's commands, without Tauri, `history.rs` (reading the histories), `building.rs` (the build, its stop, spend and the interview), `review.rs` (the report, kept answers and the refresh), `panels.rs` (panels, their progress and stop flags), `panels/watch.rs` (the seats other apps give your assistants, answered while Voice runs), `panels/elsewhere.rs` (each assistant's switch and daily number for those seats, and what it missed), `roles.rs` (role maps and taste files), `skills.rs` (the skills on this computer: list, agree, withdraw, refresh), `permissions.rs` (what an assistant may read: give, change, turn off, the calendar file choice and the audit log), `ask.rs` (one question to one assistant, with the permissions ticked this time, routed before the calendar is read; `voice ask`), `radio.rs` (Voice's copy of Radio, its install, and the socket ops that link computers and hold deliberations (`panels/rooms.rs` carries the panel runner's to it); `voice radio status` and `voice radio install`, and the install each app start runs), `radio/screen.rs` (Radio's own screen in Voice: the requests its page may send, whose name its posts carry, and its Start, Restart and log buttons; `voice radio restart`), and the CLI-parity table | `builder/api/tests/`, `builder/api/tests/assistants.rs`, `builder/api/tests/history.rs`, `builder/api/tests/building.rs`, `builder/api/tests/review.rs`, `builder/api/tests/save.rs`, `builder/api/tests/use_it.rs`, `builder/api/tests/skills.rs`, `builder/api/tests/permissions.rs`, `builder/api/tests/ask.rs`, `builder/cli/tests/ask.rs`, `builder/cli/tests/radio.rs`, `builder/cli/tests/app_parity.rs` |
| `builder/app/` | The Voice app's window, its locked-down bridge, and `rfd` as the native file window | `builder/app/tests/lockdown.rs` |
| `builder/ui/` | The app's screens as a package another app can mount, including Ask (`Ask.vue`: one question to one assistant, the permissions ticked this time, where it may go, the answer), Roles (`Roles.vue`: manage an assistant's roles and taste notes), suggested roles (`SuggestRoles.vue`: use or change the suggestion before permission), and Radio (`Radio.vue`: Radio's own screen, `radio-ui`, pinned to a commit) | `pnpm -C builder/ui test` |

All of it runs with `bash scripts/ci-local.sh` (Python 3.9+ standard library and shellcheck). `--tier touched` runs only what a change touches. The
Rust checks (fmt, clippy, tests) need Rust 1.99 (rustup reads `rust-toolchain.toml`) and are skipped
when `cargo` is missing on a Mac;
off a Mac the gate exits 75 instead, and also when it would run the Rust tests or suites that
skip checks off a Mac. The
screens need Node and pnpm; their checks are skipped with a printed line when pnpm is missing. The
Windows and Linux checks of `awna-keystore` need those targets (`rust-toolchain.toml` lists them; `rustup target add
x86_64-pc-windows-msvc x86_64-unknown-linux-gnu`) and are skipped, each with a printed line, without.

## Rules that bind every change

- No real people: see `AGENTS.md`. Member-specific values (names, filters, workspaces, ids) come
  from a member's `member.json` and its gitignored `private.json`, or a config path passed in.
- Every file a miner writes goes outside the repo, 0600 in 0700 folders.
- Never print a secret or an environment value; tokens live in the Keychain, never in config or argv.
- Test first: a change to behaviour starts with a failing test.
