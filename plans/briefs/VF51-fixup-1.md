# VF51 fix-up 1: one existing test's field set learns `fence_folder_resolved`

After VF51 (`be9ce4d`), `tests/crew_decisions_test.py`
`Compartments.test_mine_prefers_record_cwd_folder_for_duplicate_ids` fails in its five subtests with a cwd. Cause,
checked: that test's cwds sit under `TEST_HOME`, a temporary folder under `/var/folders/…`, and on a Mac `/var` is
a link to `/private/var`. VF51 now resolves a mined cwd's links under a compartment map, so the record carries
`fence_folder_resolved` (the `/private/var/…` spelling) beside `fence_folder`. That is the intended behaviour (the
same thing `record` does), not a regression. On a computer where the test home has no link on its path, the
spelling is the same and no field is written.

## The change (only this)

In that test, where the expected `fields` set gets `"fence_folder"` when `cwd is not None`, also compute the
expected resolved spelling and expect the field exactly when it differs:

```python
if cwd is not None:
    fields.add("fence_folder")
    written = TEST_HOME / cwd[2:]
    resolved = self.c.fold(self.c.encode(os.path.realpath(written)))
    if resolved != self.c.fold(self.c.encode(written)):
        fields.add("fence_folder_resolved")
        self.assertEqual(rows[0]["fence_folder_resolved"], resolved)
```

(`os.path.realpath` is non-strict: it resolves the links on the part of the path that exists and keeps the rest as
written, which is what VF51's walk does for these fixtures, none of which crosses a fence.) Don't change any other
line, test or file.

## Checks

- `python3 -m unittest tests.crew_decisions_test` from the repo root: all green.
- Then each other suite: `for t in tests/crew_*_test.py; do python3 -m unittest "tests.$(basename "$t" .py)" || break; done`.
- Don't commit (your sandbox can't); leave the change in the working tree. Report the summary line of each run.
