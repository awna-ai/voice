# VF73: merge applies a record's compartment `personal` override too, when mine did not stamp `filtered_as`

Card VF73 (`EPFj61FT`, Persona Builder board). Follow-up to VF32. It changes `scripts/crew_decisions.py` (one
function, `cmd_merge`) and `tests/crew_decisions_test.py` (one new test), and nothing else outside this brief and the
record.

## Why

`cmd_merge` re-runs the privacy filters over every input record. Today it picks one `personal` filter per record:

- a record stamped `filtered_as` equal to its own `compartment` (and the member has a compartment map) is filtered
  with that compartment's `personal` override only (`mining_filter(m, r["compartment"], "personal")`);
- every other record is filtered with the member-wide filter `m.personal` only.

Live records (`sources mine` → `state/decisions-live.jsonl`) carry a `compartment` but never `filtered_as` (VF32 chose
that on purpose). So when a compartment's `personal` override is tightened after a mine, `merge` does not apply it to
those records; only the next `sources mine` does. Since VF32, `mine_live` drops a live record when **either** the
member-wide filter **or** its compartment's override matches. `merge` must use that same both-filters rule for every
record that is not stamped.

## The change (decided; do not choose another)

### 1. The test first (red)

Add this method to the class `Compartments` in `tests/crew_decisions_test.py`, directly after the existing
`test_mine_live_filters_a_record_with_its_compartments_own_personal_filter`. Use exactly these steps and assertions;
the names below (`self.h`, `self.live_line`, `self.save_config`, `self.config`, `self.member`, `ADA`) already exist
in that class and file.

```python
    def test_merge_filters_an_unstamped_record_with_its_compartments_own_personal_filter(self):
        self.h.write("private.json", {"sources": [{"name": "live", "kind": "live", "consent": "2026-10-20"}]})
        state = self.h.root / "state"
        state.mkdir()
        client = self.live_line(compartment="client", work="~/projects/client/notes/x.md",
                                question="Move the quarry visit?")
        work = self.live_line(timestamp="2026-10-20T11:00:00Z", question="Move the quarry visit again?")
        work.pop("compartment", None)
        (state / "live.jsonl").write_text("".join(json.dumps(line) + "\n" for line in (client, work)))
        proc = self.h.crew(self.member, "sources", "mine")
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("kept 2 answers", proc.stdout)
        mined = [json.loads(row) for row in (state / "decisions-live.jsonl").read_text().splitlines()]
        self.assertEqual([r["question"] for r in mined], [client["question"], work["question"]])
        self.assertEqual(mined[0]["compartment"], "client")
        self.assertTrue(all("filtered_as" not in r for r in mined))

        def merged(member, out):
            proc = self.h.crew(member, "merge", "--in", "state/decisions-live.jsonl", "--out", out)
            self.assertEqual(proc.returncode, 0, proc.stderr)
            return proc, [json.loads(row) for row in self.h.read(out).splitlines()]

        proc, loose = merged(self.member, "loose.jsonl")
        self.assertIn("dropped 0 personal records", proc.stdout)
        self.assertEqual([r["question"] for r in loose], [client["question"], work["question"]])

        self.config["compartments"]["client"]["filters"] = {"personal": r"\bquarry\b"}
        self.save_config()
        proc, tight = merged(self.member, "tight.jsonl")
        self.assertIn("dropped 1 personal records", proc.stdout)
        self.assertEqual([r["question"] for r in tight], [work["question"]])
        self.assertEqual(tight[0], loose[1])

        no_map = self.h.member(ADA, "no-map.json")
        proc, unmapped = merged(no_map, "unmapped.jsonl")
        self.assertIn("dropped 0 personal records", proc.stdout)
        self.assertEqual(unmapped, loose)
```

If `self.h.read(out)` does not read a path relative to the harness root, read `(self.h.root / out).read_text()`
instead; change nothing else in the test. If `tight[0] == loose[1]` fails only because of the `split` field, compare
the two dicts with `split` removed from both and say so in your report.

Run, from the repo root:

```
python3 -m unittest tests.crew_decisions_test.Compartments.test_merge_filters_an_unstamped_record_with_its_compartments_own_personal_filter -v
```

It must FAIL on the assertion `dropped 1 personal records` (today's `merge` keeps both records). If it fails any
other way (an error, a different assertion), stop and report the output; do not change the code to fit.

### 2. The fix (green)

In `scripts/crew_decisions.py`, `cmd_merge`, replace these lines:

```python
            personal = (mining_filter(m, r["compartment"], "personal")
                        if m.compartments is not None and isinstance(r.get("filtered_as"), str)
                        and r["filtered_as"] == r.get("compartment") else m.personal)
            reason = privacy(m, r, personal=personal)
```

with:

```python
            stamped = (m.compartments is not None and isinstance(r.get("filtered_as"), str)
                       and r["filtered_as"] == r.get("compartment"))
            reason = privacy(m, r, personal=mining_filter(m, r["compartment"], "personal") if stamped else m.personal)
            if (reason is None and not stamped and m.compartments is not None
                    and isinstance(r.get("compartment"), str)):
                reason = privacy(m, r, personal=mining_filter(m, r["compartment"], "personal"))
```

Rules this keeps, which you must not change:

- A stamped record (its `filtered_as` is a string equal to its `compartment`, and the member has a map) is filtered
  with its compartment's override only, as today.
- A record with no `compartment`, or a `compartment` that is not a string (the existing test feeds `compartment=[]`;
  `mining_filter` would raise on it), or a member with no map, is filtered with `m.personal` only, byte for byte as
  today.
- The secret filter is unchanged: `privacy` checks it first on every call.

Keep the line lengths under 120 characters (the file's style). Run the same command as in step 1: it must pass.

### 3. The docstring

In `cmd_merge`'s docstring, replace these two sentences:

```
    Older mines without filtered_as use the member filter, failing closed. Live records carry no filtered_as, so a
    compartment personal override tightened since the mine reaches them at the next sources mine, not here."""
```

with:

```
    A record without a matching filtered_as (live records, older mines) is dropped when the member filter or, for a
    member with a map, its compartment's own personal override matches, failing closed."""
```

Keep the first three docstring sentences exactly as they are.

### 4. Checks

From the repo root, run and report the result of each:

1. `python3 -m unittest tests.crew_decisions_test.Compartments tests.crew_decisions_test.CompartmentFilterCommands`
   (both classes must pass; they hold every existing merge and live-filter test).
2. `python3 -m pyflakes scripts/crew_decisions.py tests/crew_decisions_test.py` if `pyflakes` is installed; if it is
   not, say so and skip it.

Do not run the whole suite (the reviewer runs the gate); do not commit; do not touch any other file, test or helper.

Skill: `~/.codex/skills/tdd-skill/SKILL.md` (red, then green). The repo is public: no real person's name, handle or
path in anything you write, and only the invented fixtures above.
