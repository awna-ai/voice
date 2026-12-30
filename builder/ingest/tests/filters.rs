mod common;
use voice_core::member;
use voice_ingest::filters::{Filters, Kind};
fn config() -> member::Filters {
    member::Filters {
        excluded_folders: "private".into(),
        personal: r"\bmy doctor\b".into(),
        secret: "token".into(),
        pasted_prefixes: vec!["You are ".into()],
        denied_paths: Vec::new(),
        extra: Default::default(),
    }
}
#[test]
fn invalid_patterns_are_refused_for_the_right_key() {
    for key in ["excluded_folders", "personal", "secret"] {
        for pattern in ["(unclosed", "(?=x)", r"(a)\1"] {
            let mut c = config();
            match key {
                "excluded_folders" => c.excluded_folders = pattern.into(),
                "personal" => c.personal = pattern.into(),
                _ => c.secret = pattern.into(),
            }
            let error = Filters::compile(&c).err();
            assert_eq!(
                error.map(|e| e.to_string()),
                Some(format!(
                    "member config: filters.{key} is not a valid regex, or it uses look-around or a backreference, which Voice can't read"
                ))
            );
        }
    }
}
#[test]
fn matches_are_case_insensitive_and_secret_wins() {
    let f = Filters::compile(&config()).unwrap();
    assert_eq!(f.kind("MY DOCTOR"), Some(Kind::Personal));
    assert_eq!(f.kind("my doctor TOKEN"), Some(Kind::Secret));
    assert_eq!(f.kind("ordinary"), None);
    assert!(f.excluded("PRIVATE notes"));
    assert_eq!(f.pasted_prefixes(), &["You are "]);
    assert_eq!(Kind::Personal.as_str(), "personal");
    assert_eq!(Kind::Secret.as_str(), "secret");
}
#[test]
fn lines_count_newlines_and_coalesce_with_secret_winning() {
    let f = Filters::compile(&config()).unwrap();
    assert_eq!(
        f.lines("é my doctor my doctor\nclean\nTOKEN my doctor\nmy doctor\n"),
        vec![(1, Kind::Personal), (3, Kind::Secret), (4, Kind::Personal)]
    );
}
#[test]
fn lines_advance_between_matches_and_coalesce_repeated_matches() {
    let f = Filters::compile(&config()).unwrap();
    for text in [
        "my doctor\nclean\nmy doctor my doctor",
        "token\nclean\ntoken token",
    ] {
        let kind = if text.starts_with("token") {
            Kind::Secret
        } else {
            Kind::Personal
        };
        assert_eq!(f.lines(text), vec![(1, kind), (3, kind)]);
    }
}

fn invented(pattern: &str) -> Filters {
    let mut c = config();
    c.personal = pattern.into();
    c.secret = "never-secret-sentinel".into();
    Filters::compile(&c).unwrap()
}

fn template() -> member::Filters {
    serde_json::from_value(
        serde_json::from_str::<serde_json::Value>(include_str!(
            "../../../crew/_template/member.json"
        ))
        .unwrap()["filters"]
            .clone(),
    )
    .unwrap()
}

#[test]
fn formatting_and_wraps_are_found_at_the_phrase_start() {
    let mut cases = vec![];
    for text in [
        "maple\norchard",
        "maple\r\norchard",
        "maple\rorchard",
        "maple\torchard",
        "maple  orchard",
        "maple\u{a0}orchard",
        "maple\u{2028}orchard",
        "**maple** orchard",
        "_maple orchard_",
        "> maple\n> orchard",
        "maple orch-\nard",
        "ma\u{200b}ple orchard",
        "maple orch\u{ad}-\nard",
        "maple\u{200b}or\u{200b}chard",
        "ｍａｐｌｅ ｏｒｃｈａｒｄ",
    ] {
        cases.push(("maple orchard", text.to_owned()));
    }
    for hidden in ['\u{2800}', '\u{fff9}', '\u{1bca0}', '\u{e0080}'] {
        cases.push(("maple orchard", format!("maple{hidden}or{hidden}chard")));
    }
    for (pattern, texts) in [
        (
            "x-ray results",
            vec![
                "x-**ray** results",
                "**x**-ray results",
                "x-ray - results",
                "x-\nray res-\nults",
            ],
        ),
        ("c# lessons", vec!["c**#** lessons", "c\\# lessons"]),
        (
            "blue/green house",
            vec!["blue/**green** house", "blue/\ngreen house"],
        ),
        ("garden_club dues", vec!["garden\\_club dues"]),
        (r"ops \| legal review", vec!["ops | legal **review**"]),
        ("robin's notes", vec!["robin’s notes"]),
        (r"\bmy doctor\b", vec!["_my doctor_"]),
    ] {
        cases.extend(texts.into_iter().map(|text| (pattern, text.to_owned())));
    }
    let mut missed = vec![];
    for (pattern, text) in cases {
        let filters = invented(pattern);
        for (prefix, line) in [("", 1), ("clean\nclean\nclean\n", 4)] {
            let text = format!("{prefix}{text}");
            if filters.kind(&text) != Some(Kind::Personal)
                || filters.lines(&text) != [(line, Kind::Personal)]
            {
                missed.push((pattern.to_owned(), text));
            }
        }
    }
    assert!(missed.is_empty(), "invented cases missed: {missed:?}");
}

#[test]
fn formatting_does_not_join_unrelated_words_or_numbers() {
    for text in ["Order 1234\n5678 trees", "Order 1234\r\n5678 trees"] {
        let f = Filters::compile(&template()).unwrap();
        assert_eq!(f.kind(text), None);
        assert!(f.lines(text).is_empty());
    }
    for (pattern, text) in [
        ("x-ray results", "x-ray/results"),
        ("plan 9 2024 budget", "plan 9/2024 budget"),
        ("maple orchard", "maple big orchard"),
        ("maple orchard", "maples orchard"),
        (r"\bmy_?doctor\b", "my_doctor_name"),
        (r"\btoken\b", "token_count"),
        (r"\d{3}[-. ]\d{4}", "123/**4567"),
    ] {
        assert_eq!(invented(pattern).kind(text), None, "{pattern}: {text}");
        assert!(invented(pattern).lines(text).is_empty());
    }
}

#[test]
fn secret_wins_across_raw_and_loose_readings_and_lines() {
    let mut c = config();
    c.personal = "maple orchard".into();
    c.secret = "cobalt lantern".into();
    let f = Filters::compile(&c).unwrap();
    assert_eq!(f.kind("maple orchard cobalt\nlantern"), Some(Kind::Secret));
    assert_eq!(
        f.lines("maple orchard cobalt\nlantern"),
        [(1, Kind::Secret)]
    );
    assert_eq!(f.lines("**\n> maple orchard"), [(2, Kind::Personal)]);
    assert_eq!(
        f.lines("cobalt lantern maple\norchard"),
        [(1, Kind::Secret)]
    );
}

#[test]
fn long_loose_pattern_still_finds_a_wrap() {
    let pattern = "a"
        .repeat(20_000)
        .as_bytes()
        .chunks(12)
        .map(|chunk| std::str::from_utf8(chunk).unwrap())
        .collect::<Vec<_>>()
        .join("|");
    let f = invented(&pattern);
    assert_eq!(f.kind("aaaaaa-\naaaaaa"), Some(Kind::Personal));
    assert_eq!(f.lines("clean\naaaaaa-\naaaaaa"), [(2, Kind::Personal)]);
}

#[test]
fn unsupported_loose_pattern_preserves_raw_matches() {
    let f = invented("(?x) my doctor");
    assert_eq!(f.kind("mydoctor"), Some(Kind::Personal));
    assert_eq!(f.lines("clean\nmydoctor"), [(2, Kind::Personal)]);
}

#[test]
fn raw_findings_are_never_lost_in_generated_texts() {
    use regex::RegexBuilder;
    let mut configs = vec![template()];
    for pattern in [
        "maple orchard",
        r"\bmy_?doctor\b",
        r"\d{3}[-. ]\d{4}",
        "x-ray results",
        "c# lessons",
        "blue/green house",
        "passw(or)?d",
        "(?x) my doctor",
        r"(?P<shade>blue|green) house",
        r"(?i:maple) orchard",
        r"maple\norchard|orchard",
        r"maple\norchard|orchard\nmaple",
        r"(?s)maple.*orchard",
    ] {
        let mut c = config();
        c.personal = pattern.into();
        configs.push(c);
    }
    let words = [
        "maple orchard",
        "maple\norchard",
        "orchard\nmaple",
        "mydoctor",
        "my_doctor",
        "123-4567",
        "x-ray results",
        "c# lessons",
        "blue/green house",
        "password",
        "token",
        "my doctor",
        "my mother",
        "participant 9",
        "Order 1234\n5678 trees",
        "green house",
        "clean",
        "**maple** orchard",
        "passwrd",
        "account number",
        "TOKEN",
        "-----BEGIN",
    ];
    let mut seed = 0x91a_u64;
    let texts: Vec<_> = (0..2_048)
        .map(|_| {
            let mut text = String::new();
            for _ in 0..8 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                text.push_str(words[(seed >> 32) as usize % words.len()]);
                text.push(if seed & 1 == 0 { '\n' } else { ' ' });
            }
            text
        })
        .collect();
    for c in configs {
        let filters = Filters::compile(&c).unwrap();
        let raw = [(&c.personal, Kind::Personal), (&c.secret, Kind::Secret)].map(|(p, k)| {
            (
                RegexBuilder::new(p).case_insensitive(true).build().unwrap(),
                k,
            )
        });
        for text in &texts {
            let mut expected = std::collections::BTreeMap::new();
            for (p, kind) in &raw {
                for hit in p.find_iter(text) {
                    let line = 1 + text[..hit.start()].bytes().filter(|&b| b == b'\n').count();
                    expected.insert(line, *kind);
                }
            }
            let actual = filters.lines(text);
            for (line, kind) in expected {
                assert!(
                    actual
                        .iter()
                        .any(|&(l, k)| l == line && (k == kind || k == Kind::Secret))
                );
            }
            if raw[1].0.is_match(text) {
                assert_eq!(filters.kind(text), Some(Kind::Secret));
            } else if raw[0].0.is_match(text) {
                assert!(filters.kind(text).is_some());
            }
        }
    }
}

#[test]
fn privacy_check_reports_wrapped_phrase_in_tracked_file() {
    let scratch = common::Scratch::new("loose-check");
    let template: serde_json::Value =
        serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
    let mut value = template;
    value["filters"]["personal"] = "maple orchard".into();
    std::fs::write(
        scratch.0.join("member.json"),
        serde_json::to_vec(&value).unwrap(),
    )
    .unwrap();
    std::fs::write(
        scratch.0.join("notes.md"),
        "clean\nclean\n> maple\n> orchard",
    )
    .unwrap();
    for args in [vec!["init", "-q"], vec!["add", "member.json", "notes.md"]] {
        common::checked(
            std::process::Command::new("git")
                .arg("-C")
                .arg(&scratch.0)
                .args(args),
        );
    }
    let report = voice_ingest::check::privacy_check(&scratch.0).unwrap();
    assert!(report.hits.contains(&"notes.md:3 (personal)".into()));
}

#[test]
#[ignore = "manual timing, no normal-run bound"]
fn time_loose_filters_on_64_kib_inputs() {
    let f = Filters::compile(&template()).unwrap();
    for (name, unit) in [
        ("prose", "ordinary trees grow beside a quiet lane. "),
        ("hyphens", "-"),
        ("stars", "*"),
        ("hidden tail", "-\u{200b}"),
    ] {
        let mut text = if name == "hidden tail" {
            "maple ".into()
        } else {
            String::new()
        };
        while text.len() + unit.len() <= 65_536 {
            text.push_str(unit);
        }
        text.extend(std::iter::repeat_n(' ', 65_536 - text.len()));
        let start = std::time::Instant::now();
        let kind = f.kind(&text);
        let lines = f.lines(&text);
        eprintln!(
            "measured {name}: {} bytes, {:?}, kind={kind:?}, {} lines",
            text.len(),
            start.elapsed(),
            lines.len()
        );
    }
}

#[test]
fn class_ranges_only_read_raw_text() {
    let f = invented("a[ -/]b");
    assert_eq!(f.kind("a’b"), None);
    assert!(f.lines("clean\na’b").is_empty());
}

#[test]
fn all_gap_hits_stay_on_their_starting_line() {
    let f = invented(r"\s+");
    assert_eq!(f.lines("\n"), [(1, Kind::Personal)]);
}

#[test]
fn zero_count_gap_quantifiers_allow_optional_formatting() {
    for pattern in ["a {0}?b", "a {00,2}?b"] {
        assert_eq!(invented(pattern).kind("a **b"), Some(Kind::Personal));
    }
}

#[test]
fn shared_table_patterns_compile() {
    let rows: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("fixtures/loose_patterns.json")).unwrap();
    for row in rows {
        if let Some(pattern) = row["loose"].as_str() {
            regex::RegexBuilder::new(pattern)
                .case_insensitive(true)
                .build()
                .unwrap();
        }
    }
}

#[test]
fn named_capture_headers_are_copied_whole() {
    for pattern in [
        "(?P<shade.name>maple orchard)",
        "(?<shade[name]>maple orchard)",
    ] {
        let f = invented(pattern);
        assert_eq!(f.kind("maple\norchard"), Some(Kind::Personal));
        assert_eq!(f.lines("clean\nmaple\norchard"), [(2, Kind::Personal)]);
    }
}

#[test]
fn fixup_gap_does_not_cross_structure() {
    let f = Filters::compile(&template()).unwrap();
    let mut failures = vec![];
    for text in [
        "We briefed the participant\n\n## 3 Results",
        "each participant\n- 3 sessions",
        "| Sessions per participant | 12 |",
        "| Subject | Number |",
        "The subject\n\nNumber of trials: 4",
        "## Tax\n\nReturn the form",
        "- child\n- support",
        "| my | partner |",
        "per participant / 3 visits",
        "credit_card",
        "bank_account",
        "participant_id",
        "fn my_son()",
        "docs/bank/account.md",
        "https://example.com/my/family",
    ] {
        if f.kind(text).is_some() || !f.lines(text).is_empty() {
            failures.push(text);
        }
    }
    assert!(failures.is_empty(), "unexpected hits: {failures:?}");
    for text in ["credit-card", "credit\ncard", "**credit** card"] {
        assert!(f.kind(text).is_some(), "{text}");
        assert!(!f.lines(text).is_empty(), "{text}");
    }
}

#[test]
fn fixup_hidden_wrap_without_hyphen() {
    for text in ["maple orch\u{ad}\nard", "maple orch\u{200b}\nard"] {
        let f = invented("maple orchard");
        assert_eq!(f.kind(text), Some(Kind::Personal), "{text}");
        assert_eq!(f.lines(text), [(1, Kind::Personal)]);
    }
}

#[test]
fn fixup_extra_gap_mark_keeps_repetition() {
    for pattern in [
        "maple[. ]+orchard",
        "maple[. ]{1,3}orchard",
        "maple[. ]*orchard",
        "maple[. ]?orchard",
    ] {
        let f = invented(pattern);
        assert_eq!(
            f.kind("maple. **orchard**"),
            Some(Kind::Personal),
            "{pattern}"
        );
        assert_eq!(f.lines("maple. **orchard**"), [(1, Kind::Personal)]);
    }
}

#[test]
fn fixup_gap_classes_keep_structure_marks_they_explicitly_name() {
    for (pattern, text) in [
        ("maple[/ ]+orchard", "maple/ **orchard**"),
        ("maple[| ]+orchard", "maple| **orchard**"),
        ("maple[# ]+orchard", "maple# **orchard**"),
        ("maple[> ]+orchard", "maple> **orchard**"),
    ] {
        let f = invented(pattern);
        assert_eq!(f.kind(text), Some(Kind::Personal), "{pattern}");
        assert_eq!(f.lines(text), [(1, Kind::Personal)]);
    }
}

#[test]
fn fixup_leading_marks_do_not_wrap() {
    let f = invented("-----BEGIN");
    for text in ["-----\nBegin by installing", "Title\n-----\nBeginning"] {
        assert_eq!(f.kind(text), None, "{text}");
        assert!(f.lines(text).is_empty());
    }
}

#[test]
fn fixup_alternatives_stand_alone() {
    let f = Filters::compile(&template()).unwrap();
    for text in ["512\t640\t1024", "123\u{a0}456\u{a0}7890", "123–45–6789"] {
        assert_eq!(f.kind(text), None, "{text}");
        assert!(f.lines(text).is_empty());
    }
    for private in ["(?x) maple \\s orchard", "maple {1, 3}orchard"] {
        let mut c = template();
        c.personal = format!("(?:{})|(?:{private})", c.personal);
        let f = Filters::compile(&c).unwrap();
        assert_eq!(f.kind("my\npartner"), Some(Kind::Personal), "{private}");
        assert_eq!(f.lines("my\npartner"), [(1, Kind::Personal)]);
    }
}

#[test]
fn fixup_small_pattern_shapes() {
    for (pattern, text) in [
        ("robin’s notes", "robin's\nnotes"),
        ("x–ray", "x-**ray**"),
        ("my(?: old)? orchard", "my **old** orchard"),
        (r"\b{start}maple orchard\b{end}", "maple\norchard"),
        (r"\b{start-half}maple orchard\b{end-half}", "maple\norchard"),
        (r"[^]]maple orchard", "xmaple\norchard"),
    ] {
        let f = invented(pattern);
        assert_eq!(f.kind(text), Some(Kind::Personal), "{pattern}");
        assert_eq!(f.lines(text), [(1, Kind::Personal)]);
    }
}

#[test]
fn fixup_lines_preserve_boundary_context_and_cross_line_hits() {
    let f = invented(r"maple\norchard|orchard");
    assert_eq!(
        f.lines("maple\norchard\nmaple\norchard"),
        [(1, Kind::Personal), (3, Kind::Personal)]
    );
    let f = invented(r"\bmaple");
    assert_eq!(f.lines("xmaple\nmaple"), [(2, Kind::Personal)]);
}

#[test]
fn fixup2_long_matches_advance_past_the_hit() {
    let text = format!("{}orchard", "maple\n".repeat(8192));
    assert_eq!(
        invented("(?s)maple.*orchard").lines(&text),
        [(1, Kind::Personal)]
    );
}

#[test]
fn fixup2_gap_classes_keep_their_own_marks() {
    let mut missed = vec![];
    for (pattern, text) in [
        ("credit[ _-]card number", "credit_card\nnumber"),
        ("garden[ _]club dues", "garden_club\ndues"),
        ("maple[ *]orchard day", "maple*orchard\nday"),
        ("maple[ ~]orchard day", "maple~orchard\nday"),
        (r"maple[ \\]orchard day", "maple\\orchard\nday"),
    ] {
        let f = invented(pattern);
        if f.kind(text) != Some(Kind::Personal) || f.lines(text) != [(1, Kind::Personal)] {
            missed.push(pattern);
        }
    }
    assert!(missed.is_empty(), "missed classes: {missed:?}");
}

#[test]
fn fixup2_number_groups_only_read_written_text() {
    let mut unexpected = vec![];
    for pattern in [
        r"(?:\+1)?(?:\(\d{3}\)|\d{3})[-. ]\d{3}[-. ]\d{4}",
        r"(?:\d{3})(?:[ -]\d{3,4}){2}",
    ] {
        let f = invented(pattern);
        if f.kind("512\t640\t1024").is_some() || !f.lines("512\t640\t1024").is_empty() {
            unexpected.push(pattern);
        }
    }
    assert!(
        unexpected.is_empty(),
        "number groups loosened: {unexpected:?}"
    );
    let f = invented("plan 9 2024 budget");
    assert_eq!(f.kind("plan 9\n2024 budget"), Some(Kind::Personal));
    assert_eq!(f.lines("plan 9\n2024 budget"), [(1, Kind::Personal)]);
}

#[test]
fn fixup2_hash_after_a_gap_stays_on_the_same_line() {
    let f = Filters::compile(&template()).unwrap();
    let mut unexpected = vec![];
    for text in [
        "We briefed the participant\n# 3 Results",
        "We briefed the participant\n#3 is next",
    ] {
        if f.kind(text).is_some() || !f.lines(text).is_empty() {
            unexpected.push(text);
        }
    }
    assert!(unexpected.is_empty(), "headings joined: {unexpected:?}");
    assert_eq!(f.kind("**Participant** #4"), Some(Kind::Secret));
    assert_eq!(f.lines("**Participant** #4"), [(1, Kind::Secret)]);
}

#[test]
fn fixup2_table_bars_are_not_mark_junk() {
    let f = invented("-----BEGIN");
    assert_eq!(f.kind("|-----|Begin|"), None);
    assert!(f.lines("|-----|Begin|").is_empty());
    let f = invented(r"ops \| legal review");
    assert_eq!(f.kind("ops | legal **review**"), Some(Kind::Personal));
    assert_eq!(f.lines("ops | legal **review**"), [(1, Kind::Personal)]);
}

#[test]
fn fixup_alternative_flags_keep_their_scope() {
    let f = invented("(?:(?m)maple orchard)|^cobalt lantern");
    assert_eq!(f.kind("clean\ncobalt\nlantern"), None);
    assert!(f.lines("clean\ncobalt\nlantern").is_empty());
    let f = invented("(?m)maple orchard|^cobalt lantern");
    assert_eq!(f.kind("clean\ncobalt\nlantern"), Some(Kind::Personal));
}

#[test]
fn fixup_literal_structure_mark_sets_the_reported_line() {
    for pattern in ["/ maple orchard", "# maple orchard", r"\| maple orchard"] {
        let text = format!(
            "{}\nmaple orchard",
            pattern.chars().find(|&c| c != '\\').unwrap()
        );
        let f = invented(pattern);
        assert_eq!(f.lines(&text), [(1, Kind::Personal)], "{pattern}");
    }
}

// Each case is a separate test so a failure cannot hide the next regression.
macro_rules! fixup3_case {
    ($name:ident, $filter:expr, $text:expr, $kind:expr) => {
        #[test]
        fn $name() {
            let f = $filter;
            for (prefix, line) in [("", 1), ("clear\nclear\nclear\n", 4)] {
                let text = format!("{prefix}{}", $text);
                assert_eq!(f.kind(&text), $kind, "kind: {text:?}");
                let lines: Vec<_> = $kind.into_iter().map(|kind| (line, kind)).collect();
                assert_eq!(f.lines(&text), lines, "lines: {text:?}");
            }
        }
    };
}
fixup3_case!(
    fixup3_patient,
    Filters::compile(&template()).unwrap(),
    "The file is sorted by patient\nID, then by date.",
    Some(Kind::Secret)
);
fixup3_case!(
    fixup3_participant,
    Filters::compile(&template()).unwrap(),
    "participant\nnumber 12",
    Some(Kind::Secret)
);
fixup3_case!(
    fixup3_student_no,
    Filters::compile(&template()).unwrap(),
    "student\nno. 4",
    Some(Kind::Secret)
);
fixup3_case!(
    fixup3_student_quote,
    Filters::compile(&template()).unwrap(),
    "> the student\n> number is on the form",
    Some(Kind::Secret)
);
fixup3_case!(
    fixup3_participant_bold,
    Filters::compile(&template()).unwrap(),
    "**Participant** #4",
    Some(Kind::Secret)
);
fixup3_case!(
    fixup3_heading_space,
    Filters::compile(&template()).unwrap(),
    "We briefed the participant\n# 3 Results",
    None
);
fixup3_case!(
    fixup3_heading,
    Filters::compile(&template()).unwrap(),
    "We briefed the participant\n#3 is next",
    None
);
fixup3_case!(
    fixup3_optional_hash_digits,
    invented(r"participant #?\d+"),
    "participant\n4",
    Some(Kind::Personal)
);
fixup3_case!(
    fixup3_optional_hash_bold,
    invented(r"participant #?\d+"),
    "participant **#4**",
    Some(Kind::Personal)
);
fixup3_case!(
    fixup3_room_digits,
    invented("room #?4 key"),
    "room\n4 key",
    Some(Kind::Personal)
);
fixup3_case!(
    fixup3_room_heading,
    invented("room #?4 key"),
    "room\n#4 key",
    None
);
fixup3_case!(
    fixup3_group_day,
    invented("maple ?(?:#4|day)"),
    "maple\nday",
    Some(Kind::Personal)
);
fixup3_case!(
    fixup3_group_heading,
    invented("maple ?(?:#4|day)"),
    "maple\n#4",
    None
);
fixup3_case!(
    fixup3_nested_day,
    invented("a (?:(?:#4|b)|)"),
    "a\nb",
    Some(Kind::Personal)
);
fixup3_case!(
    fixup3_empty_branch,
    invented("a (?:#4|)$"),
    "a\n",
    Some(Kind::Personal)
);
fixup3_case!(
    fixup3_slash_wrap,
    invented("24/7 clinic"),
    "24/\n7 clinic",
    Some(Kind::Personal)
);
fixup3_case!(
    fixup3_slash_bold,
    invented("24/7 clinic"),
    "24/**7** clinic",
    Some(Kind::Personal)
);
fixup3_case!(
    fixup3_slash_escape,
    invented("24/7 clinic"),
    "24\\/7 clinic",
    Some(Kind::Personal)
);
fixup3_case!(
    fixup3_number_range,
    invented("12-14 maple street"),
    "12-\n14 maple street",
    Some(Kind::Personal)
);
fixup3_case!(
    fixup3_mixed_range,
    invented("p0-3 case"),
    "p0-\n3 case",
    Some(Kind::Personal)
);

#[test]
fn fixup3_digit_gaps_stay_written() {
    let mut unexpected = Vec::new();
    for pattern in [
        r"(?:\+?1[-. ]?)?\(?\d{3}\)?[-. ]?\d{3}[-. ]?\d{4}",
        r"(?:\+1[-. ])?\d{3}[-. ]\d{3}[-. ]\d{4}",
        r"\+?1?[-. ]?\(?\d{3}\)?[-. ]\d{3}[-. ]\d{4}",
        r"\b123 \d{4}\b",
        r"\d{3}[-. ]\d{3}[-. ]\d{4}(?: ?x\d+)?",
        r"(?:tel:? ?)?\d{3}[ -]\d{3}[ -]\d{4}",
        r"(?:\+1[-. ])?\(?\d{3}\)?[-. ]\d{3}[-. ]\d{4}(?:\s*(?:x|ext\.?)\s*\d+)?",
    ] {
        let text = if pattern.starts_with(r"\b") {
            "123\t4567"
        } else {
            "512\t640\t1024"
        };
        for joined in [false, true] {
            let mut c = template();
            c.personal = "never-personal-sentinel".into();
            c.secret = if joined {
                format!("(?:{})|(?:{pattern})", c.secret)
            } else {
                pattern.into()
            };
            let f = Filters::compile(&c).unwrap();
            if f.kind(text).is_some() || !f.lines(text).is_empty() {
                unexpected.push((pattern, joined));
            }
        }
    }
    assert!(unexpected.is_empty(), "digit gaps loosened: {unexpected:?}");
    let f = invented("plan 9 2024 budget");
    assert_eq!(f.kind("plan 9\n2024 budget"), Some(Kind::Personal));
}

fixup3_case!(
    fixup3_gap_beside_literal_mark,
    invented("9 #4"),
    "9 **#4**",
    Some(Kind::Personal)
);
fixup3_case!(
    fixup3_mark_beside_literal_mark,
    invented("2-/7"),
    "2-\n/7",
    Some(Kind::Personal)
);

#[test]
fn fixup4_letters_and_zero_width_hash() {
    let mut misses = Vec::new();
    for (pattern, text, kind) in [
        (
            r"\b(?:maple orchard|\d{9})\b",
            "maple\norchard",
            Some(Kind::Personal),
        ),
        (r"(?:mrn|#) ?\d{6}", "**mrn** 123456", Some(Kind::Personal)),
        (r"maple \b(?:day|#4)", "maple\nday", Some(Kind::Personal)),
        (
            "(?:big )?maple orchard",
            "maple\norchard",
            Some(Kind::Personal),
        ),
        (r"room \d+(?: ?b)?", "**room** 12", Some(Kind::Personal)),
        (r"maple \B#4", "maple **#4**", Some(Kind::Personal)),
        (r"maple \B#4", "maple\n#4", None),
        (r"maple \B\#4", "maple\n#4", None),
    ] {
        let f = invented(pattern);
        let lines: Vec<_> = kind.into_iter().map(|kind| (1, kind)).collect();
        if f.kind(text) != kind || f.lines(text) != lines {
            misses.push((pattern, text));
        }
    }
    assert!(misses.is_empty(), "patterns missed: {misses:?}");
}

#[test]
fn a_hidden_character_cannot_hide_a_number_a_key_or_an_address() {
    let f = Filters::compile(&template()).unwrap();
    for text in [
        "202\u{200b}-555-0147",
        "20\u{ad}2-555-0147",
        "555\u{2060}-12-3456",
        "robin\u{200b}@pebble.org",
        "robin@peb\u{2800}ble.org",
        "npm\u{feff}_abcdefghijklmnopqrstuvwxyz0123",
        "-----BE\u{7}GIN",
    ] {
        let text = format!("clean\r\nclean\n{text}\nclean");
        assert_eq!(f.kind(&text), Some(Kind::Secret), "{text:?}");
        assert_eq!(f.lines(&text), [(3, Kind::Secret)], "{text:?}");
    }
    for text in [
        "202\u{200b}\n555\n0147",
        "202 and 555-0147",
        "ro\u{200b}bin",
    ] {
        assert_eq!(f.kind(text), None, "{text:?}");
        assert!(f.lines(text).is_empty(), "{text:?}");
    }
}

#[test]
fn a_filter_part_with_no_looser_form_names_its_field() {
    let mut c = template();
    assert!(Filters::compile(&c).unwrap().only_as_written().is_empty());
    for (part, named) in [
        ("maple orchard", false),
        (r"\d{3}-\d{4}", false),
        ("(?x: maple )", true),
        ("(?:birch|(?x: maple ))", true),
        ("birch|[[:alpha:]--m]", false),
    ] {
        c.personal = format!("{}|{part}", template().personal);
        c.secret = template().secret;
        let f = Filters::compile(&c).unwrap();
        assert_eq!(f.only_as_written() == ["personal"], named, "{part}");
        // The other parts keep their looser form.
        assert_eq!(f.kind("credit\ncard"), Some(Kind::Personal), "{part}");
        c.personal = template().personal;
        c.secret = format!("{}|{part}", template().secret);
        let f = Filters::compile(&c).unwrap();
        assert_eq!(f.only_as_written() == ["secret"], named, "{part}");
    }
}
