# VF92: an allowed phrase must not hide a longer private match that overlaps it

Card: https://trello.com/c/LaB7B0l1. Branch `lane-v1/vf92`, stacked on `lane-v1/vf77` (VF77 lands first).
Read `AGENTS.md` first. This is a public repo: invented phrases only, no real person, no fixed path.
Work test-first, by `~/.codex/skills/tdd-skill/SKILL.md`; hold `~/.codex/skills/code-quality/SKILL.md` and
`~/.codex/skills/security-and-hardening/SKILL.md`. Do not commit; leave the change in the working tree.

## The bug

`private.json`'s `anonymizer.allow` lists phrases that may stay. `mask_with` in
`builder/ingest/src/anonymize/scan.rs` blanks each allowed phrase, then puts back every finding ("hit") that reaches
past the allowed phrase, so the later scan still finds it. It collects the hits with `find_iter` (and `captures_iter`),
which never returns two matches that overlap, and returns one match per start. So a hit that lies wholly inside an
allowed phrase hides every other match that starts inside that hit. Two forms, both wrong today, both read as clean:

1. A later start. Pattern `maple orchard|orchard budget`, allow `maple orchard`, text `maple orchard budget`.
2. The same start, a longer match. Pattern `maple orchard|maple orchard budget`, same allow, same text: the regex crate
   prefers the first alternative, so the longer match is never returned.

There is a third loss, in putting a hit back. A pattern with `\b`, `\B`, `^` or `$` looks at the one character beside the
match. Pattern `\Bchard budget`, allow `maple orchard`, text `maple orchard budget`: the hit is found and put back, but
the `r` before it stays blank, so `\B` no longer holds and the later scan misses it.

## The rule that makes the fix small

Only a hit that lies wholly inside ONE allowed range can hide another match. (A hit that reaches past is put back and is
itself a finding.) So: keep `find_iter` as it is, and only for a hit inside an allowed range look again at every
character start within that hit, asking for the LONGEST match that starts exactly there. The longest match reaches past
the allowed range if any match from that start does. Nothing else is searched again.

## What to build

1. **Dependency.** In `builder/ingest/Cargo.toml` add
   `regex-automata = { version = "=0.4.18", default-features = false, features = ["std", "syntax", "meta", "nfa-pikevm"] }`.
   It is already in `Cargo.lock` as `regex`'s own engine, at that version. `Cargo.lock` must gain only the new line in
   `voice-ingest`'s dependency list: no version may change. You have no network; use `--offline`. No feature it turns
   on may remove one that `regex` has.
2. **New file `builder/ingest/src/anonymize/overlap.rs`** (module `overlap`, private to `anonymize`), holding:
   - `Allowed`: the allowed ranges, built once from a `Vec<Range<usize>>`. `holds(&self, hit: &Range<usize>) -> bool` is
     true when ONE allowed range contains the whole hit (two touching allowed ranges never add up; a test pins that).
     Sort by start and keep the running maximum of the ends, so `holds` is a binary search (`partition_point`) and not a
     walk over every range: a hit is held when the greatest end among the ranges that start at or before `hit.start` is
     at least `hit.end`.
   - `Pattern`: one compiled search in two forms: `first`, the `regex::Regex` used today, and `longest`, a
     `regex_automata::meta::Regex` built from the same source with the same case setting and the same size limit
     (`nfa_size_limit`), and `match_kind(MatchKind::All)`. A build failure of either is an error; never skip the second
     form quietly. Methods: what `scan.rs` needs of `first` (`find_iter` returning ranges, `is_match`), and
     `reaching(&self, text, allowed)`, which returns every hit of `first` that is not held, plus, for each held hit, the
     longest match at each character start in that hit (always including the hit's own start, so an empty hit works) when
     that match is not held. Use `Input::new(text).span(start..text.len()).anchored(Anchored::Yes)`: a span keeps the
     characters before `start` visible to `\b`. Never slice the text.
   A doc comment on `reaching` gives the rule above in two or three lines: why starts inside held hits are enough.
3. **`rules.rs`**: `Rules.patterns` becomes `Vec<Pattern>`. The error text for a bad pattern, the 1000-byte limit, the
   1 MiB compile limit and case-insensitivity stay as they are.
4. **`detect.rs`**: each detector holds a `Pattern`. Move the exemptions (reserved email domains, the private host's next
   characters, the standards' ticket prefixes) into one function that takes the kind, the text and the range and says
   whether the match counts, used by both paths: `find(text)` (as today) and a new `reaching(text, allowed)`. The ticket
   prefix is the part before the last `-` of the match, so the capture group and `captures_iter` can go. An exempt hit
   that is held must still have its inner starts looked at, so apply the exemption after the search, not before.
5. **`scan.rs`**: `mask_with` builds an `Allowed` and restores only reaching hits: the closure becomes
   `FnOnce(&Allowed) -> Vec<Range<usize>>`. When it puts a hit back it also puts back the one character on each side of it
   (whole characters, never half of one), with a comment saying why: regex looks at most one character past a match.
   `BUILTIN_MASKS` stay plain regexes: they are allowed phrases, not findings.
6. **Terms** (`term_hits`): the bounded searches already look at every start. The unbounded one uses `find_iter`: make it
   look at every start too, by sharing `terms::matches`'s loop and not by copying it. A term's end is fixed by its start,
   so terms need no longest form. Term hits are then filtered with `Allowed` like the others.

Keep each file on one job, the flow top to bottom, and no comment that only restates the code. Nothing outside
`builder/ingest`, `Cargo.lock` and the one CLI test changes. No behavior changes when `allow` is empty.

## Tests first (write them, see each fail for the reason given, then build)

New file `builder/ingest/tests/anonymize_overlap.rs`, through the public API (`anonymize::file`, `text_kinds`,
`pattern_kind`). Each case checks the kind, and for `file` the line.

- red: form 1 and form 2 above, in `file`, `text_kinds` and `pattern_kind`;
- red: `\Bchard budget` above, and a pattern that ends with a boundary inside a second allowed phrase;
- red: form 1 where the allowed phrase stands on line 3 of a text, reported on line 3;
- red: form 1 with full-width or accented letters around the phrase (byte offsets are not character offsets);
- red, built-in: an address like `10.10.1.2.3` with `10.10.1.2` allowed (`private address`); two emails sharing a middle
  (`a@b.co@c.co` shape, built at run time as the other tests do) with the first allowed (`email`);
- red, exempt then real: the first email's domain is a reserved one, it is allowed, and the second is real;
- red, term: a term whose unbounded form overlaps itself, such as `anaana` in `xanaanaanax`, with the first copy allowed;
  choose one that really is missed today and say why in a comment;
- green before and after: the same phrases as TWO patterns; the allowed phrase alone, for each pattern above; the allowed
  phrase twice in a row; two allowed phrases that touch still don't add up; a match that lies wholly inside another,
  longer allowed phrase stays clean.
- a check against a slow, obvious oracle, in the unit tests of `overlap.rs`: for a fixed list of small patterns
  (alternations both ways round, lazy and greedy repeats, an optional tail, an empty match) and every text up to 7 letters
  over `ab `, with every single allowed range of 1 to 4 characters, `reaching` returns something exactly when some slice
  `[start, end)` that is not held matches `\A(?:pattern)\z`. (The listed patterns use no `\b`, `^` or `$`, so a slice is
  a fair test.) Keep it under 5 seconds in a debug build; shrink the sizes if not.

One case in `builder/cli/tests/check_text.rs`, in that file's style: the card's case through `voice check-text` exits 3
with `your pattern`, and the allowed phrase alone exits 0.

## Check before you stop

`cargo fmt`, `cargo clippy --offline --locked -p voice-ingest -p voice-cli --all-targets -- -D warnings`,
`cargo test --offline --locked -p voice-ingest`, and `cargo test --offline --locked -p voice-cli --test check_text` and
`--test anonymize`, two test threads at most (`-j 2`, `RUST_TEST_THREADS=2`). Report which tests you saw red first, with
the failure, and anything you left out or could not run.
