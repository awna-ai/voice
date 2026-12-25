# VF88: an answer to a job run's question is reported, and a day log's decision keeps its compartment

Card: `jchOMd91`. Code: `scripts/crew_decisions.py`. Tests: `tests/crew_hardening_test.py`,
`tests/crew_decisions_test.py`. Python 3.9 or newer, standard library only.

Skills: `~/.codex/skills/tdd-skill/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`. Read `AGENTS.md` first: this is a public repo, so every fixture is
invented and no real name appears anywhere.

Read these functions whole before you change anything: `answered_escalations`, `cmd_pending`, `queue_compartment`,
`cmd_record`, `path_compartment`, `safe_resolve`, `under`, `project_fenced`, `record_compartment`,
`check_compartments`, and the module docstring's `record` and `pending` entries.

## What is wrong

1. A question in a queue file names who asked it: `session <ref> (Autonomous on)` for a session, or
   `job run <job>/<run> (Autonomous on)` for a job run. `answered_escalations` keeps a question only when its header
   has the first form, so the principal's answer to the second kind is never printed by `pending`.
2. `record --work <path>` files the decision under the compartment of that path. A job run passes its day log,
   `<state_dir>/autonomous/<compartment>/<date>.md`, which lies in no declared folder, so the record gets a made-up
   project (`p:` plus the folder's encoded name) in place of `<compartment>`.

## Part 1: `answered_escalations`

- A question header with `session <ref> (Autonomous on)` works exactly as today: the event has `"session": "<ref>"`
  and no new key. Look for this form first, so a header that somehow holds both reads as it does today.
- Otherwise a header with the field `job run <run> (Autonomous on)`, straight after a ` · ` separator, is kept too.
  Its event has `"session": null` and `"run": "<run>"`, where `<run>` is the text as written (`helper/2026-09-01-r1`).
- Any other header stays unreported, for example `lane IN (Autonomous on)`, or `job run <run>` without
  `(Autonomous on)`.
- Everything after that is unchanged and applies to both: only the configured `queue_answerer`, never the member's own
  answer, the private filters, the newest question for a key wins, the compartment comes from `queue_compartment`.
- `cmd_pending` needs no change.

## Part 2: `cmd_record`

Add one helper next to `lexical_path`, and call it from `cmd_record` only:

`day_log_compartment(m, resolved)`: the compartment a job run's day log belongs to, or `None` when `resolved` is not
under one.

- `resolved` is the work path after `safe_resolve`. Compare it with the resolved `<state_dir>/autonomous`
  (`safe_resolve(m.compartments, ..., "/")[0]`), with `under`. The path must hold at least two parts below
  `autonomous`: the compartment's folder, then the file. A file directly in `autonomous/` returns `None`.
- The folder's name is the compartment's name with `:` written as `-`:
  - a name in `m.compartments["compartments"]` is that compartment (check this first, so a declared `p-app` stays `p-app`);
  - `p-<project>` is `p:<project>` when that matches `PROJECT_COMPARTMENT`. When `project_fenced` says the project is
    fenced, the answer is `"fenced"`;
  - `fenced` is `"fenced"`;
  - anything else raises `CompartmentConfigError("record: the day log's folder is not a known compartment")`
    (exit 2, nothing written). The name isn't printed.
- In `cmd_record`, keep the order: the cwd's fence, then the path's own fence (exit 4), then this. When it returns a
  compartment, it replaces the path's. `"fenced"` refuses with the same `Fenced("refusing: fenced")` (exit 4), and
  nothing is written. `work`, `fence_folder` and `fence_folder_resolved` are unchanged.
- Without a compartment map nothing changes.
- `path_compartment` itself doesn't change: `where`, `similar`, `pending` and `mine` read other paths with it.

Update the docstring: `pending` says an answer to a job run's question has a null `session` and its `run`; `record`
says a day log under `<state_dir>/autonomous/<compartment>/` files under that compartment.

## Red first

Write the tests, run them, and see each new one fail on its assertion before touching the script.

In `tests/crew_hardening_test.py`, beside `test_pending_answer_carries_body`, using `pending_queue`:

1. An answer by the configured answerer to a `job run helper/2026-09-01-r1 (Autonomous on)` question gives one
   `control-a` event with `session` `None` (the key present), `run` `helper/2026-09-01-r1`, and the body.
2. The same question answered by the member herself (`answered by <member's name>`), or by another answerer, gives no
   `control-a` event.
3. A `session` question's event has no `run` key, and its whole dict equals what it is today.
4. `lane IN (Autonomous on)` and `job run helper/r1` without `(Autonomous on)` give no `control-a` event.
5. A key asked by a job run, answered, then asked again by a job run gives the new `control-q` only.

In `tests/crew_decisions_test.py`, class `Compartments`:

6. Extend the pattern of `test_pending_queue_uses_project_folder_for_questions_and_answers`: a `job run` answer is
   printed once, under the queue's compartment, with `--compartment` set to it; a second `pending` prints nothing;
   `--compartment` set to another prints nothing.
7. `record --work <state_dir>/autonomous/work/2026-09-01.md` is filed under `work`, once by flags and once by
   `--stdin`. `autonomous/p-app/…` is filed under `p:app`. A declared compartment named `p-app` wins over `p:app`.
8. A day log reached through a link to the state folder, and one written with `..` (`autonomous/client/../work/x.md`,
   both folders made), are filed under `work`.
9. `autonomous/fenced/x.md`, and `autonomous/p-<the fenced folder's project name>/x.md`, exit 4 and write nothing.
10. `autonomous/nowhere/x.md` exits 2 with the message above, without the folder's name, and writes nothing.
11. `autonomous/2026-09-01.md` is filed as before this change; so is a path in another folder named `autonomous`.
12. Without a map, a record made with a day log has no `compartment` key.

Don't loosen or delete an existing test. Don't touch any other file. Don't commit: the sandbox can't write the
worktree's git folder. Run `python3 tests/crew_hardening_test.py` and the touched classes of
`python3 tests/crew_decisions_test.py` (`python3 -m unittest` form is fine too), and report the red output, then the
green output, and anything you left out.

## Follow-up after the reviews

Keep the whole follow-up under 55 added lines, tests included.

1. `day_log_compartment`, the `p-<project>` branch: `project_fenced(project)` alone misses two fences that the path
   checks hold. Answer `"fenced"` as well when `project_fenced` says so for `encode(project)` (a fence on
   `~/projects/zz.secret` or `~/projects/zz_secret`, folder `p-zz.secret` or `p-zz_secret`), and when
   `<hub path>/<project>` is fenced for any of the map's `hub` paths, by `path_compartment(m.compartments, <that path>, "/")`
   (a fence on `<hub>/zzsecret`, folder `p-zzsecret`). A map with no `hub` still works. Red first: one test in
   `Compartments` with a subtest for each of the three fences, exit 4 and nothing written, and one beside them that
   shows `p-app` still files under `p:app` with the hub configured.
2. `answered_escalations`: the run is `<job>/<run>`, so match `[A-Za-z0-9._-]+/[A-Za-z0-9._-]+` in place of `\S+`. Red
   first: add `job run helper (Autonomous on)` and `job run helper/r1?x=1 (Autonomous on)` to
   `test_pending_job_answer_requires_autonomous_field`'s cases.
