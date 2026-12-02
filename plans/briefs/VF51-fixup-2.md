# VF51 fix-up 2: walk the cwd as written, so a `..` after a link is followed as the system follows it

From VF51's Verifier (should-fix) and security review (medium), both measured: `record_cwd_drop_reason` and
`cmd_mine` hand `cwd_resolution` the value of `lexical_path(cwd, None)`, which runs `os.path.abspath` and so removes
`..` by spelling before any link is followed. With the link `~/work4 -> ~/projects/acme4` and the fence
`~/projects/acme4/secret`, the cwd `<home>/work4/../acme4/secret` is really the fenced folder, yet it is walked as
`<home>/acme4/secret`: the message is mined, no `fence_folder_resolved` is written, and a later fence never hides it.
`cmd_record` already walks the path as written (`absolute_path`), and `walk_resolve` handles `..` after resolving the
links before it.

## The change (only this)

In `scripts/crew_decisions.py`:

1. `record_cwd_drop_reason`: under a map (`c is not None and resolutions is not None`), take
   `spelling_path = lexical_path(cwd, None)`. If it is `None` (a cwd that stays relative, such as `work/x` or
   `~other/x`), return `"fenced"` (fails closed: it can't be placed). Otherwise call
   `cwd_resolution(c, absolute_path(cwd, "/"), resolutions)` (the path as written, `..` kept) and return
   `"fenced"` when it says so. Keep the literal checks before it unchanged.
2. `cmd_mine`: where it sets `fence_folder_resolved`, call `cwd_resolution(m.compartments, absolute_path(cwd, "/"),
   resolutions)` instead of passing `spelling_path` (the same cache key as step 1, so a cache hit). `fence_folder`
   itself stays `fold(encode(lexical_path(cwd, None)))`, unchanged.
3. `cwd_resolution`: rename its parameter `spelling_path` to `path` and say in the docstring that it gets the cwd
   as written (absolute, `..` kept), never a normalised one.
4. `.ai/DECISIONS.md`, the VF51 entry: after "so nothing inside a fence is read.", add the sentence
   "The cwd is walked as written, so a `..` after a link goes up from where the link leads, as the system does."
   and change "A cwd whose links can't be followed (a part that is a file, a folder it may not read) is dropped
   too." to "A cwd whose links can't be followed (a part that is a file, a folder it may not read), or that is not
   an absolute or `~/` path, is dropped too."

## Tests first

Add to `class Compartments` in `tests/crew_decisions_test.py`, beside the other VF51 tests and in their style (a
resolved test home, `excluded_folders` set to `"garden-club"`, `self.h.run(CREW, …, env={"HOME": str(home)})`):

- `test_mine_follows_dotdot_after_a_link_as_the_system_does`: real folders `home/projects/acme4/secret/` and
  `home/projects/sib/deep/`, the link `home/work4 -> home/projects/acme4`.
  - With fences `["~/garden-club", "~/projects/acme4/secret"]`: a message with cwd `<home>/work4/../acme4/secret` is
    dropped (`mine` keeps 0, stdout has `, 1 fenced records`).
  - With fences `["~/garden-club"]`: a message with cwd `<home>/work4/../sib/deep` is kept with
    `fence_folder_resolved` equal to `fold(encode(<home>/projects/sib/deep))`; then with `~/projects/sib` added as a
    fence, `similar --compartment all --corpus mined.jsonl --query <text> --json` returns `[]`.
- `test_mine_drops_a_relative_cwd_under_a_map`: under a map, messages with cwds `work/x` and `~other/x` are both
  dropped (`, 2 fenced records`); with the no-map member both are kept.

Run them first against the current code and keep the red output (each must fail on an assertion). Then make the
change, and run `python3 -m unittest tests.crew_decisions_test` from the repo root: all green. Change no other test.
Don't commit (your sandbox can't write `.git`); leave everything in the working tree. Report the red lines and the
green summary line.
