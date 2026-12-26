# VF77 fix-up 5: phrases as people write them, and what exit 0 promises

From the Verifier's pass on fix-up 4, which failed on item 1. Test first: see each new case fail on its
assertion. Skills as in `VF77-check-text.md`, plus `plain-language` for the help. Invented names only. Commit
nothing; builds with `-j2`. Change only `builder/panel-runner/src/guard.rs`, `builder/cli/src/main.rs` (the
command's help) and `builder/cli/tests/check_text.rs`.

1. **One reading for the filters.** Replace `ordinary_spacing` with `filter_reading`, still read only by the
   member's filters and beside the form itself:
   - U+2019, U+2018 and U+02BC become `'`;
   - each run made of white space and the marks `>`, `#`, `*`, `_`, `~`, `` ` ``, `|`, `/`, `\` and `-` becomes one
     space, **unless a digit stands on both sides of it**, where the run stays as it is.
   So a phrase wrapped in a quoted reply (`> my`, line break, `> doctor`), marked up (`my *doctor*`) or
   hyphenated (`credit-card`) is found, and a row or column of numbers is not joined into one. Use one fixed
   `LazyLock<Regex>` and `replace_all` with a closure that looks at the characters beside the match. Sentence
   marks (`.`, `,`, `;`, `:`, `!`, `?`) are not in the list: they end a phrase.
2. **The dropped form.** Fix-up 4 wrote `\b` as `\u0008` with a plain replace, which also changes the `\b` in an
   escaped backslash (`\\b`), so `Peb\bble \\freight` stopped being found. Take the replace out and give
   `unescaped` a second argument, `short_controls: bool`: true decodes `\b` and `\f` too. The panel guard passes
   false, and this command reads both.
3. **The help says what exit 0 means.** In the command's long help, in plain words: exit 0 means none of the
   patterns Voice and the person listed was found in the text as it is written. It is not a promise that nothing
   private is in it. Say that a phrase broken inside a word, a different spelling or HTML between the words is
   not found. Keep every phrase the help test looks for, and add one for this.
4. **Tests.**
   - Command, with the filter phrase `hidden family detail`, short and after 8,001 characters of filler, broken
     before `family` by each of: LF and `> `, CRLF and `> `, LF and `>> `, LF and `// `, LF and `# `, LF and
     ` * `, LF and `- `, the literal escape `\n> `, ` **`, `-` and ` | `: exit 3, `private`.
   - Command, one member filter with a straight apostrophe, `robin's hidden trip`: the same words with each of the
     three other apostrophes are `private`.
   - Command: `Peb\bble \\freight` (literal text) with the listed term is `your term`; ordinary text stays exit
     0: a Markdown table of three-digit numbers, `100  200  3000`, and a sentence that ends on the first word
     of the phrase and starts the next with its second (`It was hidden. Family detail follows.`).
   - Every test from fix-ups 1 to 4 stays green.

5. **Line wraps undone, for every check** (added after a probe of the first build). A phone number wrapped after
   its hyphen (`202-555-`, line break, `0147`) or in a quoted reply (`202-555`, line break, `> 0147`) reads as
   clean. Add a fourth copy beside the three that `shared_text_findings` builds its five forms from,
   `unwrapped(form)`: each line break (`\r?\n`), with the spaces and tabs before it and the spaces, tabs and `>` marks
   after it, becomes one `\n`; when a hyphen that follows a letter or digit stands right before the break and a letter or
   digit comes after it, the break goes, and between two letters the hyphen goes too (`cus-`, break, `tody` is
   `custody`; `555-`, break, `0147` is `555-0147`). Two or more line breaks in a row stay a break. The
   literal escape `\n` needs nothing: `unescaped` reads it as a space.
   Tests, short and after 8,001 characters: `202-555-` LF `0147`, the same with CRLF, `> call 202-555` LF `> 0147`,
   `> call 202-555-` LF `> 0147` are found; `Peb-` LF `ble Freight` is `your term`; `hidden fam-` LF
   `ily detail` is `private`; `Order 1234` LF `5678 trees` and `- 12` LF `- 34` stay exit 0. In the help, say "A word
   broken without a hyphen" in place of "A phrase broken inside a word".

Run formatting, clippy for `voice-cli` and `voice-panel-runner` with warnings denied, the library tests of
`voice-panel-runner`, and `check_text.rs` without `model_server`.
