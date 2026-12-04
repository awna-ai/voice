#[path = "../../core/tests/common/mod.rs"]
mod common;
use common::Scratch;
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    process::{Command, Output, Stdio},
};
use voice_api::dto::NewAssistantRequest;

fn run(home: &Scratch, args: &[&str], input: Option<&Value>) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_voice"))
        .env("HOME", &home.0)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(input) = input {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.to_string().as_bytes())
            .unwrap();
    }
    child.wait_with_output().unwrap()
}
fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn roles_cli_lists_suggests_saves_and_reads_taste() {
    let home = Scratch::new("roles-cli");
    voice_api::new_assistant_in(
        &home.0,
        &home.0.join(".claude"),
        NewAssistantRequest {
            name: "Pebble".into(),
            pronouns: "they/them".into(),
            principal: "Quill".into(),
            principal_pronouns: "they/them".into(),
        },
    )
    .unwrap();
    let map = home.0.join(".claude/crew/pebble/facets.json");
    let before = fs::read(&map).unwrap();
    let listed: Value = serde_json::from_str(&success(run(
        &home,
        &["roles", "list", "pebble", "--json"],
        None,
    )))
    .unwrap();
    assert_eq!(listed["hasMap"], true);
    let suggested: Value = serde_json::from_str(&success(run(
        &home,
        &["roles", "suggest", "pebble", "--json"],
        None,
    )))
    .unwrap();
    assert_eq!(suggested["check"]["passed"], true);
    assert_eq!(fs::read(&map).unwrap(), before);
    let plain = success(run(&home, &["roles", "suggest", "pebble"], None));
    assert!(plain.contains("planner\t"), "{plain}");
    assert!(plain.ends_with("Every kind and skill has a role or is shared.\n"));
    let taste: Value = serde_json::from_str(&success(run(
        &home,
        &["roles", "taste", "pebble", "planner", "--json"],
        None,
    )))
    .unwrap();
    assert!(taste["text"].is_string());
    assert!(!taste["version"].as_str().unwrap().is_empty());
    let mut request = json!({
        "version": suggested["version"], "skillsDir": suggested["skillsDir"],
        "roles": suggested["roles"].as_array().unwrap().iter().map(|role| json!({
            "id": role["id"], "label": role["label"], "kinds": role["kinds"], "skills": role["skills"]
        })).collect::<Vec<_>>(),
        "shared": [{"skill":"plain-words", "reason":"Useful everywhere."}],
        "taste": {"version": taste["version"], "id":"planner", "text":"Prefer small steps.\n"}
    });
    request["roles"][0]["label"] = json!("Careful planner");
    let saved = success(run(
        &home,
        &["roles", "save", "pebble", "--stdin"],
        Some(&request),
    ));
    assert!(saved.contains("Careful planner"), "{saved}");
    let listed = success(run(&home, &["roles", "list", "pebble"], None));
    assert!(listed.contains("Careful planner"), "{listed}");
    assert!(
        listed.contains("plain-words\tUseful everywhere."),
        "{listed}"
    );
    assert_eq!(
        success(run(&home, &["roles", "taste", "pebble", "planner"], None)),
        "Prefer small steps.\n"
    );
    let after = fs::read(&map).unwrap();
    let refused = run(
        &home,
        &["roles", "save", "pebble", "--stdin"],
        Some(&request),
    );
    assert_eq!(refused.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(refused.stderr).unwrap(),
        "voice: Pebble's roles changed since you opened them. Look again.\n"
    );
    assert!(refused.stdout.is_empty());
    assert_eq!(fs::read(&map).unwrap(), after);
    let mut invalid = request.clone();
    invalid["slug"] = json!("someone-else");
    let refused = run(
        &home,
        &["roles", "save", "pebble", "--stdin"],
        Some(&invalid),
    );
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        String::from_utf8(refused.stderr)
            .unwrap()
            .contains("must omit slug")
    );
    invalid.as_object_mut().unwrap().remove("slug");
    invalid["extra"] = json!(true);
    let refused = run(
        &home,
        &["roles", "save", "pebble", "--stdin"],
        Some(&invalid),
    );
    assert_eq!(refused.status.code(), Some(2));
    assert!(
        String::from_utf8(refused.stderr)
            .unwrap()
            .contains("unknown field")
    );
    assert_eq!(fs::read(&map).unwrap(), after);
}
