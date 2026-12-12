# PG2c brief: the CLI sets up your command, and the docs say what it cannot promise

Card PG2c (plan PG § PG2, split from PG2; PG4 folded in). Worktree: this one, branch `lane-v1/PG2c`, off voice
`main` `bf0c36b5`. Read `AGENTS.md`, `.ai/PROJECT.md` and `.ai/SECURITY.md` first, then the PG2a and PG2b records at
the top of `.ai/handoffs/persona-builder.md`. Skills to follow (read each before you start):
`~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/security-and-hardening/SKILL.md`,
`~/.codex/skills/code-quality/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md`,
`~/.codex/skills/source-driven-development/SKILL.md`, `~/.codex/skills/project-config/SKILL.md`.

## What exists (PG2a, PG2b, landed)

- `builder/agent/src/command.rs`: `OwnCommand::{new, load, save, remove, reach, consented_on}` (settings in the
  state folder's `command.json`, 0600), `CommandProvider`, and the private `resolve_program` / `check_program`
  that `CommandProvider::call` runs before any ledger line.
- `member.json`'s `provider` may be `"command"` (`ProviderChoice::Command`); `chosen.rs` then loads only the saved
  command. A `third-party` reach needs `consented_on`, a real date.
- The CLI has `voice provider show|set <member_dir>` (`builder/cli/src/provider.rs`; `set` takes only
  `claude-code|self-hosted`) and `voice self-hosted show|set|off` (`builder/cli/src/main.rs`, `self_hosted()`).
- Nothing in the CLI sets up a command, and `voice provider set` can't choose one. That is this card.

## The decisions (all settled; do not re-decide)

1. **`OwnCommand` gains read accessors and one public check** (`command.rs`):
   - `pub fn argv(&self) -> &[String]`, `pub fn env(&self) -> &[String]`, `pub fn model(&self) -> &str`.
   - `pub fn check(&self) -> Result<()>`: exactly the three lines `call` runs today (`resolve_program` on
     `argv[0]`, `fs::metadata` mapped to `COMMAND_NOT_FOUND`, `check_program`). `call` calls `self.command.check()?`
     in their place; its behaviour and order are unchanged (still after the seal, brief and stop checks, still
     before the working folder and the ledger line).
2. **CLI shape** (all in `builder/cli/src/provider.rs`; `main.rs` changes nothing but what the new code needs):
   ```
   voice provider command show <member_dir>
   voice provider command set <member_dir> --model <name> --reach <own-machines|third-party> [--env <NAME>]... [--agree] -- <program> [<argument>...]
   voice provider command remove <member_dir>
   voice provider set <member_dir> command
   ```
   - `ProviderCommand` gains `Command { #[command(subcommand)] command: CommandSettings }`, a new enum
     `CommandSettings { Show, Set, Remove }`. `ProviderKind` gains `Command` (clap prints `command`), mapped to
     `ProviderChoice::Command`.
   - `set`'s argv is `#[arg(last = true, required = true, num_args = 1..)] argv: Vec<String>`, so the program and
     its arguments always follow `--` and never mix with Voice's own options. `--reach` is a required clap
     `ValueEnum` (`own-machines`, `third-party`), with no default: the person always declares it. `--env` repeats.
     `--agree` is a flag. Help lines:
     - `command`: "Set up your own command as an AI for this assistant"
     - `show`: "Show the command set up for this assistant"
     - `set`: "Set up the command this assistant may use; it replaces any saved one"
     - `remove`: "Remove the command set up for this assistant"
     - `--reach`: "Where the command sends what it's given: own-machines, or third-party for any company's service"
     - `--env`: "An environment variable to pass to the command when it's set (repeat for more)"
     - `--agree`: "Agree that a third-party command may get records you allow to go to other companies; Voice saves today's date"
   - **`set`**, in this order, writing nothing on any refusal:
     1. `--reach third-party` without `--agree` → `Error::Invalid(text::COMMAND_AGREE_NEEDED)`.
     2. Build `OwnCommand::new(argv, env, &model, reach_word, consent)` where `consent` is
        `Some(voice_agent::ledger::local_day(SystemTime::now()))` when `--agree` is given, else `None`. So
        `own-machines --agree` is refused by `new` with `COMMAND_CONSENT_OWN_MACHINES`, as today.
     3. `command.check()?` (a missing, non-executable or unsafely placed program is refused before saving).
     4. Take the state lock exactly as `self_hosted()` does (`lock_existing_state`; NotFound maps to
        `text::NO_STATE_FOR_COMMAND`), then `command.save(&home, &member.slug)?`. A new `set` replaces the whole
        file, consent included: a consent never carries over to a new command (PG2b's rule).
     5. Print `text::command(&command)`, then, when `provider_choice(&member) != Some(ProviderChoice::Command)`,
        `text::COMMAND_CHOOSE_IT`.
   - **`show`**: `OwnCommand::load` → `Some` prints `text::command(&c)`; `None` prints `text::NO_COMMAND`; an error
     (damaged file) is returned as is (its existing `command_damaged` message).
   - **`remove`**: under the lock (same mapping), `OwnCommand::remove`; print `text::COMMAND_REMOVED`; then, when the
     member's choice is `Command`, also print `text::COMMAND_REMOVED_STILL_CHOSEN`. It never refuses because the
     command is chosen (as `self-hosted off` doesn't).
   - **`voice provider set <dir> command`**: under the existing lock, `OwnCommand::load(&home, &member.slug)?` must
     be `Some`, else `Error::Invalid(text::SET_UP_COMMAND_FIRST)`; then `set_provider`, then print
     `text::provider_saved(choice)` and `text::command(&c)` (as `self-hosted` prints the server line).
   - **`voice provider show`**: after the server line, when `OwnCommand::load` gives `Ok(Some(c))`, print
     `text::command(&c)` (errors ignored, as the server's are).
   - Environment **values** are never read, printed or saved by the CLI: only names.
3. **The words** (`builder/agent/src/text.rs`, beside the other `COMMAND_*` constants; exact text):
   - Fix `COMMAND_REACH` (stale since PG2b): "Set your command's reach to own-machines or third-party."
   - `NO_COMMAND`: "No command is set up for this assistant."
   - `NO_STATE_FOR_COMMAND`: "This assistant has no private folder yet, so there's nowhere to keep its command. Run `voice consent agree` first."
   - `SET_UP_COMMAND_FIRST`: "No command is set up for this assistant yet. Set one up with `voice provider command set`, then choose it."
   - `COMMAND_AGREE_NEEDED`: "A command that sends your records to another company needs your agreement. Add --agree to say you chose that; Voice saves today's date with it."
   - `COMMAND_CHOOSE_IT`: "This assistant doesn't use it yet. Choose it with `voice provider set`."
   - `COMMAND_REMOVED`: "Removed. No command is set up for this assistant."
   - `COMMAND_REMOVED_STILL_CHOSEN`: "This assistant is still set to use your own command, so its steps won't run until you set one up again or choose another AI with `voice provider set`."
   - `COMMAND_NOT_TOOL_LESS`: "Voice can't make your command tool-less. It runs as you, with your files, so if it starts an AI agent that can use tools, what a step's records say could lead that agent to read or change your files. Use a command that only answers, or one that keeps its agent to a read-only sandbox."
   - `COMMAND_HINT`: "To run it, choose an AI that keeps that data on your own machines with `voice provider set`."
   - `pub fn command(command: &crate::command::OwnCommand) -> String`: lines joined with `\n`:
     1. `format!("Your command: {argv}, model {model}.")`, `argv` being `serde_json::to_string(command.argv())`
        (a JSON array, so spaces and quotes inside an argument stay unambiguous).
     2. own-machines: "You said it stays on your own machines, so steps with data you keep on your own machines can go to it. Voice can't check where it sends things: if it reaches any company's service, set it again with --reach third-party."
        third-party: `format!("You said it sends records to another company, and you agreed on {date}, so only steps with data you allow to go to other companies go to it.")`
     3. Only when `env()` is not empty: `format!("Voice passes it these environment variables when they're set: {names}. Keep secrets there, never in its arguments, which other programs on this computer can see while it runs.")`, names joined with ", ".
     4. `COMMAND_NOT_TOOL_LESS`.
4. **Nits owed by PG2b, fixed here:**
   - `guard.rs` `route`: where it appends `SELF_HOSTED_HINT` (no provider has own-machines reach), append
     `COMMAND_HINT` instead when the first provider's `id()` is `command::AGENT_ID` (setting up a model server
     can't help: a chosen command is the only provider). Otherwise unchanged.
   - `builder/build/src/draft.rs` `generated_by`: add `"command" => "the person's own command"` beside
     `"self-hosted"`.
   - `builder/panel-runner`: (a) `Problem::Settings` maps to a new `crate::text::BAD_COMMAND` = "its command settings
     can't be read" when `provider_choice(&member) == Some(ProviderChoice::Command)`, else `BAD_SERVER` as today;
     (b) `turn_error`'s `uses_claude: bool` becomes the seat's `ProviderChoice` (from `Chosen::choice()`): the
     command's fixed sentences pass through (add `pub const COMMAND_MESSAGES: [&str; N]` in `text.rs` listing
     `COMMAND_NOT_FOUND`, `COMMAND_PROGRAM_UNSAFE`, `COMMAND_DOES_NOT_RUN`, `COMMAND_STOPPED`, `COMMAND_TIMEOUT`,
     `COMMAND_TOO_LONG`, `COMMAND_REFUSED`, `COMMAND_FAILED`, `COMMAND_BAD_REPLY`, and check it beside
     `SERVER_MESSAGES`), and the fallback for an unknown error is `COMMAND_FAILED` for a command,
     `SERVER_TURN_FAILED` for a server, `FAILED` for Claude Code. Every existing panel test stays green.
5. **The worked Codex example (PG4, PG-Q2)**: a new executable file `docs/examples/codex-command` (mode 0755,
   Python 3, standard library only, `#!/usr/bin/env python3`), short and junior-readable:
   - Its header comment says what it is, how to set it up (the `voice provider command set` line from the README),
     and, in its own words, **"Voice can't make this command tool-less. Codex's read-only sandbox stops writes, but
     Codex can still read any file your account can. It reaches OpenAI's service, so set it up with --reach
     third-party."**
   - Arguments: none, or one: the absolute path of the `codex` program (default `codex`, found on the `PATH` Voice
     passes). Anything else → failed reply.
   - Reads the task from stdin: a JSON object with `version` 1 and string `step`, `model`, `system`, `prompt`, and
     an object `schema`; anything else → failed reply "Voice's task couldn't be read."
   - The prompt it writes to Codex's stdin: `system`, a blank line, `prompt`, a blank line, then
     "Reply with one JSON object, and nothing else, that matches this JSON schema:" and `json.dumps(schema)`.
   - Runs, with `subprocess.run(..., input=prompt bytes, stdout=DEVNULL, stderr=DEVNULL)` in a
     `tempfile.TemporaryDirectory()` (Voice sets `TMPDIR` to its private working folder): `[codex, "exec",
     "--sandbox", "read-only", "--ignore-user-config", "--ignore-rules", "--ephemeral", "--skip-git-repo-check",
     "-c", 'approval_policy="never"', "-c", "project_doc_max_bytes=0", "-c", "skills.include_instructions=false",
     "-c", "skills.bundled.enabled=false", "-c", 'web_search="disabled"', "--enable",
     "skip_host_skill_discovery", "--disable", "hooks", "--disable", "apps", "--disable", "plugins", "--disable",
     "memories", "--disable", "shell_snapshot", "--color", "never", "-C", <tmp>, "-o", <tmp>/answer.txt,
     "--model", <task model>, "-"]`. These flags are copied from a working read-only Codex runner; do not invent
     others.
   - Non-zero exit, a missing or unreadable answer file, or an answer that isn't a JSON object (after stripping
     whitespace and one surrounding ```` ```json ```` fence if present) → failed reply.
   - Prints one JSON line and exits: done → `{"version": 1, "status": "done", "summary": "Codex answered.",
     "output": <object>}`, exit 0; failed → `{"version": 1, "status": "failed", "summary": <short reason>}`, exit
     1. Never prints the task, the prompt or the answer anywhere else.
   - `scripts/ci-local.sh`: map `docs/examples/*` to `pick voice-agent` in the touched tier (follow the file's
     case pattern; if `tests/ci_local_test.sh` checks the mappings, add the row there).
6. **Docs.**
   - `README.md`: a new section `## Optional: choose which AI does the work`, placed before
     `## Optional: persona models and panels`. Plain words, short bullets: Voice uses your own Claude Code unless
     you choose otherwise, per assistant; `voice provider show crew/<slug>`; a model server (`voice self-hosted set
     …`, then `voice provider set crew/<slug> self-hosted`); your own command (`voice provider command set …`, then
     `voice provider set crew/<slug> command`), with one sentence on the contract (Voice writes a task as JSON to
     its standard input and reads one JSON reply from its standard output; how it signs in is up to you, and Voice
     never asks for, stores or reads a token). Then a subsection `### What Voice can't promise about your command`
     with these bullets, in plain words: (1) it can't make your command tool-less (the sentence above); (2) the
     reach is your own declaration, which Voice can't check, so a command that sends to a company but is declared
     own-machines would get data you keep at home; (3) it runs with your rights and your `HOME`; (4) Voice checks
     the program and then runs it, as two steps, so a program swapped in between runs unchecked (only someone who
     can already write there could do that); (5) folders your group can write to are allowed above the program,
     but a program under a folder another account owns (a shared Mac's Homebrew, for example) is refused; (6) the
     variables you list reach the command as they are, so keep secrets in them, never in arguments (arguments show
     in the computer's process list); (7) if Voice can't remove its working folder after a run, it stays in your
     temporary folder, readable only by you. Then `### Example: Codex`: Voice has no built-in Codex adapter,
     because Codex can't be held to a tool list; `docs/examples/codex-command` runs Codex in its read-only sandbox;
     set it up with `voice provider command set crew/<slug> --model <your Codex model> --reach third-party --agree
     -- "$PWD/docs/examples/codex-command"`, then choose it; and the labelled warning, in bold: Voice can't make
     this command tool-less.
   - `.ai/SECURITY.md`: set **Last reviewed** to 2026-12-12; rewrite the intro's "two kinds of network call"
     sentence so it stays true (Voice's own network calls are still those two; a command the person sets up may
     reach anything, by their declaration); add a "What could go wrong" bullet: "A person's own command sends a
     brief somewhere other than they declared, or an agent it starts acts on a brief with tools."; add a Controls
     row after the model-server row: risk = that bullet; control = PG2a/PG2b/PG2c's real controls (argv never a
     shell line, absolute program, program and folder checks before the run, cleared environment plus listed
     names, private working folder and `TMPDIR`, bounded reply checked like any provider's, reach routing with
     dated consent through `guard::allows` and `Sealed::check`, the CLI's required `--reach` and `--agree`, one
     ledger line at $0) and the seven known limits from the README subsection; proven how = the test files that
     prove them (`builder/agent/src/command.rs` unit tests, `builder/agent/tests/codex_example.rs`,
     `builder/cli/tests/provider.rs`, the guard and chosen tests PG2b added: find them with grep).
   - No real person, name, handle or path in any of it; `crew/<slug>` and `<your Codex model>` stay placeholders.
     Name no Codex model.

## Tests first (red before green; commit the red tests first)

- `builder/cli/tests/provider.rs` (extend; reuse its fixtures and `self_hosted.rs`'s state-folder setup). Write the
  test program as an executable script in a 0700 temp folder the test owns.
  - `command set … --reach own-machines -- <prog> a "b c"` saves `command.json` (0600) with that argv, env names,
    model, reach and no `consented_on`; stdout is exactly `text::command(..)` then `COMMAND_CHOOSE_IT`.
  - `show` prints the same `text::command` lines; with nothing saved prints `NO_COMMAND`.
  - `--reach third-party` without `--agree` → non-zero, `COMMAND_AGREE_NEEDED`, no file.
  - `--reach third-party --agree` → `consented_on` is today's `local_day`.
  - `--reach own-machines --agree` → `COMMAND_CONSENT_OWN_MACHINES`, no file.
  - a missing program → `COMMAND_NOT_FOUND`; a program in a world-writable, non-sticky folder →
    `COMMAND_PROGRAM_UNSAFE`; both leave an existing `command.json` byte-for-byte unchanged.
  - a second `set` (own-machines) after a third-party one leaves no `consented_on`.
  - `--env VOICE_TEST_SECRET` with that variable set in the child's environment to a sentinel value: the name is
    printed, the value appears in neither stdout, stderr nor `command.json`.
  - no state folder → `NO_STATE_FOR_COMMAND`.
  - `remove` → file gone, `COMMAND_REMOVED`; when `member.json` chooses `command`, also
    `COMMAND_REMOVED_STILL_CHOSEN`.
  - `provider set <dir> command` with no command → `SET_UP_COMMAND_FIRST`, `member.json` unchanged; with one →
    `member.json` has `"provider": "command"`, stdout is `provider_saved` then the command lines;
    `provider show` then says it uses your own command, as you chose, and prints the command lines.
- `builder/agent/tests/codex_example.rs` (new): copy `docs/examples/codex-command` (path from
  `CARGO_MANIFEST_DIR`) into a 0700 temp folder as 0755; write a fake `codex` script there that records its argv
  and stdin to files and writes `{"answer": "yes"}` to the path after `-o`. Run it through `CommandProvider` with
  `OwnCommand::new([example, fake_codex], [], "test-model", "third-party", Some("2026-12-01"))` and a sealed brief
  whose sources allow `any-consented` (find how `tests/command*.rs` or `src/command.rs` tests seal one). Assert:
  the reply's output is `{"answer": "yes"}`; the fake's argv holds `exec`, `--sandbox read-only`, `--ephemeral`,
  `--model test-model`, and ends with `-`; its stdin holds the brief's system text, its prompt and the schema
  sentence. Then: the fake exits 1 → the call fails with `COMMAND_FAILED`; the fake writes `not json` → fails
  with `COMMAND_FAILED`; the fake writes the object inside a ```` ```json ```` fence → done.
- `builder/agent`: a unit test that `OwnCommand::check` refuses what `call` refuses (missing, unsafe) and passes a
  good program; a guard test that a chosen third-party command refusing a home-only source ends with
  `COMMAND_HINT`, not `SELF_HOSTED_HINT` (the existing self-hosted hint tests stay green); `text::command` for
  each reach, with and without env names.
- `builder/build`: `generated_by` names "the person's own command" for a `command` step.
- `builder/panel-runner`: a seat that chooses `command` with a damaged `command.json` gets `BAD_COMMAND`; each
  `COMMAND_MESSAGES` sentence passes through `turn_error` for a command seat; an unknown error for a command seat
  becomes `COMMAND_FAILED`.

## Never

- Never read, print, log or save an environment variable's value; only names.
- Never a shell line: the program and arguments are an argv after `--`.
- No provider gets tools; the `Provider` trait does not change (VO-D5).
- Nothing changes for a Claude Code or model-server user beyond the panel's command words and the new README
  section.
- No real person's name, data or path in any fixture or doc (`AGENTS.md`). No Codex model named.
- Don't touch the app (`builder/ui`, `builder/app`, `builder/api`): that is PG2d.

## Done when

`bash scripts/ci-local.sh --tier touched` is green (if your sandbox can't run it, run `cargo fmt --check`,
`cargo clippy --all-targets --locked -- -D warnings`, and `cargo test --locked -p voice-agent -p voice-cli -p
voice-build -p voice-panel-runner`, and say so). Commit in this order with messages ending `(written by Codex)
(lane: V1)`: (1) the red tests, (2) the implementation, the example and the docs. If git refuses to commit in your
sandbox, leave the work uncommitted and say which files belong to which commit. Do not push. Report: the commits,
each test count, and anything you could not do.
