# voice

Build your own AI assistant that answers decisions the way you would. It learns from your own
answers and messages to Claude Code, says how sure it is, and hands a question back to you when it
is yours to make.

This repo is the kit: a member template, a guided build that Claude Code walks you through, and
the scripts and tests behind it. It ships no assistant of its own. An assistant you build is called
a *member*, and it lives in `crew/<slug>/` of your own private copy.

## What it reads, and where things go

- **It reads** your Claude Code history on your Mac (`~/.claude/projects/`) and, if you choose, a
  claude.ai data export. From these it keeps the questions Claude asked you with the option you
  picked, and the messages you typed. You can add more sources, each read only once you consent
  to it: the mail you sent (a local Gmail export, never your inbox), your own project folders (for
  the lens), and your answers to the assistant itself on a rebuild. On the route without a Claude history (below), it reads
  instead the documents the principal chooses and their answers to question rounds.
- **Filters run first.** Records about your own health, family, legal matters or household money
  are dropped, and so is anything holding a secret, someone else's identifier, an email address, a
  phone number or a long run of digits. Your member's gitignored `private.json` can add patterns
  only you would know.
- **Raw data stays on your Mac**, in `~/.claude/state/<slug>/` (folders 0700, files 0600). The
  build's sub-agents (Claude sessions the build starts) read the filtered records there.
- **Only a paraphrase is committed**: `crew/<slug>/` holds how you decide, in the build's own
  words, checked so that no run of 6 of your words appears in it.
- **Nothing is sent anywhere else** except an optional copy between your own Macs and your own
  `git push`.

The assistant models your decisions from your history. It is not advice, and by design it never
sends, signs, approves or spends as you.

## Build one

You need a Mac with Claude Code, git, Python 3.9 or newer, and a GitHub account with an SSH key. A
build takes two to three hours, most of it sub-agents working, and uses a lot of Claude tokens.
It is safe to stop and re-run: the installer keeps what you have already marked.

1. **Make your own private repo.** Your member describes how you decide, so keep it private. Never
   use GitHub's Fork button: a fork of a public repo is public and can't be made private. Create an
   empty private repo on GitHub, then clone this repo wherever you like and point it at yours:

   ```bash
   git clone https://github.com/awna-ai/voice.git
   cd voice
   git remote set-url origin git@github.com:<you>/<your-private-repo>.git
   git push -u origin main
   ```

   To pull later kit updates: `git remote add upstream https://github.com/awna-ai/voice.git`, then
   `git pull upstream main`.

2. **Start the build.** Open Claude Code in that folder and say:
   *"Follow bootstrap/PROMPT.md with me, step by step."*
   If you use Claude Code on other Macs too, step 4 asks you to run `bootstrap/PROMPT-extra-mac.md`
   on each of them.

**No Claude history?** The person the assistant learns from may not use Claude at all: they have no
account, or they are under 18, which Anthropic's consumer terms require. Then whoever runs the build
says so at step 1, and the build takes *the route without a Claude history* (the end of
`bootstrap/PROMPT.md`). It learns from the documents the principal chooses (stories, plans, notes;
`crew_decisions.py documents`) and from question rounds they answer on a form that an adult relays
(`crew_decisions.py round`), with one round held out to test the model blind. It never reads the
Claude history of the Mac it runs on.

## Layout

| Path | What |
| --- | --- |
| `crew/_template/` | The member template: identity, decision model, autonomy dial, measurements, report, skill, sub-agent briefs. "Crew" is just the folder's name for the set of members you build |
| `bootstrap/` | `PROMPT.md` (the guided build), `PROMPT-extra-mac.md`, `install.sh` |
| `scripts/crew_decisions.py` | Mines, splits, tallies, labels and scores your decision history; imports question rounds and reads documents for the lens; reads the extra sources in `private.json` (`sources`); every command takes `--member <member.json>` |
| `scripts/crew_filters.py` | The two privacy filters every step above uses, which also find a phrase over a line wrap or in bold |
| `scripts/crew_mail.py` | Reads sent mail from an mbox (a Gmail export) for the `mbox` source, with quotes and signatures cut |
| `scripts/crew_documents.py` | Reads text, Markdown, Word and PDF files for the lens step (PDF through poppler's `pdftotext`) |
| `scripts/slack_mine.py`, `scripts/slack_select.py` | Optional: turn a Slack JSON export into samples and candidate decision threads for persona work (see below) |
| `scripts/crew_personas.py` | Optional: decision cards, per-person decision models, blind backtests and a panel (see below) |
| `builder/` | The Voice app, a standalone app in progress: the core library, saving (to your own private GitHub repo or only on your Mac), and the `voice` command |
| `crew/_fields/` | Field packs: a short starter set of decisions and words for a kind of work, used when someone's history is thin |
| `scripts/ci-local.sh` | Runs every test and shellcheck; needs `shellcheck` (`brew install shellcheck`). Runs the Rust checks too when `cargo` is installed; on a host that is not a Mac it exits 75 instead when it would run the Rust tests or suites that skip checks off a Mac or `cargo` is missing. When a checkout of `ai-personas` (a private repo that uses `scripts/crew_decisions.py`) is beside this one, or `AI_PERSONAS_DIR` names it, it also runs that repo's tests; otherwise it prints a line saying it skipped them |
| `tests/` | The suites `ci-local.sh` runs, all on fictional data |

A *kit*, in the installer's `--kit DIR` option, is a private folder of your own filter and
template overrides; most people don't need one.

## Optional: Slack miners

`slack_mine.py` reads a Slack export laid out as `users.json`, `conversations.json` and
`messages/<conversation id>.jsonl` (its docstring has the fields), and writes stats, samples and
candidate decision threads to a work folder outside any git repo. Who to mine comes from a config
file you keep outside the repo:

```json
{
  "workspace_url": "https://example.slack.com",
  "principal": "U0SAM",
  "people": {"U0SAM": "sam", "U0ALEX": "alex"},
  "filters": {"personal": "my therapist|divorce", "secret": "\\bpassw(or)?d\\b"}
}
```

```bash
python3 -I scripts/slack_mine.py --config ~/private/slack.json <export dir> <work dir>
python3 -I scripts/slack_select.py --config ~/private/slack.json <work dir>
```

## Optional: choose which AI does the work

Voice works through your own Claude Code unless you choose otherwise. The choice is per assistant.

- `voice provider show crew/<slug>` says which AI an assistant uses.
- **A model server on your own machines:** set it up with `voice self-hosted set crew/<slug> --url <address>
  --model <model>`, then choose it with `voice provider set crew/<slug> self-hosted`.
- **Your own command:** set it up with `voice provider command set crew/<slug> --model <model> --reach
  own-machines|third-party [--env <NAME>]... [--agree] -- /absolute/path/to/program [arguments]`, then choose it
  with `voice provider set crew/<slug> command`. Voice writes each step's task as JSON to the program's standard
  input and reads one JSON reply from its standard output. How the program signs in to what it uses is up to you:
  Voice never asks for or stores a token. It passes on `HOME`, `PATH`, `USER`, `LOGNAME` and `LANG`, sets
  `TMPDIR`, and passes no other environment variable unless you list it. `--reach third-party` is for a program that sends to any company's
  service; it needs `--agree`, and then only the data you allow to go to other companies reaches it.
  `voice provider command show` and `remove` show and remove it.

### What Voice can't promise about your command

- **It can't make your command tool-less.** The command runs as you, with your files and your `HOME`. If it starts
  an AI agent that can use tools, what a step's records say could lead that agent to read or change your files.
  Use a command that only answers, or one that keeps its agent to a read-only sandbox.
- **The reach is your word.** Voice can't check where the command sends things. A command that reaches a company's
  service but is set up as `own-machines` would get the data you keep on your own machines.
- **Voice checks the program, then runs it, as two steps.** A program swapped in between would run unchecked; only
  someone who can already write to its folders could do that.
- **Voice checks only the program it starts.** An interpreter named in a script's first line, or a program your
  command starts in turn, isn't checked: keep them where only you or the system can change them.
- **Where the program lives.** Folders your group can write to are allowed above it. A program under a folder
  another account owns (a shared Mac's Homebrew, for example) is refused.
- **Secrets go in the variables you list, never in arguments.** The listed variables reach the command as they
  are; arguments show in this computer's list of running programs.
- **Its working folder.** If Voice can't remove a run's working folder, it stays in your temporary folder, readable
  only by you.

### Example: Codex

Voice has no built-in Codex adapter, because Codex can't be held to a list of tools. Instead,
[`docs/examples/codex-command`](docs/examples/codex-command) runs Codex in its read-only sandbox as your own
command. Codex signs in as it always does.

```bash
voice provider command set crew/<slug> --model <your Codex model> --reach third-party --agree \
  -- "$PWD/docs/examples/codex-command" "$(command -v codex)"
voice provider set crew/<slug> command
```

**Voice can't make this command tool-less.** Codex's read-only sandbox stops writes, but Codex can still read any
file your account can, and what it reads can go to OpenAI with the step, whatever you allow for that data. Voice
checks the example file before each run, not `codex`, so keep `codex` where only you or the system can change it.

## Optional: persona models and panels

`crew_personas.py` turns a team's recorded arguments into **cards**, one per decision: a neutral
question, the 2 to 4 options people argued, each person's stance (an option id, `own` or
`asked-only`) and the outcome. A model pass writes the cards (`crew/_template/briefs/card-brief.md`);
the script is the deterministic half, with no model calls and no network. One real card updates
every participant's model at once, which is the only way the models learn from each other.

```bash
python3 -I scripts/crew_personas.py check --cards cards.json --categories categories.json
python3 -I scripts/crew_personas.py split --cards cards.json --person alex --before 2025-06-01 > split.json
python3 -I scripts/crew_personas.py distil-in --cards cards.json --split split.json --evidence reads.jsonl
python3 -I scripts/crew_personas.py questions --cards cards.json --split split.json > questions.jsonl
python3 -I scripts/crew_personas.py score --cards cards.json --split split.json --predictions pred.json
```

- **Build a model:** `split` holds out each person's newest cards; a distil pass
  (`persona-model-brief.md`) writes the model from the training cards and the principal's own reads
  of that person; a blind predictor (`persona-backtest-brief.md`) answers the held-out questions;
  `score` reports hits per tier and category with a 95% interval and two baselines (a random option,
  and siding with the outcome). Refit on every card for live use afterwards.
- **Run a panel:** one seat per model (`panel-seat.md`), round 1 independent, round 2 reacting to the
  others. `panel-check` validates the answers, `panel-sheet` prints the predicted meeting and
  `panel-score` scores it against the real card once the discussion has happened.
- **Ground truth only.** Training reads `card`, `pr-review`, `principal-read` and
  `principal-correction` records. A panel answer is `simulated`: `split` and `distil-in` refuse it, so a
  prediction never trains a model. It counts only once a real card confirms it.
- A model of a person is private to its principal: it never speaks, posts or sends as them, and its
  predictions are never attributed to them.

## Rules

- No real people in this repo: no member, no persona, no name, handle, workspace or quote.
- Recordings of a real person's voice are never committed; `.gitignore` blocks audio files.
- See [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request, and
  [SECURITY.md](SECURITY.md) to report a privacy or security problem.
