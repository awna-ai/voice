# PG3a brief: the hosted API provider

Card `ZzfqQ0v4`. Plan PG § PG3 (approved 2026-12-08), split into PG3a to PG3d on 2026-12-15. This slice adds
the adapter only. Nothing chooses it yet (that is PG3b), and there is no CLI or app surface (PG3c, PG3d).
Branch `lane-v2/pg3a`, worktree `.claude/worktrees/lane-v2-pg3a`.

## Read first

- `AGENTS.md`, `.ai/PROJECT.md`, `.ai/SECURITY.md` in this repo. This is a public repo: invented fixtures
  only, no real person, no real company's key or address, no fixed paths.
- Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
  `~/.codex/skills/security-and-hardening/SKILL.md`, `~/.codex/skills/plain-language/SKILL.md`.
- The pattern to follow: `builder/agent/src/self_hosted.rs` (URL checks, the `ureq` agent with no proxy and
  no redirects, a custom resolver, `check`, `send`, `judge`, the `Provider` impl, one ledger line per call)
  and its tests in `builder/agent/tests/self_hosted.rs` (the `TcpListener` fake server, `Scratch`, `ask`,
  `failure`). The consent date: `builder/agent/src/command.rs` (`valid_date`, `consented_on`, `consented()`).
  The key: `builder/agent/src/console_key.rs` (a Keychain item through `voice_save::keychain`, and a
  `test-stubs` file store).
- `builder/agent/src/provider.rs` (`Provider`, `Brief`, `Reply`, `Usage`, `Reach`, `check_brief`,
  `valid_server_model`) and `builder/agent/src/guard.rs` (`Sealed::check(provider, reach, consented)`).

## What to build

A new module `builder/agent/src/hosted.rs`, declared in `builder/agent/src/lib.rs` beside `self_hosted`.
People-facing words go in `builder/agent/src/text.rs`, as every other adapter's do. Do not add it to
`agents::AGENTS`, `chosen.rs`, `voice_core`'s member check, the CLI or the app: those are PG3b to PG3d.

### Constants

`AGENT_ID = "hosted"`, `AGENT_NAME = "A hosted AI service"`, `SHORT_NAME = "your hosted AI service"`,
`REACH = Reach::ThirdParty`, `FILE = "hosted.json"`, `DEFAULT_TIMEOUT = 15 minutes`, the check's timeout
30 seconds, `BODY_CAP = 16 MiB`, `MODELS_CAP = 1 MiB` (the same values `self_hosted.rs` uses), and
`pub fn key_service(slug: &str) -> String` returning `voice.hosted-api.<slug>`.

### The settings (`Hosted`, saved as `hosted.json`)

`pub struct Hosted { url: String, model: String, consented_on: String }` with a private `Saved`
(`#[serde(deny_unknown_fields)]`, the same three fields). `Hosted::new(url, model, consented_on)` validates
and is the only constructor; `load(home, slug)`, `save(&self, home, slug)` and `remove(home, slug)` go
through it exactly as `self_hosted::Server` does (`read_private_optional`, `write_private`, 0600,
`remove_private`), and damaged settings name their file (`text::hosted_damaged(&path)`, worded like
`server_damaged`, pointing at `voice provider hosted set` and `voice provider hosted remove`). Getters
`url()`, `model()`, `consented_on()`. The file never holds the key.

- `url`: ASCII, at most 255 bytes, no whitespace or control characters. `https://` to any host, or `http://`
  only when the host is `localhost` or a loopback literal (`127.0.0.0/8`, `[::1]`); `http://` to anything
  else is refused with `text::HOSTED_NOT_HTTPS`. The host is a DNS name (the same label rule as
  `Server::new`) or an IP literal (IPv6 in brackets); no user info (`@`), no query (`?`), no fragment
  (`#`), no `%`. An optional port, 1 to 65535. An optional base path after the authority, such as
  `/openai` or `/api`: `/`-separated segments of `A-Z a-z 0-9 . _ ~ -`, no empty, `.` or `..` segment;
  one trailing `/` is dropped. Normalise as `Server::new` does (lower-case host, scheme, port, then the
  path). Factor the authority parsing that `Server::new` already does into one shared `pub(crate)` helper
  that both use, without changing `Server::new`'s behaviour or its tests. Any other bad shape:
  `text::BAD_HOSTED_URL` ("A hosted AI service's address looks like https://api.example.com or
  https://api.example.com/openai: https, a computer's name, and an optional path, with nothing after it.").
- `model`: `provider::valid_server_model`, else `text::BAD_HOSTED_MODEL`.
- `consented_on`: required; a `YYYY-MM-DD` date by `command.rs`'s `valid_date`. Move `valid_date` into
  `provider.rs` as one `pub(crate)` function both modules use. Missing → `text::HOSTED_CONSENT`
  ("A hosted AI service gets your records, so Voice needs the date you agreed to send them there.");
  malformed → `text::HOSTED_CONSENT_DATE`. In `Saved`, `consented_on` is a plain required `String`, so a
  file without it is damaged.

### The key

One Keychain item per assistant, service `key_service(slug)`, through `voice_save::keychain::Keychain`
(`Keychain::with_service`), as `console_key.rs` does. Public functions in `hosted.rs`:
`save_key(home, slug, &Secret) -> Result<()>`, `forget_key(home, slug) -> Result<()>`, and a crate-private
`load_key(home, slug) -> Result<Option<Secret>>`. A key is valid when it is 1 to 1024 bytes of visible ASCII
(`0x21..=0x7e`): no space, tab, newline or control byte, so it can never split a header. `save_key` refuses
an invalid key with `text::HOSTED_KEY_SHAPE`; `load_key` treats a stored invalid key as unreadable.
Failures use `text::HOSTED_KEY_NOT_KEPT`, `HOSTED_KEY_UNREADABLE` and `HOSTED_KEY_NOT_FORGOTTEN`, worded
like the Console key's but naming "your hosted AI service's key", never Anthropic, with the macOS and
other-OS variants the Console ones have.

Under `feature = "test-stubs"` the store is a file in `home`, as `console_key.rs`'s `TestStore` is. Do not
copy `TestStore`: move it into one `#[cfg(feature = "test-stubs")]` store both modules use, taking the file
path and the three messages, and name the hosted file per assistant
(`home/.voice-test-hosted-api-key-<slug>`). `console_key`'s behaviour and its tests stay unchanged.

The key is never in `hosted.json`, a `Debug` output, an error, the ledger, a log or a panic message. `Hosted`
holds no key; `HostedProvider` reads it at call time and drops it after the request (`Secret` zeroizes).

### The provider (`HostedProvider`)

`pub struct HostedProvider { hosted: Hosted, home: PathBuf, slug: String, timeout: Duration,
stop: Option<Arc<AtomicBool>>, agent: ureq::Agent }`, built by `HostedProvider::new(hosted, home, slug)` and
`HostedProvider::load(home, slug) -> Result<Option<HostedProvider>>`, with `with_timeout` and `with_stop` as
`SelfHosted` has. `id`, `name`, `short_name`, `reach` return the constants; `default_model` and
`model(_asked)` return the saved model; `consented()` is `true` (a `Hosted` always carries a validated
consent date: say so in a one-line comment). Expose `hosted()` like `SelfHosted::server()`.

The `ureq` agent: built as `self_hosted::agent` is (`http_status_as_error(false)`, `max_redirects(0)`,
`proxy(None)`, the timeouts, the `voice/<version>` user agent), with a resolver that, for an `http://`
URL, accepts only loopback addresses (`self_hosted::this_computer`) and otherwise refuses with
`text::HOSTED_NOT_HTTPS`; for `https://` it accepts what the default resolver returns. Reuse
`self_hosted`'s resolver and agent builder by generalising them (a scope enum or a closure) rather than
copying them, with `self_hosted`'s behaviour and tests unchanged.

- `check(&self) -> Result<()>`: load the key (none → `text::HOSTED_NO_KEY`, before any connection);
  `GET <url>/v1/models` with `Authorization: Bearer <key>` and `Accept: application/json`; 401 or 403 →
  `text::HOSTED_KEY_REFUSED`; any other non-200, a body over `MODELS_CAP`, or a bad shape →
  `text::HOSTED_FAILED`; the model not listed → `text::hosted_no_model(model)`. Same JSON checks as
  `SelfHosted::check`.
- `call(&self, session, sealed)`, in this order, as `SelfHosted::call` does:
  1. `sealed.check(AGENT_ID, REACH, self.consented())?`, `check_brief(brief)?`, the stop flag
     (`text::HOSTED_STOPPED`).
  2. Load the key. None → `text::HOSTED_NO_KEY`; unreadable → its message. Neither spends nor writes a
     ledger line.
  3. `session.start(AGENT_ID, brief.step, model)?`.
  4. `POST <url>/v1/chat/completions` with the same JSON body `SelfHosted::send` builds (system and user
     messages, `stream: false`, the `json_schema` response format, the saved model), headers
     `Content-Type: application/json`, `Accept: application/json`, `Authorization: Bearer <key>`, and no
     other header carrying the key. The key goes only in that header: never in the URL or the body.
  5. Judge: 401 or 403 → outcome `"refused"`, `text::HOSTED_KEY_REFUSED`; any other non-200 (a 3xx
     redirect included: it is never followed) → `"error"`, `text::HOSTED_FAILED`; transport errors mapped
     as `self_hosted::transport_error` does, with hosted words (`HOSTED_UNREACHABLE`,
     `hosted_cut_off(minutes)`, `HOSTED_FAILED` for a body over the cap, `HOSTED_NOT_HTTPS` for the
     resolver's refusal); a 200 body judged by `self_hosted::judge` (make it `pub(crate)` and give it the
     failure message as an argument, so a tool call or a non-`stop` finish is refused the same way) with
     `HOSTED_FAILED`.
  6. `session.finish(started, &Line { agent: AGENT_ID, step, model, outcome, plan: None, seconds, usage,
     cost_usd: 0.0, cost_from: "hosted" })?` for every outcome after step 3. The daily cap counts the call
     through `session.start`, as the server's does.

Never put a response body, a header value or the key in an error. The reply's `output` is untrusted: the
caller checks it, as for every provider.

### Words (`text.rs`)

Plain, friendly, one sentence each, saying what happened and what to do, never naming Claude, Anthropic or a
real company: `BAD_HOSTED_URL`, `BAD_HOSTED_MODEL`, `HOSTED_NOT_HTTPS` ("Nothing was sent. A hosted AI
service's address must start with https://, unless it's on this computer."), `HOSTED_CONSENT`,
`HOSTED_CONSENT_DATE`, `HOSTED_NO_KEY` ("No key is saved for this assistant's hosted AI service. Save one with
`voice provider hosted set`, then try again."), `HOSTED_KEY_SHAPE`, `HOSTED_KEY_REFUSED` ("Your hosted AI
service didn't accept the saved key. Check the key, save it again, then try again."),
`HOSTED_KEY_NOT_KEPT`, `HOSTED_KEY_UNREADABLE`, `HOSTED_KEY_NOT_FORGOTTEN`, `HOSTED_UNREACHABLE`,
`HOSTED_FAILED`, `HOSTED_STOPPED`, `hosted_cut_off(minutes)`, `hosted_no_model(model)`,
`hosted_damaged(path)`. The CLI named in them lands in PG3c; that is expected.

## Tests first (red, then green)

A new `builder/agent/tests/hosted.rs`, using `tests/common` and the `TcpListener` fake-server pattern from
`tests/self_hosted.rs` (reuse its helpers by moving what both need into `tests/common`, not by copying).
Every address is a loopback `http://127.0.0.1:<port>`; every key is invented (`test-key-0123456789`).
Write every red test first with `todo!()` bodies so they compile, run
`cargo test --locked -p voice-agent --test hosted`, confirm each fails on its assertion, then implement.

1. A done reply: the `Reply`'s output and usage match; the request line is `POST /v1/chat/completions`
   under the saved base path; the request carries `Authorization: Bearer test-key-0123456789` exactly once;
   the key appears nowhere else in the raw request (not the path, not the body, not another header); the
   body holds the saved model, the system and user messages and the schema; one ledger line with `agent`
   `hosted`, outcome `ok`, `cost_usd` 0, and the ledger file does not contain the key.
2. A 401 and a 403 → `HOSTED_KEY_REFUSED`, outcome `refused`, and neither the error text nor the ledger
   contains the key or the server's body (make the fake server's body contain the key).
3. No key saved → `HOSTED_NO_KEY`, no connection made (the listener sees nothing) and no ledger line.
4. `Hosted::new` with `http://` to a non-loopback name or address (`http://api.example.com`,
   `http://10.0.0.5`) → `HOSTED_NOT_HTTPS`; `https://` names and paths accepted and normalised; each bad
   shape (user info, query, fragment, `%`, `..` segment, empty segment, a bad port) → `BAD_HOSTED_URL`.
5. A redirect (a 302 with `Location` to a second listener) is not followed: `HOSTED_FAILED`, the second
   listener sees nothing.
6. A body over the cap → `HOSTED_FAILED` (use a `#[cfg(test)]`-free approach: a reply a little over 16 MiB
   from the fake server is fine if it runs in under a few seconds; otherwise say why in a comment and add a
   crate-private seam).
7. A reply with a tool call, and one with `finish_reason` `length` → `HOSTED_FAILED`.
8. The seal: a brief whose sources include one with a ceiling below `any-consented` is refused before any
   request and before spending (the listener sees nothing; no ledger line); a source set to
   `any-consented` goes through.
9. Settings: a missing consent → `HOSTED_CONSENT`; a malformed date → `HOSTED_CONSENT_DATE`; `save` then
   `load` round-trips with mode 0600 and the file has exactly `url`, `model`, `consented_on`; a file
   without `consented_on`, with an unknown field, or with an `http://` non-loopback URL is damaged and the
   message names its path; `remove` removes it; `load` with no file is `None` and creates nothing.
10. The key: `save_key`, `load_key`, `forget_key` round-trip in the test-stubs store; a key with a space,
    a newline, a control byte, empty, or over 1024 bytes → `HOSTED_KEY_SHAPE`; two assistants' keys are
    kept apart; `key_service("wren") == "voice.hosted-api.wren"`; `Debug` of `Hosted` and
    `HostedProvider` never contains the key.
11. `check`: lists the model → ok, with the bearer header sent; model missing → `hosted_no_model`; 401 →
    `HOSTED_KEY_REFUSED`; no key → `HOSTED_NO_KEY` with no connection.
12. The stop flag and the daily cap stop a call before any request, as
    `listener_stop_and_daily_limit_prevent_requests` does for the server.

The existing self-hosted, command, console-key and Claude Code tests must stay unchanged and green.

## Done means

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
  `cargo test --locked -p voice-agent` and
  `cargo test --locked -p voice-agent --features claude-subscription` all pass. The machine is loaded: run
  tests with `-j 2` and `-- --test-threads=2`.
- Run `~/.flightdeck/skills/tdd-skill/scripts/mutate-check.sh` on at least: the `http://` loopback rule in
  `Hosted::new`, the 401/403 mapping, and the consent requirement; each mutant must be killed. Report the
  three results.
- Commit in two commits with `git commit -F <file>`: first this brief plus the red tests
  (`PG3a: the brief, and the red tests for the hosted API provider (written by Codex) (lane: V2)`), then the
  implementation (`PG3a: the hosted API provider (written by Codex) (lane: V2)`). Never push, never amend,
  never touch another branch.
- Reply with: the two commit shas, each command's result line, the mutants' results, and anything you could
  not do.
