# VF91a: a filter finds its phrase when formatting or a line wrap breaks it (Rust)

You are changing Voice's Rust workspace. Read `AGENTS.md`, `.ai/PROJECT.md` and, in `.ai/DECISIONS.md`, the entry for
`voice check-text` (2026-12-26) first. Load `~/.codex/skills/tdd-skill/SKILL.md`,
`~/.codex/skills/security-and-hardening/SKILL.md`, `~/.codex/skills/code-quality/SKILL.md`,
`~/.codex/skills/source-driven-development/SKILL.md` and `~/.codex/skills/project-config/SKILL.md`.

Test first: write each test, see it fail **on its assertion**, then make it pass. Invented names and phrases only: this
repository is public. Commit nothing. Build with `-j2`, and use this worktree's own `target`.

## The problem

A member's `personal` and `secret` filters are regular expressions written with single spaces, such as `credit card`.
`Filters::kind` and `Filters::lines` (`builder/ingest/src/filters.rs`) search the text as it stands. So `credit card` over two
lines, with a no-break space, in bold, or with a hidden character in it is not found by the privacy check, the history
readers, the growth loop or the panel guard. Rewriting the text was tried in VF77 and can't work in general: a copy that
takes a mark out also takes out the filter's own mark. So this slice changes the **pattern**.

## What to build

`personal` and `secret` each run twice: the filter exactly as written on the raw text (unchanged), and a **looser pattern** on
a **plain copy** of the text. A finding from either counts. Nothing that is found today may be lost, and no filter that
compiles today may be refused: if the looser pattern can't be made or doesn't compile, only the filter as written runs.
`excluded_folders`, `pasted_prefixes`, `check_pattern` and every public signature stay as they are.

New file `builder/ingest/src/filters/loose.rs` (keep `filters.rs` as the parent module), with two functions and nothing about members:

### 1. `plain(text) -> String` (one pass over the characters)

Each character becomes exactly one character (or is dropped, for the `\r` of a `\r\n`), so newlines keep their count:

- `\r\n` becomes `\n`. A lone `\r`, U+000B, U+000C, U+0085, U+2028 and U+2029 become `\r`.
- A hidden character becomes U+200B: the shared `INVISIBLE` list in `anonymize.rs` (make its `invisible` function `pub(crate)`,
  and don't copy the list), plus U+2800, U+FFF9 to U+FFFB, U+1BCA0 to U+1BCA3, U+E0080 to U+E00FF, and every control character
  except `\n`, `\r` and `\t`. Leave the shared list itself alone: other checks depend on it.
- Any other white space, tab included, becomes a space.
- U+2018, U+2019 and U+02BC become `'`. U+2010 to U+2015 and U+2212 become `-`. U+FF01 to U+FF5E become their ASCII form.
- Everything else stays.

If the plain copy equals the text, reuse the text (`Cow`).

### 2. `loosen(pattern) -> Option<String>`

A small tokenizer over the pattern's own text, then a printer. Not `regex-syntax`: Python gets the same function next (VF91b) and is held
to the same table, so keep it simple enough to write again in Python. Return `None` for anything it does not understand
(verbose mode, any `(?` group other than `(?:`, `(?P<name>`, `(?<name>` and a bare flag group or `(?flags:` without `x`,
an unclosed group or class).

A **sequence** is one branch of an alternation, at the top level or in a group. Its **atoms**, each with its own quantifier (a
trailing `?` for lazy included), are:

- **word**: a letter or digit standing for itself.
- **mark**: any other literal character that isn't white space, escaped (`\.`, `\-`, `\#`) or not.
- **gap**: a space or an escaped space, `\s`, or a bracket class holding only white space (`\s`, `\t`, a space), and any of
  `. , - / _ | * # ~ > \ :` as well. A class with no white space in it is not a gap.
- **group**: `( … )`, loosened inside by the same rules.
- **other**: everything else that consumes a character: `.`, `\d`, `\w`, a bracket class, `\p{…}`, `\x..`. Copied as written.
- Not atoms, copied as written: `^`, `$`, `\A`, `\z`, `\B`, flag groups. `\b` is printed `_*\b_*`, so `_my doctor_` in Markdown is
  found and `my_doctor_name` still isn't.

Printed pieces (U+200B written `\x{200B}`; call it Z here). Every class must be valid in Rust's `regex`:

- `W`, inside a word: `(?:Z|-[ Z]*[\n\r][ >Z]*)*`. A hidden character, or a hyphen at a line wrap.
- `M`, marks beside a mark: ``[*_~`|>\\Z]*``, and after a mark also an optional line break: `(?:[ Z]*[\n\r][ >Z]*)?`.
- `G`, for a gap: one or more of white space, Z and `` > # * _ ~ ` | / \ - ``.

Rules, for each atom that is not first in its sequence (so a match never starts in the junk before a phrase):

- word or group after a word or group: put `W` before it. With a quantifier, the junk goes inside: `s?` after `r` prints `(?:Ws)?`.
- a mark after anything, and anything after a mark: `M` between them (after a mark, with the optional line break). For a mark
  that is a hyphen, a wrap right after it is the same line break, so `x-ray` is found as `x-` / `ray`.
- a gap prints `G`; with a quantifier that allows none (`?`, `*`, `{0,…}`) it prints `(?:G)?`, else plain `G`. A gap class that also
  names a mark `G` doesn't have (such as `.`) keeps that too: `(?:<class as written>|G)`.
- **Digits are left alone.** A gap or a mark, with no literal letter and no word-like group (one that has a literal letter and no
  `other` atom) on **either** side, is printed as written with no junk. A literal digit counts as a letter here, because
  `plan 9 2024 budget` names its own digits. A missing neighbour (the start or end of the sequence) counts as not a letter.
  So `\d{3}[-. ]\d{4}` is unchanged, and `participant\s+\d+` is loosened.
- `other` atoms get no junk of their own.

Group headers, names and quantifiers are copied. A capture group stays one.

### 3. In `Filters`

Compile the looser pattern with the same flags and a larger `size_limit` (100 MiB), so a long filter still gets one. A test builds a
filter of 20,000 letters with `|` every 12 and finds a wrapped phrase with it. `kind`: secret by either reading wins over personal by either.
`lines`: hits of both, one entry per line, secret winning, as now; a looser hit's line is the line of its first character that
isn't in `G` (count the `\n` before it in the plain copy). Make the plain copy once per call, not per pattern.

Any error text stays the same words, and nothing prints a filter or a matched word.

## The shared table

`builder/ingest/tests/fixtures/loose_patterns.json` (or beside the existing fixtures, if this crate already has a home for them): a list of
`{ "pattern", "loose" }`, with `loose` null where `loosen` gives `None`, at least 25 rows, one per rule above and the shipped template's trickier
shapes (`account (?:number|no\b|num)`, `mediat(?:ion|or)`, `-----BEGIN`, `passw(or)?d`, `\(?\b\d{3}\)?[-. ]\d{3}`). The Rust test reads it; VF91b's Python
test will read the same file.

## Tests

In `builder/ingest/tests/filters.rs`, with invented filters:

1. The table, every row; and every `loose` in it compiles.
2. **Found now**, each by `kind` and by `lines` with the right line, alone and after three clean lines. `maple orchard`: over a line break, CRLF, a lone CR,
   a tab, two spaces, a no-break space, U+2028, `**maple** orchard`, `_maple orchard_`, `> maple` / `> orchard`, `maple orch-` / `ard`, a U+200B inside a word, a U+00AD at a wrap,
   one hidden character between the words and another inside one, U+2800, U+FFF9, U+1BCA0 and U+E0080 in both places, full-width letters. `x-ray results`: `x-**ray** results`,
   `**x**-ray results`, `x-ray/results`, `x-ray - results`, and over three lines `x-` / `ray res-` / `ults`. `c# lessons`: `c**#** lessons`, `c\# lessons`. `blue/green house`: `blue/**green** house`, `blue/` /
   `green house`. `garden_club dues`: `garden\_club dues`. `ops \| legal review`: `ops | legal **review**`. `plan 9 2024 budget`: `plan 9/2024 budget`. `robin's notes`: with U+2019.
3. **Still clean**: `Order 1234` / `5678 trees` with the template's filters; `maple` and `orchard` with another word between; `my_doctor_name` for `\bmy_?doctor\b` is as it is on
   the filter as written; `token_count` for `\btoken\b`; `maples orchard`.
4. **Nothing lost**: for the template's filters and ten invented ones, over at least 2,000 generated texts (a fixed seed, no new dependency), every kind and line the filter as
   written finds is in the answer.
5. A filter that `loosen` gives up on (`(?x) my doctor`) still compiles and still finds what it found.
6. The privacy check (`check.rs`) reports a wrapped phrase in a tracked file at the line where it starts: one test through its public function.
7. Time: 64 KiB of ordinary prose, of `-`, of `*`, and of `maple ` followed by hyphens and hidden characters, with the template's filters: print the times from an
   `#[ignore]`d test; assert no bound in the normal run.

Then change every existing test whose expectation this correctly changes, and list each one in your last message with the reason. If a Python parity test now
differs because Rust finds more, don't change Python (VF91b does): narrow the test's text if it was accidental, and otherwise stop and say so.

## Done when

`cargo fmt --all --check`; `cargo clippy --locked -j2 -p voice-ingest -p voice-panel-runner -p voice-grow -p voice-cli --all-targets -- -D warnings`; and `cargo test --locked -j2` for
`voice-ingest`, `voice-panel-runner` and `voice-grow` are green. Report the commands you ran, their results and anything you left out. Change nothing outside
`builder/ingest`, and in it only what this needs.
