use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};
use voice_ingest::anonymize::{self, FileResult, Mapping, Rules};

fn rules(value: Value) -> Rules {
    Rules::from_value(Some(&value), Path::new(".")).unwrap()
}

fn file_kind(text: &str, rules: &Rules, kind: &str, line: usize) {
    match anonymize::file(
        Path::new("SKILL.md"),
        text.as_bytes(),
        rules,
        &mut Mapping::default(),
    ) {
        FileResult::Refused(found) => assert!(
            found.iter().any(|f| f.kind == kind && f.line == line),
            "{found:?}"
        ),
        other => panic!("expected {kind} on line {line}, got {other:?}"),
    }
}

fn kinds(text: &str, rules: &Rules, kind: &str) {
    assert_eq!(anonymize::text_kinds(text, rules), BTreeSet::from([kind]));
}

fn pattern(text: &str, rules: &Rules, kind: &str) {
    assert_eq!(anonymize::pattern_kind(text, rules), Some(kind));
}

macro_rules! pattern_case {
    ($name:ident, $source:expr, $check:ident) => {
        #[test]
        fn $name() {
            let r = rules(json!({"patterns": [$source], "allow": ["maple orchard"]}));
            $check("maple orchard budget", &r, "your pattern");
        }
    };
}
fn file(text: &str, rules: &Rules, kind: &str) {
    file_kind(text, rules, kind, 1);
}

macro_rules! held_end_case {
    ($name:ident, $check:ident) => {
        #[test]
        fn $name() {
            let r = rules(json!({
                "patterns": [r"maple|\b|-orchard-"],
                "allow": ["maple-orchard"]
            }));
            $check("maple-orchard-", &r, "your pattern");
        }
    };
}
held_end_case!(held_end_file, file);
held_end_case!(held_end_kinds, kinds);
held_end_case!(held_end_pattern, pattern);

#[test]
fn held_end_allowed_phrase_alone() {
    let r = rules(json!({
        "patterns": [r"maple|\b|-orchard-"],
        "allow": ["maple-orchard"]
    }));
    clean("maple-orchard", &r);
}

pattern_case!(later_start_file, "maple orchard|orchard budget", file);
pattern_case!(later_start_kinds, "maple orchard|orchard budget", kinds);
pattern_case!(later_start_pattern, "maple orchard|orchard budget", pattern);
pattern_case!(same_start_file, "maple orchard|maple orchard budget", file);
pattern_case!(
    same_start_kinds,
    "maple orchard|maple orchard budget",
    kinds
);
pattern_case!(
    same_start_pattern,
    "maple orchard|maple orchard budget",
    pattern
);

#[test]
fn left_context_survives_restoration() {
    let r = rules(json!({"patterns": [r"\Bchard budget"], "allow": ["maple orchard"]}));
    file("maple orchard budget", &r, "your pattern");
    kinds("maple orchard budget", &r, "your pattern");
    pattern("maple orchard budget", &r, "your pattern");
}

#[test]
fn right_context_inside_second_allow_survives_restoration() {
    let r =
        rules(json!({"patterns": [r"orchard bud\B"], "allow": ["maple orchard", "budget plan"]}));
    file("maple orchard budget plan", &r, "your pattern");
    kinds("maple orchard budget plan", &r, "your pattern");
    pattern("maple orchard budget plan", &r, "your pattern");
}

#[test]
fn overlapping_hit_keeps_source_line() {
    let r =
        rules(json!({"patterns": ["maple orchard|orchard budget"], "allow": ["maple orchard"]}));
    file_kind("public\nnotes\nmaple orchard budget", &r, "your pattern", 3);
}

#[test]
fn a_later_allowed_phrase_does_not_hide_an_earlier_overlap() {
    let r =
        rules(json!({"patterns": ["maple orchard|orchard budget"], "allow": ["maple orchard"]}));
    let text = "maple orchard budget, then maple orchard";
    file(text, &r, "your pattern");
    kinds(text, &r, "your pattern");
    pattern(text, &r, "your pattern");
}

#[test]
fn unicode_offsets_survive_restoration() {
    let r =
        rules(json!({"patterns": ["maple orchard|orchard budget"], "allow": ["maple orchard"]}));
    for text in ["é maple orchard budget é", "Ｘ maple orchard budget Ｘ"] {
        file(text, &r, "your pattern");
        kinds(text, &r, "your pattern");
        pattern(text, &r, "your pattern");
    }
}

#[test]
fn private_address_overlaps_allowed_address() {
    let r = rules(json!({"allow": ["10.10.1.2"]}));
    file("10.10.1.2.3", &r, "private address");
    kinds("10.10.1.2.3", &r, "private address");
}

fn email_overlap(domain: &str) {
    let first = format!("a@{domain}");
    let text = format!("{first}@{}.{}", "c", "co");
    let r = rules(json!({"allow": [first]}));
    file(&text, &r, "email");
    kinds(&text, &r, "email");
}

#[test]
fn emails_share_a_middle() {
    email_overlap(&format!("{}.{}", "b", "co"));
}

#[test]
fn exempt_email_does_not_hide_real_email() {
    email_overlap("example.com");
}

#[test]
fn a_reserved_email_does_not_hide_a_real_one_that_starts_in_its_domain() {
    let real = format!("@{}.{}", "c", "co");
    let r = rules(json!({}));
    for text in [
        format!("z@w.test{real}"),
        format!("a@example.com{real}"),
        format!("a@example.com+x{real}"),
        format!("a@example.com.{real}"),
        format!("a@b.test@d.invalid{real}"),
    ] {
        file(&text, &r, "email");
        kinds(&text, &r, "email");
        file_kind(&format!("public\nnotes\n{text}"), &r, "email", 3);
    }
}

#[test]
fn an_allowed_phrase_leaves_the_real_email_behind_a_reserved_one() {
    let text = format!("z@w.test@{}.{}", "c", "co");
    for allowed in ["z@w", "z@w.test", "z@w.test@c", "test@c"] {
        let r = rules(json!({"allow": [allowed]}));
        file(&text, &r, "email");
        kinds(&text, &r, "email");
    }
    clean(&text, &rules(json!({"allow": [text]})));

    let text = format!("z@-w.test@{}.{}", "c", "co");
    let r = rules(json!({"allow": [&text[3..]]}));
    file(&text, &r, "email");
    kinds(&text, &r, "email");
}

#[test]
fn what_a_check_skips_stays_clean_alone() {
    let r = rules(json!({}));
    for text in [
        "a@example.com",
        "a.b+c@example.org, d@w.test; e@f.localhost",
        "a@b.test@d.invalid",
        "a@example.com@",
        "SHA-256 and UTF-8-16",
        "notes.local.example.com",
    ] {
        clean(text, &r);
    }
}

#[test]
fn unbounded_term_overlaps_itself() {
    // The x at either end defeats bounded searches. find_iter returns only the first
    // ana[separator]ana, held by the allow, and skips the second starting in its middle.
    let r = rules(json!({"terms": ["ana ana"], "allow": ["xana ana"]}));
    file("xana ana anax", &r, "your term");
    kinds("xana ana anax", &r, "your term");
}

#[test]
fn separate_patterns_already_find_the_overlap() {
    let r =
        rules(json!({"patterns": ["maple orchard", "orchard budget"], "allow": ["maple orchard"]}));
    file("maple orchard budget", &r, "your pattern");
    kinds("maple orchard budget", &r, "your pattern");
    pattern("maple orchard budget", &r, "your pattern");
}

fn clean(text: &str, r: &Rules) {
    assert!(anonymize::text_kinds(text, r).is_empty(), "{text:?}");
    assert_eq!(anonymize::pattern_kind(text, r), None);
    assert!(
        matches!(
            anonymize::file(
                Path::new("SKILL.md"),
                text.as_bytes(),
                r,
                &mut Mapping::default()
            ),
            FileResult::Kept(_)
        ),
        "{text:?}"
    );
}

#[test]
fn contained_hits_and_repeated_allows_stay_clean() {
    for source in [
        "maple orchard|orchard budget",
        "maple orchard|maple orchard budget",
        r"\Bchard budget",
        r"orchard bud\B",
    ] {
        let r = rules(json!({"patterns": [source], "allow": ["maple orchard"]}));
        clean("maple orchard", &r);
        clean("maple orchard maple orchard", &r);
        let r =
            rules(json!({"patterns": [source], "allow": ["whole maple orchard budget phrase"]}));
        clean("whole maple orchard budget phrase", &r);
    }
}

#[test]
fn touching_allows_do_not_combine() {
    let r = rules(
        json!({"patterns": ["orchard;;budget"], "allow": ["maple orchard;", ";budget plan"]}),
    );
    file("maple orchard;;budget plan", &r, "your pattern");
    kinds("maple orchard;;budget plan", &r, "your pattern");
    pattern("maple orchard;;budget plan", &r, "your pattern");
}
