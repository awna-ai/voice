//! The person's own patterns are found past formatting and line wraps, and an allowed phrase still quiets them.
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};
use voice_ingest::anonymize::{self, FileResult, Mapping, Rules};

const KIND: &str = "your pattern";

fn rules(value: Value) -> Rules {
    Rules::from_value(Some(&value), Path::new(".")).unwrap()
}

fn file(text: &str, rules: &Rules) -> FileResult {
    anonymize::file(
        Path::new("SKILL.md"),
        text.as_bytes(),
        rules,
        &mut Mapping::default(),
    )
}

/// What each of the three readers says: the lines `file` refuses, then the kinds, then the pattern alone.
fn readers(text: &str, rules: &Rules) -> (Vec<(usize, &'static str)>, Vec<&'static str>, bool) {
    let lines = match file(text, rules) {
        FileResult::Refused(found) => found.into_iter().map(|f| (f.line, f.kind)).collect(),
        FileResult::Kept(_) => vec![],
        other => panic!("{text:?}: {other:?}"),
    };
    (
        lines,
        anonymize::text_kinds(text, rules).into_iter().collect(),
        anonymize::pattern_kind(text, rules).is_some(),
    )
}

fn found(texts: &[&str], rules: &Rules) {
    let missed: Vec<_> = texts
        .iter()
        .flat_map(|text| [(*text).to_owned(), format!("one\r\ntwo\nthree\n{text}")])
        .filter_map(|text| {
            let line = if text.starts_with("one") { 4 } else { 1 };
            let got = readers(&text, rules);
            (got != (vec![(line, KIND)], vec![KIND], true)).then_some((text, got))
        })
        .collect();
    assert!(missed.is_empty(), "missed: {missed:#?}");
}

fn clean(texts: &[&str], rules: &Rules) {
    let wrong: Vec<_> = texts
        .iter()
        .map(|text| (text, readers(text, rules)))
        .filter(|(_, got)| *got != (vec![], vec![], false))
        .collect();
    assert!(wrong.is_empty(), "wrongly found: {wrong:#?}");
}

#[test]
fn own_patterns_are_found_past_formatting_and_wraps() {
    let r = rules(json!({"patterns": ["maple orchard"]}));
    found(
        &[
            "maple orchard",
            "maple\norchard",
            "maple\r\norchard",
            "maple\torchard",
            "maple  orchard",
            "maple\u{a0}orchard",
            "maple\u{2028}orchard",
            "**maple** orchard",
            "_maple orchard_",
            "maple\n> orchard",
            "maple orch-\nard",
            "maple orch-\r\n  ard",
            "ma\u{200b}ple orchard",
            "maple\u{200b}orchard",
            "maple\u{2800}orchard",
            "Ｍａｐｌｅ\u{3000}Ｏｒｃｈａｒｄ",
        ],
        &r,
    );
}

#[test]
fn own_marks_and_flags_are_read_as_the_filters_read_them() {
    let r = rules(json!({"patterns": ["x-ray results", "c# lessons", r"\bbirch\s+\d+\b"]}));
    found(
        &[
            "**x**-ray results",
            "x-\nray results",
            "c**#** lessons",
            "**birch** 12",
        ],
        &r,
    );
    // No looser form reads past a hidden character beside a class, so the copy without them is read too.
    found(
        &["m\u{200b}aple\norchard"],
        &rules(json!({"patterns": ["[m]aple orchard"]})),
    );
}

#[test]
fn a_pattern_without_a_looser_form_still_runs_as_written() {
    let r = rules(json!({"patterns": [r"(?x) maple \s orchard", r"\d{3}-\d{4}"]}));
    found(&["maple orchard", "555-0147"], &r);
    clean(
        &[
            "maple\n\norchard",
            "| 555 | 0147 |",
            "555\n0147",
            "maples orchard",
        ],
        &r,
    );
}

#[test]
fn unrelated_words_stay_clean() {
    let r = rules(json!({"patterns": ["maple orchard"]}));
    clean(
        &[
            "maple\n\norchard",
            "maple. Orchard",
            "maple/orchard",
            "maple_orchard",
            "maple\n# Orchard",
            "maple\n- orchard",
            "maple and orchard",
            "maples orchard",
        ],
        &r,
    );
}

#[test]
fn an_allowed_phrase_quiets_a_hit_inside_it_however_both_are_wrapped() {
    let r = rules(json!({
        "patterns": ["maple orchard (?:plan|budget)", r"\bbirch\b", "robin's trip"],
        "allow": ["maple orchard budget sample", "Birch Street", "robin’s trip home"]
    }));
    clean(
        &[
            "maple orchard budget sample",
            "maple orchard\nbudget sample",
            "**maple** orchard bud-\nget sample",
            "Birch Street",
            "_Birch Street_",
            "__Birch__ Street",
            "robin's\ntrip home",
        ],
        &r,
    );
    found(
        &[
            "maple orchard\nbudget",
            "maple orchard\nbudget samples",
            "maple orchard\nplan sample",
            // Found as written, so an allowed phrase that is only there in a looser reading can't quiet it.
            "maple orchard budget\n> sample",
            "_birch_",
            "_Birch Streets_",
        ],
        &r,
    );
}

#[test]
fn an_allowed_phrase_never_hides_a_wrapped_hit_that_only_overlaps_it() {
    let r = rules(json!({
        "patterns": ["maple orchard|orchard budget"],
        "allow": ["maple orchard"]
    }));
    found(&["maple orchard\nbudget", "**maple** orchard _budget_"], &r);
    // The hit that reaches past is "orchard budget", so its line is the second.
    assert_eq!(
        readers("maple\norchard\nbudget", &r),
        (vec![(2, KIND)], vec![KIND], true)
    );
    clean(&["maple orchard", "maple\norchard", "_maple orchard_"], &r);
}

#[test]
fn a_longer_match_from_the_same_underscore_is_not_hidden() {
    let r = rules(json!({
        "patterns": [r"\bmaple\b|\bmaple street budget"],
        "allow": ["maple street"]
    }));
    found(&["_maple street budget_"], &r);
    clean(&["_maple street_ plan"], &r);
}

#[test]
fn a_match_that_starts_at_a_trailing_underscore_is_not_hidden() {
    let r = rules(json!({
        "patterns": [r"maple street\)\b|\bsecret code"],
        "allow": ["maple street)"]
    }));
    found(&["maple street)_secret\ncode"], &r);
    // This one can only start between the two underscores.
    let r = rules(json!({
        "patterns": [r"maple street\)\b|\Bx?#secret code"],
        "allow": ["maple street)"]
    }));
    found(&["maple street)__#secret\ncode"], &r);
    clean(&["maple street)__#other\ncode"], &r);
}

#[test]
fn a_hit_is_on_the_line_of_its_first_word() {
    let r = rules(json!({"patterns": [r"\smaple orchard"]}));
    // The match itself starts at the line break before "maple".
    assert_eq!(
        readers("one\nmaple\norchard", &r),
        (vec![(2, KIND)], vec![KIND], true)
    );
}

#[test]
fn phrases_allowed_as_written_quiet_the_looser_pattern_too() {
    // A phrase of digits has no looser form, and the public git addresses are always allowed.
    let r = rules(json!({"patterns": [r"(?:maple|12345)\b", "github"], "allow": ["12345"]}));
    clean(&["12345", "git@github.com:sample/kit.git"], &r);
    found(&["github", "123456 maple"], &r);
    // The phrase is read as the plain copy shows it.
    clean(
        &["１２３４５"],
        &rules(json!({"patterns": [r"(?:maple|12345)\b"], "allow": ["１２３４５"]})),
    );
}

#[test]
fn a_pattern_that_holds_a_replaced_term_is_found_before_it_goes() {
    let r = rules(json!({"patterns": ["maple pebble"], "terms": ["Pebble Freight"]}));
    match file("maple\nPebble Freight", &r) {
        FileResult::Refused(found) => {
            assert_eq!(
                found.iter().map(|f| (f.line, f.kind)).collect::<Vec<_>>(),
                [(1, KIND)]
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_phrase_that_loses_its_allowed_words_to_a_placeholder_is_found() {
    let r = rules(json!({
        "patterns": ["maple orchard"],
        "terms": ["Pebble Freight"],
        "allow": ["maple orchard of Pebble Freight"]
    }));
    match file("maple\norchard of Pebble Freight", &r) {
        FileResult::Refused(found) => {
            assert_eq!(
                found.iter().map(|f| (f.line, f.kind)).collect::<Vec<_>>(),
                [(1, KIND)]
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_hit_padded_far_past_any_allowed_phrase_is_not_quiet() {
    let r = rules(json!({"patterns": ["maple street"], "allow": ["maple street", "- birch"]}));
    clean(&["maple _____ street"], &r);
    found(&[&format!("maple {} street", "_".repeat(1 << 10))], &r);
}

/// Each of these took time in step with the square of its length before the two bounds.
#[test]
fn padding_takes_time_in_step_with_its_length() {
    let r = rules(json!({
        "patterns": [r"\bmaple street\b", "birch"],
        "allow": ["maple street", "- birch"]
    }));
    let length = 200_000;
    let start = std::time::Instant::now();
    for text in [
        format!("maple {} street", "_".repeat(length)),
        format!("{} birch", "-".repeat(length)),
    ] {
        anonymize::pattern_kind(&text, &r);
    }
    assert!(start.elapsed().as_secs() < 60, "{:?}", start.elapsed());
}

#[test]
fn an_edge_underscore_of_the_patterns_own_is_never_trimmed() {
    // Only patterns that can't match an underscore of their own are read without the ones Markdown puts around them.
    for source in [
        "maple orchard_",
        r"maple orchard\w",
        "maple orchard.",
        "maple orchard[_x]",
        r"maple orchard\S",
        r"maple orchard\D",
        r"maple orchard\pP",
        r"maple orchard\PL",
        r"maple orchard\x5f",
        r"maple orchard\u005f",
        r"maple orchard\U0000005f",
    ] {
        let r = rules(json!({"patterns": [source], "allow": ["maple orchard"]}));
        found(&["maple\norchard_"], &r);
    }
}

#[test]
fn a_placeholder_joins_nothing_and_a_home_folder_is_not_read() {
    let r = rules(json!({
        "patterns": ["maple orchard", "robin", "term 1"],
        "terms": ["Pebble Freight"]
    }));
    for (text, kept) in [
        ("maple Pebble Freight orchard", "maple <term-1> orchard"),
        ("see /Users/robin/notes", "see ~/notes"),
        ("see /Users/ro\u{200b}bin/notes", "see ~/notes"),
    ] {
        match file(text, &r) {
            FileResult::Kept(value) => assert_eq!(value, kept),
            other => panic!("{text:?}: {other:?}"),
        }
    }
}

#[test]
fn a_placeholder_moves_no_line() {
    let r = rules(json!({"patterns": ["maple orchard"], "terms": ["Pebble Freight"]}));
    for text in [
        "Pebble Freight\nPebble Freight.\nmaple\norchard",
        "one\r\nto Pebble Freight\r\nmaple\r\norchard",
    ] {
        match file(text, &r) {
            FileResult::Refused(found) => {
                assert_eq!(found.iter().map(|f| f.line).collect::<Vec<_>>(), [3]);
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_private_section_is_not_read_and_later_lines_keep_their_number() {
    let r = rules(json!({"patterns": ["maple orchard"]}));
    let text = "one\n<!-- private -->\nmaple\norchard\n<!-- /pri\u{200b}vate -->\ntwo\nma\u{200b}ple\norchard\n";
    match file(text, &r) {
        FileResult::Refused(found) => assert_eq!(
            found.iter().map(|f| (f.line, f.kind)).collect::<Vec<_>>(),
            [(7, KIND)]
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn names_are_read_the_same_way() {
    let r = rules(json!({"patterns": ["maple orchard"], "allow": ["maple orchard sample"]}));
    assert!(anonymize::name_holds_private_detail("maple-orchard.md", &r));
    assert!(!anonymize::name_holds_private_detail(
        "maple-orchard-sample.md",
        &r
    ));
}

#[test]
fn nothing_found_as_written_is_lost_in_generated_texts() {
    let sources = [
        "maple orchard|orchard budget",
        r"\bmaple\b",
        r"orchard\s+bud",
        "budget",
        r"maple.{0,3}budget",
    ];
    let words = [
        "maple", "orchard", "budget", "plan", " ", " ", "\n", "-", "_", "*", "\u{200b}", "> ",
    ];
    let mut seed = 0x91c_u64;
    let mut next = |bound: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % bound as u64) as usize
    };
    let mut hits = 0;
    for source in sources {
        let raw = regex::RegexBuilder::new(source)
            .case_insensitive(true)
            .build()
            .unwrap();
        let allowed = regex::Regex::new("(?i)maple orchard").unwrap();
        let r = rules(json!({"patterns": [source], "allow": ["maple orchard"]}));
        for _ in 0..1_000 {
            let text: String = (0..3 + next(9)).map(|_| words[next(words.len())]).collect();
            let shown = anonymize::scrub(&text);
            let spans: Vec<_> = allowed.find_iter(&shown).map(|m| m.range()).collect();
            let expected = raw.find_iter(&shown).any(|m| {
                !spans
                    .iter()
                    .any(|s| s.start <= m.start() && m.end() <= s.end)
            });
            if expected {
                hits += 1;
                assert_eq!(
                    anonymize::pattern_kind(&text, &r),
                    Some(KIND),
                    "{source} {text:?}"
                );
                assert!(
                    anonymize::text_kinds(&text, &r).contains(KIND),
                    "{source} {text:?}"
                );
                assert!(
                    matches!(file(&text, &r), FileResult::Refused(_)),
                    "{source} {text:?}"
                );
            }
        }
    }
    assert!(hits > 500, "only {hits} hits");
}

#[test]
fn an_empty_list_reads_nothing() {
    let r = rules(json!({}));
    assert_eq!(anonymize::pattern_kind("maple\norchard", &r), None);
    assert_eq!(anonymize::text_kinds("maple\norchard", &r), BTreeSet::new());
}

#[test]
#[ignore = "manual timing, no normal-run bound"]
fn time_own_patterns_on_64_kib_inputs() {
    for count in [1, 20, 500] {
        let patterns: Vec<_> = (0..count)
            .map(|i| format!("maple orchard budget {}", "abcdefghij".repeat(i % 5 + 1)))
            .chain([r"\bmaple\b".to_owned()])
            .take(count)
            .collect();
        let start = std::time::Instant::now();
        let r = rules(json!({"patterns": patterns, "allow": ["maple street"]}));
        eprintln!("measured {count} patterns: read in {:?}", start.elapsed());
        for (name, unit) in [
            ("prose", "ordinary trees grow beside a quiet lane. "),
            ("hyphens", "-"),
            ("underscores", "_"),
            ("allowed", "_maple street_ "),
            ("hidden", "maple\u{200b}"),
        ] {
            let mut text = unit.repeat(65_000 / unit.len());
            text.push_str("maple street");
            let start = std::time::Instant::now();
            let kind = anonymize::pattern_kind(&text, &r);
            let one = start.elapsed();
            let kinds = anonymize::text_kinds(&text, &r).len();
            eprintln!(
                "  {name}: {one:?} then {:?}, {kind:?} {kinds}",
                start.elapsed()
            );
        }
    }
}
