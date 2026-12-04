mod common;
use common::{Scratch, parity_tools_available, repo};
use serde_json::{Value, json};
use std::{fs, process::Command};
use voice_core::facets;

const DECISIONS: &str = "# Decisions\n## By kind of question\n### scope\nA rule.\n### other\nAnother rule.\n## Later\n### ignored\n";

fn map() -> Value {
    json!({"version":1,"facets":{"planner":{"label":"Planner","categories":["scope","other"],"skills":["draft"]}},"exempt_skills":{"shared":"Used by all roles."}})
}

fn compare(value: &Value, skill_directory: bool, missing: bool) {
    compare_input(value, None, skill_directory, missing);
}

fn compare_input(value: &Value, raw: Option<&[u8]>, skill_directory: bool, missing: bool) {
    if !parity_tools_available() {
        return;
    }
    let scratch = Scratch::new("facets-parity");
    let home = scratch.0.join("home");
    fs::create_dir(&home).unwrap();
    let member = json!({"name":"Pebble","slug":"pebble","principal":"Quill","principal_slug":"quill","pronouns":"they/them","principal_pronouns":"they/them","state_dir":scratch.0.join("state"),"mark_word":"Pebble","filters":{"excluded_folders":"private","personal":"family","secret":"password","pasted_prefixes":["You are "]},"codebook":{"categories":["scope","other","codebook-only"]}});
    fs::write(
        scratch.0.join("member.json"),
        serde_json::to_vec(&member).unwrap(),
    )
    .unwrap();
    fs::write(scratch.0.join("decisions.md"), DECISIONS).unwrap();
    let skills_path = home.join("skills");
    let mut value = value.clone();
    if skill_directory {
        value["skills_dir"] = json!("~/skills");
        if !missing {
            fs::create_dir(&skills_path).unwrap();
            for name in ["draft", "shared", ".hidden", "unowned"] {
                fs::create_dir(skills_path.join(name)).unwrap();
            }
            fs::write(skills_path.join("plain-file"), "not a skill").unwrap();
            #[cfg(unix)]
            {
                std::os::unix::fs::symlink(skills_path.join("draft"), skills_path.join("linked"))
                    .unwrap();
                std::os::unix::fs::symlink(
                    skills_path.join("plain-file"),
                    skills_path.join("linked-file"),
                )
                .unwrap();
            }
        }
    }
    let bytes = raw
        .map(Vec::from)
        .unwrap_or_else(|| serde_json::to_vec(&value).unwrap());
    fs::write(scratch.0.join("facets.json"), &bytes).unwrap();
    let output = Command::new("python3")
        .arg("-I")
        .arg(repo().join("scripts/crew_decisions.py"))
        .arg("--member")
        .arg(scratch.0.join("member.json"))
        .args(["facet", "check"])
        .env("HOME", &home)
        .current_dir(&scratch.0)
        .output()
        .unwrap();
    match facets::parse(&bytes) {
        Err(error) => {
            assert_eq!(output.status.code(), Some(2), "{output:?}");
            if raw.is_none() {
                assert_eq!(output.stdout, b"");
                assert_eq!(
                    format!("crew_decisions: {error}\n").as_bytes(),
                    output.stderr,
                    "{value}"
                );
            }
        }
        Ok(mut map) => {
            let mut known = facets::sections(DECISIONS).unwrap();
            known.push("codebook-only".into());
            let folders = if skill_directory && !missing {
                Some(facets::skill_folders(&skills_path).unwrap())
            } else {
                None
            };
            if let Some(path) = &map.skills_dir {
                map.skills_dir = Some(
                    facets::expand_home(path, &home)
                        .to_string_lossy()
                        .into_owned(),
                );
            }
            let checked = facets::check(&map, &known, folders.as_deref());
            assert_eq!(
                output.status.code(),
                Some(i32::from(!checked.problems.is_empty())),
                "{output:?}"
            );
            assert_eq!(checked.text().as_bytes(), output.stdout, "{value}");
            assert_eq!(output.stderr, b"");
        }
    }
}

#[test]
fn ownership_and_skill_directory_cases_match_python_stdout_and_exit() {
    let mut clean = map();
    clean["facets"]["planner"]["categories"] = json!(["scope", "other", "codebook-only"]);
    compare(&clean, false, false);
    compare(&map(), false, false); // Unowned category.
    let mut duplicate = map();
    duplicate["facets"]["maker"] =
        json!({"label":"Maker","categories":["scope","unknown"],"skills":["draft","shared"]});
    duplicate["facets"]["planner"]["categories"] = json!(["scope", "scope", "other"]);
    duplicate["facets"]["planner"]["skills"] = json!(["draft", "draft"]);
    compare(&duplicate, false, false); // Duplicate ownership, unknown, shared and duplicate listing.
    compare(&clean, true, false); // Installed folders, hidden entries, files and links.
    compare(&clean, true, true); // Missing directory.
}

#[test]
fn map_validation_refusals_match_python_stderr_and_exit() {
    for key in ["version", "facets", "exempt_skills"] {
        let mut value = map();
        value.as_object_mut().unwrap().remove(key);
        compare(&value, false, false);
    }
    for field in ["label", "categories", "skills"] {
        let mut value = map();
        value["facets"]["planner"]
            .as_object_mut()
            .unwrap()
            .remove(field);
        compare(&value, false, false);
    }
    for invalid in [json!(null), json!([]), json!("Planner")] {
        let mut value = map();
        value["facets"]["planner"] = invalid;
        compare(&value, false, false);
    }
    for version in [json!(null), json!(0), json!(true), json!(1.0), json!("1")] {
        let mut value = map();
        value["version"] = version;
        compare(&value, false, false);
    }
    compare(&json!([]), false, false);
    for invalid in [json!(null), json!([]), json!({})] {
        let mut value = map();
        value["facets"] = invalid;
        compare(&value, false, false);
    }
    for id in ["1bad", "Upper", "a_b", "a/b"] {
        let mut value = map();
        let facet = value["facets"]["planner"].clone();
        value["facets"] = json!({id:facet});
        compare(&value, false, false);
    }
    for label in [
        json!(null),
        json!(1),
        json!(""),
        json!(" \n\t"),
        json!("bad\u{7f}"),
        json!("\u{1c}"),
    ] {
        let mut value = map();
        value["facets"]["planner"]["label"] = label;
        compare(&value, false, false);
    }
    for field in ["categories", "skills"] {
        for invalid in [
            json!(null),
            json!("scope"),
            json!([1]),
            json!(["bad\nline"]),
        ] {
            let mut value = map();
            value["facets"]["planner"][field] = invalid;
            compare(&value, false, false);
        }
    }
    for invalid in [
        json!(null),
        json!([]),
        json!({"draft":null}),
        json!({"draft":" "}),
        json!({"bad\nname":"Reason"}),
    ] {
        let mut value = map();
        value["exempt_skills"] = invalid;
        compare(&value, false, false);
    }
    for invalid in [json!(null), json!(1), json!("")] {
        let mut value = map();
        value["skills_dir"] = invalid;
        compare(&value, false, false);
    }
}

#[test]
fn malformed_json_refusals_match_python_exit() {
    for text in [
        "tru",
        "fals",
        "nul",
        "truex",
        "{\"x\":tru}",
        "[1e]",
        "[1.]",
        "01",
        "{\"x\":01}",
        "-",
        "[--1]",
        "\"\\uZZZZ\"",
        "\"\\u12\"",
        "\"\\q\"",
        "{\"x\":\"\\u12x4\"}",
    ] {
        compare_input(&map(), Some(text.as_bytes()), false, false);
    }
    for bytes in [
        &b"\xff"[..],
        &b"\xc3x"[..],
        &b"\xe2\x82"[..],
        &b"\xef\xbb\xbf{}"[..],
    ] {
        compare_input(&map(), Some(bytes), false, false);
    }
}
