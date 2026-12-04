# Assistant template

An assistant answers a decision the way one person (its *principal*) would,
says how sure it is, and hands the question back when it is the principal's to make. Each member
lives in `crew/<slug>/`. This folder is the starting point: `bootstrap/install.sh --name <Name>`
copies it to `crew/<slug>/` and fills the `{{…}}` placeholders. The build is guided step by step
by `bootstrap/PROMPT.md`; anyone can run it on a fork of this repo.

| File | What it holds | Filled by |
|---|---|---|
| `member.json` | Name, pronouns, state dir, gate mark word, privacy filters, codebook | install.sh (placeholders) |
| `IDENTITY.md` | Who the member is and what they never do | install.sh, then the principal edits |
| `decisions.md` | How the principal decides, per kind of question, with measured accuracy | the build (distillation + backtest) |
| `facets.json` | Role lenses and category and skill ownership | the principal, when the codebook changes |
| `facets/` | Shared taste for each role lens | the build or the principal |
| `autonomy.md` | The dial: which kinds of question stay with the principal | the principal, at a gate |
| `measurements.md` | Every test of the member: backtests, interview, report verdicts | the build, then each report |
| `report.md` | The review report a body of work ends with | as is |
| `SKILL.md` | The Claude Code skill, installed to `~/.claude/skills/<slug>/SKILL.md` | install.sh |
| `interview.md` | The calibration interview, used when answered questions are few, and the question rounds that replace it for a principal with no Claude history | the build drafts its questions |
| `lens.md` | Optional: how the principal builds things, distilled from their own documents | the build (lens step) |
| `briefs/` | Briefs for the sub-agents that label, distil, backtest and write the lens | install.sh (placeholders) |

## Facets

A facet is a role lens of one assistant: one mind with lenses, never a separate assistant.
For example, the Planner lens selects the decision sections about planning and adds the
principal's taste for that role.

`facets.json` has these fields:

- `version` is `1`.
- `facets` maps lowercase ids matching `[a-z][a-z0-9-]*` to objects. Each object has a
  non-empty `label`, a `categories` list of codebook category strings, and a `skills` list of
  skill folder names.
- `exempt_skills` maps a skill folder name to a non-empty reason for sharing it across lenses.
- `skills_dir` is an optional non-empty path to the skill folders. Without it, `facet check`
  skips the skill-folder scan unless `--skills-dir` supplies a path.

Every codebook category must belong to exactly one facet. Every skill folder in `skills_dir`
must belong to exactly one facet or the exempt list. Hidden folders and plain files are ignored.
`skills_dir` expands `~`, while a relative path is read from the folder the command runs in, so
use an absolute or `~` path.

Shared taste lives in `facets/<id>.md`. Project-specific taste lives in
`compartments/<c>/facets/<id>.md`. The compartment wall applies: a load includes shared taste
and only the selected compartment's taste, never another compartment's taste. A facet without
a taste file still loads its `decisions.md` sections. Project compartments such as `p:example`
use `compartments/p-example/`; `all` and `unsorted` load no compartment taste.
`core-check` scans taste files only when `compartments.json`'s `core.files` lists them.

Run these commands from the kit root:

```bash
python3 scripts/crew_decisions.py --member crew/<slug>/member.json facet list
python3 scripts/crew_decisions.py --member crew/<slug>/member.json facet for scope
python3 scripts/crew_decisions.py --member crew/<slug>/member.json facet load planner
python3 scripts/crew_decisions.py --member crew/<slug>/member.json facet check
```

`facet load` accepts several ids, such as `facet load planner maker`, and accepts
`--compartment` and `--cwd` to select the compartment. Every facet command refuses with exit 4
in a fenced folder. A member without `facets.json` works exactly as before; only the `facet`
commands need it. When you change the codebook, update `facets.json` and run `facet check`.

## Privacy rules (every member)

- **The raw corpus never enters git.** Transcripts, the claude.ai export, the principal's
  documents, the mined `decisions*.jsonl`, round answers, labels and sub-agent inputs stay in the
  state dir (`~/.claude/state/<slug>/`).
- **Everything committed here is paraphrase.** Before a commit, `crew_decisions.py shingle` finds 0
  runs of 6 of the principal's words in a row, and a grep for personal topics finds nothing.
- **The default filters keep the work and drop the person.** Dropped whole: records on the
  principal's own health, family, legal matters and household money, and any record carrying a
  secret, an identifier of another person, an email address, a phone number or a run of 7+ digits
  (privacy wins over recall). Health or legal *work* stays, because those filters match first-person
  phrases ("my doctor").
- **Your own specifics stay out of git.** Folders, topics or names only you would know to drop go in
  `crew/<slug>/private.json`, which is gitignored and owner-only: its `filters` extend the
  member's, and any other key (a `codebook` with your own domains, say) replaces it. A *kit* folder
  passed as `install.sh --kit DIR` supplies that file, and any template files you keep privately
  (`DIR/crew/…`, copied over the template when `crew/<slug>/` is first filled).
- **A compartment map stays on the computer that builds the assistant.** Point private.json's
  "compartments" at a map file outside the assistant's folder, and put "compartments": true in
  member.json: the save carries only that line, so every other computer refuses to send its history
  once it has taken the new version. Until a computer takes it, that computer still sends; what it
  sent waits on the building computer and is never learned from. Voice won't save while the map is set
  only in private.json, written inside member.json, kept inside the assistant's folder, or written
  with a `~` path Voice can't place.
- **A shared claude.ai account is reviewed first.** Only conversations the principal marks as theirs
  are mined (`crew_decisions.py claudeai titles / mark / mine`).
