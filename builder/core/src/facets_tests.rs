use super::*;

fn template() -> &'static [u8] {
    crate::template::FILES
        .iter()
        .find(|(name, _)| *name == "facets.json")
        .unwrap()
        .1
        .as_bytes()
}

#[test]
fn template_roundtrip_keeps_every_byte() {
    let map = parse(template()).expect("the compiled template is valid");
    assert_eq!(map.facets[0].0, "planner");
    assert_eq!(to_bytes(&map), template());
}

#[test]
fn check_reports_python_order_and_counts() {
    let mut map = parse(template()).unwrap();
    map.facets.truncate(2);
    map.facets[0].1.categories = vec!["scope".into(), "scope".into(), "missing".into()];
    map.facets[1].1.categories = vec!["scope".into()];
    map.facets[0].1.skills = vec!["draft".into(), "draft".into()];
    map.facets[1].1.skills = vec!["draft".into()];
    map.exempt_skills = vec![("draft".into(), "Shared".into())];
    let result = check(
        &map,
        &["scope".into(), "other".into()],
        Some(&["new".into()]),
    );
    assert_eq!(
        result.text(),
        "unowned category: other\ncategory scope owned by maker, planner\nfacet planner names unknown category missing\nskill draft owned by maker, planner\nskill draft is both owned (maker, planner) and exempt\nfacet planner lists category scope twice\nfacet planner lists skill draft twice\nskill folder new has no owner and is not exempt\n"
    );
}

#[test]
fn sections_only_include_exact_question_section() {
    assert_eq!(sections("### ignored\n## By kind of question\r\n### scope\r\ntext\n### other\n## Later\n### ignored\n").unwrap(), vec!["scope", "other"]);
    assert_eq!(
        sections("## Something else").unwrap_err(),
        "decisions.md: missing ## By kind of question"
    );
}

#[test]
fn suggestions_always_cover_invented_categories_and_skills() {
    for kinds in [
        vec![],
        vec!["scope", "other"],
        vec!["gardening", "weaving"],
        vec!["writing-voice", "scope", "other"],
    ] {
        for skills in [
            vec![],
            vec!["plain-words", "research-methods", "grant-writing"],
            vec!["WRITING.notes", "planning_tools"],
        ] {
            let kinds = kinds.iter().map(|s| (*s).into()).collect::<Vec<String>>();
            let skills = skills.iter().map(|s| (*s).into()).collect::<Vec<String>>();
            let suggested = suggest(&parse(template()).unwrap(), &kinds, &skills, "~/skills");
            assert_eq!(suggested.skills_dir.as_deref(), Some("~/skills"));
            assert!(suggested.exempt_skills.is_empty());
            assert!(check(&suggested, &kinds, Some(&skills)).problems.is_empty());
            assert_eq!(
                suggested,
                suggest(&parse(template()).unwrap(), &kinds, &skills, "~/skills")
            );
        }
    }
}

#[test]
fn extended_map_keeps_order_and_unknown_values() {
    let bytes = br#"{"version":1,"skills_dir":"~/skills","facets":{"quill":{"label":"Quill","categories":["other"],"skills":[],"note":{"z":2,"a":1}}},"exempt_skills":{"z":"last","a":"first"},"extension":{"b":[1,true]}}"#;
    let map = parse(bytes).unwrap();
    assert_eq!(map.exempt_skills[0].0, "z");
    assert_eq!(parse(&to_bytes(&map)).unwrap(), map);
    let text = String::from_utf8(to_bytes(&map)).unwrap();
    assert!(text.find("\"skills_dir\"").unwrap() < text.find("\"facets\"").unwrap());
    assert!(text.find("\"skills\"").unwrap() < text.find("\"note\"").unwrap());
    assert!(text.find("\"exempt_skills\"").unwrap() < text.find("\"extension\"").unwrap());
}

#[test]
fn suggestion_scores_words_prefixes_and_earlier_ties() {
    let mut map = parse(template()).unwrap();
    map.facets.truncate(3);
    map.facets[0].1.label = "Planning Research".into();
    map.facets[0].1.categories = vec!["research".into()];
    map.facets[1].1.label = "Research Maker".into();
    map.facets[1].1.categories = vec!["tooling".into()];
    map.facets[2].1.categories = vec!["other".into()];
    let suggested = suggest(
        &map,
        &["research".into(), "tooling".into(), "other".into()],
        &[
            "researching_methods".into(),
            "TOOLING.build".into(),
            "unmatched".into(),
        ],
        "skills",
    );
    assert_eq!(suggested.facets[0].1.skills, vec!["researching_methods"]);
    assert_eq!(suggested.facets[1].1.skills, vec!["TOOLING.build"]);
    assert_eq!(suggested.facets[2].1.skills, vec!["unmatched"]);
}

#[test]
fn expands_only_current_home_not_other_users_or_relative_paths() {
    let home = std::path::Path::new("injected-home");
    assert_eq!(expand_home("~", home), home);
    assert_eq!(expand_home("~/skills", home), home.join("skills"));
    assert_eq!(
        expand_home("~quill/skills", home),
        std::path::Path::new("~quill/skills")
    );
    assert_eq!(
        expand_home("relative/skills", home),
        std::path::Path::new("relative/skills")
    );
}

#[test]
fn malformed_json_uses_serde_diagnostics() {
    for bytes in [
        &b""[..],
        &b"{"[..],
        &b"{x"[..],
        &b"{\"version\":"[..],
        &b"{\"x\":1,}"[..],
        &b"[1,]"[..],
        &b"{\"x\":1 \"y\":2}"[..],
        &b"\"bad"[..],
        &b"true false"[..],
        &b"\xff"[..],
        &b"\xc3x"[..],
        &b"\xe2\x82"[..],
        &b"\xe2\x82x"[..],
        &b"\xef\xbb\xbf{}"[..],
        "\"é\\é\"".as_bytes(),
        "\"é\" x".as_bytes(),
        "{\"é\":}".as_bytes(),
        &b"tru"[..],
        &b"fals"[..],
        &b"nul"[..],
        &b"truex"[..],
        &b"{\"x\":tru}"[..],
        &b"[1e]"[..],
        &b"[1.]"[..],
        &b"01"[..],
        &b"{\"x\":01}"[..],
        &b"-"[..],
        &b"[--1]"[..],
        &b"\"\\uZZZZ\""[..],
        &b"\"\\u12\""[..],
        &b"\"\\q\""[..],
        &b"{\"x\":\"\\u12x4\"}"[..],
    ] {
        let expected = serde_json::from_slice::<serde_json::Value>(bytes).unwrap_err();
        assert_eq!(
            parse(bytes).unwrap_err(),
            format!("facets.json: {expected}")
        );
    }
}

#[test]
fn invalid_facet_ids_use_plain_single_quotes() {
    for id in ["1bad", "bad'quote", "bad\"quote", "bad\nline"] {
        let bytes = serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "facets": {id: {"label": "Planner", "categories": [], "skills": []}},
            "exempt_skills": {}
        }))
        .unwrap();
        assert_eq!(
            parse(&bytes).unwrap_err(),
            format!("facets.json: invalid facet id '{id}'")
        );
    }
}

#[test]
fn sections_accept_cr_only_decisions_files() {
    assert_eq!(sections("# Decisions\r## By kind of question\r### scope\rText\r### other\r## Later\r### ignored\r").unwrap(), vec!["scope", "other"]);
}

#[test]
fn suggestion_keeps_shared_reasons_and_missing_owned_skills() {
    let template = parse(br#"{"version":1,"facets":{"planner":{"label":"Planner","categories":["scope"],"skills":["gone"]}},"exempt_skills":{"old":"Every role uses it."}}"#).unwrap();
    let suggested = suggest(
        &template,
        &["scope".into()],
        &["old".into(), "new".into()],
        "skills",
    );
    assert_eq!(suggested.exempt_skills, template.exempt_skills);
    assert!(
        suggested
            .facets
            .iter()
            .any(|(_, f)| f.skills.contains(&"gone".into()))
    );
    assert!(
        check(
            &suggested,
            &["scope".into()],
            Some(&["old".into(), "new".into()])
        )
        .problems
        .is_empty()
    );
}
