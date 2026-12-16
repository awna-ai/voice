# VF32: a live record is filtered with its compartment's own `personal` filter

Repo: this worktree (voice). Files you may change: `scripts/crew_decisions.py` and
`tests/crew_decisions_test.py` only. Follow `AGENTS.md` (invented fixtures only, no real person, no fixed
paths) and the TDD skill at `~/.codex/skills/tdd-skill/SKILL.md`.

## The gap

`mine_live` in `scripts/crew_decisions.py` drops each live record with the member-wide filters only:

```python
        reason = privacy(m, result)
```

The history miner picks the compartment's own override instead (`mining_filter(m, compartment, "personal")`).
A live record keeps its line's compartment (`live_record` copies `line["compartment"]` into the record when it
is a non-empty string), so `similar --compartment X` can show a live record that X's own `personal` filter
would have dropped.

## The change (decided; do not choose another)

In `mine_live`, replace that one line with:

```python
        reason = privacy(m, result)
        if reason is None and m.compartments is not None and "compartment" in result:
            reason = privacy(m, result, personal=mining_filter(m, result["compartment"], "personal"))
```

- A live record must pass **both** the member-wide filter and its compartment's own `personal` filter. A
  compartment override *replaces* the member-wide `personal` pattern (`mining_filter`), so using the override
  alone would keep a record the member-wide filter drops today whenever the override is narrower, and
  `similar --corpus state/decisions-live.jsonl` reads this file with no second filter. A live line names its own
  compartment (the live log writes it; nothing checks it against a folder the way the history miner's
  `own_record` does), so this miner fails closed: privacy only gets stricter. (Amended by V1 on 2026-12-16;
  V9's first version used the override alone.)
- `privacy(m, result)` is the member-wide check, so a record with no compartment, or a member with no compartment
  map, is filtered exactly as today (output byte for byte).
- Do **not** add `filtered_as` to live records. `merge` then keeps applying the member-wide filter to them too.
- A dropped record counts under `dropped["personal"]` (or `"secret"`), as now.

## Tests first (red before the change)

Add to `class Compartments` in `tests/crew_decisions_test.py`, next to
`test_mine_live_drops_a_line_a_later_fence_covers`, one test,
`test_mine_live_filters_a_record_with_its_compartments_own_personal_filter`:

1. Set `self.config["compartments"]["client"]["filters"] = {"personal": r"\bquarry\b"}`, call
   `self.save_config()` (or `self.h.write("compartments.json", self.config)`), and write
   `private.json` with the one live source (`{"name": "live", "kind": "live", "consent": "2026-10-20"}`).
   The member is `self.member` (its member-wide personal filter does not match `quarry`).
2. Write `state/live.jsonl` (`state = self.h.root / "state"`) with two lines built by `self.live_line(...)`
   (read that helper first; use invented text):
   - line A: `compartment` `"client"`, `work` under `~/projects/client/...`, question
     `"Move the quarry visit?"`;
   - line B: no `compartment` key (remove it if the helper adds one), question `"Move the quarry visit again?"`,
     `work` under `~/projects/work/...`.
   Both answered (the answer field equal to the pick), different timestamps.
3. Run `self.h.crew(self.member, "sources", "mine")`; assert exit 0; read `decisions-live.jsonl`.
   Assert line A is dropped and counted: stdout holds `dropped 1 personal records`; the only kept record is
   line B's question.
4. Byte-for-byte check: with `self.config["compartments"]["client"].pop("filters")` saved, run again and assert
   both are kept (`kept 2 answers`, `dropped 0 personal records`).
5. Map unset: also assert, through `self.c.mine_live` or a member without `"compartments"`, that a line with a
   `compartment` field and no map is filtered by the member-wide filter only (kept here, since `quarry` is not
   in it).
6. Both filters, not the override alone: with the `client` override set back to `\bquarry\b`, a live line in
   compartment `"client"` whose question holds the phrase the member-wide `personal` filter matches (read
   `ADA["filters"]["personal"]` in this test file; today it is `\bmy therapist\b`, so for example
   `"Move my therapist visit?"`) is still dropped and counted as personal. This case must go red against the
   override-only version (`privacy(m, result, personal=<the override>)`): check that by hand once, then restore.

Run: `python3 -m unittest tests.crew_decisions_test -k mine_live` (red on step 3 before the change, green
after), then `python3 -m unittest tests.crew_decisions_test` (all green).

## Done means

The new test fails before the change on its assertion (not an error), passes after it, and the whole
`tests.crew_decisions_test` suite is green. Do not commit; leave the changes in the working tree.
