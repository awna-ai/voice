pub mod common;
use common::{
    Scratch,
    pb6::{Wrapper, git, git_output, init},
};
use serde_json::json;
use std::{fs, os::unix::fs::symlink, path::Path};
use voice_save::{
    git::{self as saving, Env, Git, Identity},
    text,
};

fn who() -> Identity {
    Identity {
        name: "rowan-vale".into(),
        email: "4242+rowan-vale@users.noreply.github.com".into(),
    }
}
fn files(repo: &Path, branch: &str) -> String {
    git(repo, &["ls-tree", "-r", "--name-only", branch])
}

#[test]
fn refuses_a_map_set_only_in_private_json_whatever_its_value() {
    let scratch = Scratch::new("compartments-only-here");
    fs::write(scratch.0.join("member.json"), r#"{"name":"Wren"}"#).unwrap();
    for value in [
        json!(null),
        json!({}),
        json!(1),
        json!("/nowhere/fences.json"),
    ] {
        fs::write(
            scratch.0.join("private.json"),
            json!({"compartments": value}).to_string(),
        )
        .unwrap();
        assert_eq!(
            saving::folder_files(&scratch.0).unwrap_err().to_string(),
            text::COMPARTMENTS_ONLY_HERE,
            "private value: {value}"
        );
    }
}

#[test]
fn saves_the_marker_and_keeps_the_map_private() {
    let scratch = Scratch::new("compartments-marker");
    let outside = Scratch::new("compartments-private-map");
    let map = outside.0.join("fences.json");
    fs::write(&map, r#"{"version":1,"compartments":{}}"#).unwrap();
    fs::write(
        scratch.0.join("member.json"),
        r#"{"name":"Wren","compartments":true}"#,
    )
    .unwrap();
    fs::write(
        scratch.0.join("private.json"),
        json!({"compartments": map}).to_string(),
    )
    .unwrap();
    let listed = saving::folder_files(&scratch.0).unwrap();
    assert!(listed.contains(&"member.json".into()));
    assert!(!listed.contains(&"private.json".into()));
}

#[test]
fn refuses_a_map_file_inside_the_folder() {
    let scratch = Scratch::new("compartments-inside");
    let outside = Scratch::new("compartments-link");
    fs::create_dir(scratch.0.join("maps")).unwrap();
    let map = scratch.0.join("maps/fences.json");
    fs::write(&map, r#"{"version":1,"compartments":{}}"#).unwrap();
    let link = outside.0.join("fences.json");
    symlink(&map, &link).unwrap();
    fs::write(
        scratch.0.join("member.json"),
        r#"{"name":"Wren","compartments":true}"#,
    )
    .unwrap();
    for path in [json!("maps/fences.json"), json!(map), json!(link)] {
        fs::write(
            scratch.0.join("private.json"),
            json!({"compartments": path}).to_string(),
        )
        .unwrap();
        assert_eq!(
            saving::folder_files(&scratch.0).unwrap_err().to_string(),
            text::compartment_map_in_folder("maps/fences.json"),
            "map path: {path}"
        );
    }
    fs::remove_file(scratch.0.join("private.json")).unwrap();
    fs::write(
        scratch.0.join("member.json"),
        r#"{"compartments":"maps/fences.json"}"#,
    )
    .unwrap();
    assert_eq!(
        saving::folder_files(&scratch.0).unwrap_err().to_string(),
        text::compartment_map_in_folder("maps/fences.json")
    );
}

#[test]
fn checks_member_json_path_even_when_private_json_overrides() {
    let scratch = Scratch::new("compartments-overridden");
    let outside = Scratch::new("compartments-outside");
    fs::create_dir(scratch.0.join("maps")).unwrap();
    fs::write(scratch.0.join("maps/fences.json"), "{}").unwrap();
    let map = outside.0.join("fences.json");
    fs::write(&map, "{}").unwrap();
    fs::write(
        scratch.0.join("member.json"),
        r#"{"compartments":"maps/fences.json"}"#,
    )
    .unwrap();
    fs::write(
        scratch.0.join("private.json"),
        json!({"compartments": map}).to_string(),
    )
    .unwrap();
    assert_eq!(
        saving::folder_files(&scratch.0).unwrap_err().to_string(),
        text::compartment_map_in_folder("maps/fences.json")
    );
}

#[test]
fn resolves_home_and_dot_dot() {
    let home = Scratch::new("compartments-home");
    let folder = home.0.join("crew/wren");
    fs::create_dir_all(folder.join("maps")).unwrap();
    fs::write(folder.join("maps/fences.json"), "{}").unwrap();
    fs::write(folder.join("member.json"), r#"{"compartments":true}"#).unwrap();
    fs::write(home.0.join("elsewhere.json"), "{}").unwrap();
    for value in [
        "~/crew/wren/maps/fences.json",
        "../wren/maps/fences.json",
        "~//crew/wren/maps/fences.json",
        "./~/crew/wren/maps/fences.json",
    ] {
        fs::write(
            folder.join("private.json"),
            json!({"compartments": value}).to_string(),
        )
        .unwrap();
        assert_eq!(
            voice_save::compartments::check_with_home(&folder, Some(&home.0))
                .unwrap_err()
                .to_string(),
            text::compartment_map_in_folder("maps/fences.json"),
            "map path: {value}"
        );
    }
    fs::write(
        folder.join("private.json"),
        json!({"compartments": "~/elsewhere.json"}).to_string(),
    )
    .unwrap();
    voice_save::compartments::check_with_home(&folder, Some(&home.0)).unwrap();
}

#[test]
fn refuses_a_home_path_it_cannot_place() {
    let home = Scratch::new("compartments-unclear-home");
    let folder = home.0.join("crew/wren");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("member.json"), r#"{"compartments":true}"#).unwrap();
    for value in [
        "~",
        "~wren/fences.json",
        "~/fences.json",
        "./~wren/fences.json",
    ] {
        fs::write(
            folder.join("private.json"),
            json!({"compartments": value}).to_string(),
        )
        .unwrap();
        assert_eq!(
            voice_save::compartments::check_with_home(&folder, None)
                .unwrap_err()
                .to_string(),
            text::COMPARTMENTS_PATH_UNCLEAR,
            "map path: {value}"
        );
    }
    fs::write(
        folder.join("private.json"),
        json!({"compartments": "~"}).to_string(),
    )
    .unwrap();
    voice_save::compartments::check_with_home(&folder, Some(&home.0)).unwrap();
}

#[test]
fn refuses_a_map_written_inside_member_json() {
    let scratch = Scratch::new("compartments-inline");
    fs::write(
        scratch.0.join("member.json"),
        r#"{"compartments":{"version":1,"compartments":{}}}"#,
    )
    .unwrap();
    assert_eq!(
        saving::folder_files(&scratch.0).unwrap_err().to_string(),
        text::COMPARTMENTS_IN_MEMBER
    );
}

#[test]
fn refuses_in_order() {
    let scratch = Scratch::new("compartments-order");
    fs::write(scratch.0.join("member.json"), r#"{"name":"Wren"}"#).unwrap();
    fs::write(scratch.0.join("fences.json"), "{}").unwrap();
    fs::write(
        scratch.0.join("private.json"),
        r#"{"compartments":"fences.json"}"#,
    )
    .unwrap();
    assert_eq!(
        saving::folder_files(&scratch.0).unwrap_err().to_string(),
        text::COMPARTMENTS_ONLY_HERE
    );
}

#[test]
fn passes_what_holds_no_map() {
    let scratch = Scratch::new("compartments-no-map");
    fs::write(scratch.0.join("member.json"), r#"{"name":"Wren"}"#).unwrap();
    saving::folder_files(&scratch.0).unwrap();
    fs::write(scratch.0.join("private.json"), "local private bytes\n").unwrap();
    saving::folder_files(&scratch.0).unwrap();
    fs::remove_file(scratch.0.join("private.json")).unwrap();
    fs::write(
        scratch.0.join("member.json"),
        r#"{"name":"Wren","compartments":true}"#,
    )
    .unwrap();
    saving::folder_files(&scratch.0).unwrap();
    fs::write(
        scratch.0.join("private.json"),
        r#"{"compartments":"missing-fences.json"}"#,
    )
    .unwrap();
    saving::folder_files(&scratch.0).unwrap();
}

#[test]
fn the_sentences_are_said() {
    assert!(text::is_said(text::COMPARTMENTS_PATH_UNCLEAR));
    assert!(text::is_said(text::COMPARTMENTS_ONLY_HERE));
    assert!(text::is_said(text::COMPARTMENTS_IN_MEMBER));
    assert!(text::is_said(&text::compartment_map_in_folder(
        "maps/fences.json"
    )));
}

#[test]
fn a_commit_carries_the_marker_only() {
    let scratch = Scratch::new("compartments-commit");
    let repo = scratch.0.join("backup.git");
    init(&repo, true);
    let folder = scratch.0.join("member");
    fs::create_dir(&folder).unwrap();
    let outside = Scratch::new("compartments-commit-private-map");
    let map = outside.0.join("fences.json");
    fs::write(&map, r#"{"version":1,"compartments":{}}"#).unwrap();
    fs::write(
        folder.join("member.json"),
        r#"{"name":"Wren","compartments":true}"#,
    )
    .unwrap();
    fs::write(
        folder.join("private.json"),
        json!({"compartments": map}).to_string(),
    )
    .unwrap();
    let wrapper = Wrapper::new(&scratch.0, false);
    let saving = Git::at(wrapper.program);
    saving::commit_folder(
        &saving,
        Env::Own,
        &repo,
        "main",
        &folder,
        "crew/wren",
        &who(),
        "Save Wren",
    )
    .unwrap();
    let tree = files(&repo, "main");
    assert!(tree.lines().any(|path| path == "crew/wren/member.json"));
    assert!(
        tree.lines()
            .all(|path| !path.ends_with("private.json") && !path.ends_with("fences.json"))
    );
    let blob = git_output(&repo, &["show", "main:crew/wren/member.json"]);
    assert!(blob.status.success());
    assert_eq!(blob.stdout, fs::read(folder.join("member.json")).unwrap());
    let head = git(&repo, &["rev-parse", "main"]);
    fs::write(folder.join("member.json"), r#"{"name":"Wren"}"#).unwrap();
    let error = saving::commit_folder(
        &saving,
        Env::Own,
        &repo,
        "main",
        &folder,
        "crew/wren",
        &who(),
        "Save Wren",
    )
    .err()
    .unwrap();
    assert_eq!(error.to_string(), text::COMPARTMENTS_ONLY_HERE);
    assert_eq!(git(&repo, &["rev-parse", "main"]), head);
}
