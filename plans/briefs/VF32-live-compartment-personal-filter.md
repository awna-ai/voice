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
        personal = (mining_filter(m, result["compartment"], "personal")
                    if m.compartments is not None and "compartment" in result else None)
        reason = privacy(m, result, personal=personal)
```

- `privacy(..., personal=None)` already means "the member-wide filter", so a record with no compartment, or a
  member with no compartment map, is filtered exactly as today (output byte for byte).
- Do **not** add `filtered_as` to live records. `merge` then keeps applying the member-wide filter to them too,
  so a live record must pass both filters: privacy only gets stricter. (A live line's compartment is written by
  the live log, not checked against a folder the way the history miner's `own_record` is.)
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

Run: `python3 -m unittest tests.crew_decisions_test -k mine_live` (red on step 3 before the change, green
after), then `python3 -m unittest tests.crew_decisions_test` (all green).

## Done means

The new test fails before the change on its assertion (not an error), passes after it, and the whole
`tests.crew_decisions_test` suite is green. Do not commit; leave the changes in the working tree.
