use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};
use voice_api::{dto::*, *};
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Home(PathBuf);
impl Home {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "voice-api-roles-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        let path = path.canonicalize().unwrap();
        new_assistant_in(
            &path,
            &path.join(".claude"),
            NewAssistantRequest {
                name: "Pebble".into(),
                pronouns: "they/them".into(),
                principal: "Quill".into(),
                principal_pronouns: "they/them".into(),
            },
        )
        .unwrap();
        Self(path)
    }
    fn member(&self) -> PathBuf {
        self.0.join(".claude/crew/pebble")
    }
}
impl Drop for Home {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn slug() -> SlugRequest {
    SlugRequest {
        slug: "pebble".into(),
    }
}

#[test]
fn missing_map_is_an_explicit_empty_state() {
    let home = Home::new();
    fs::remove_file(home.member().join("facets.json")).unwrap();
    let result = roles_in(&home.0, slug()).unwrap();
    assert!(!result.has_map);
    assert_eq!(result.version, "none");
    assert!(result.roles.is_empty());
    assert!(!result.check.passed);
    assert!(result.check.problems.is_empty());
    assert!(result.editable);
}

fn save_request(roles: &Roles) -> SaveRolesRequest {
    SaveRolesRequest {
        slug: "pebble".into(),
        version: roles.version.clone(),
        skills_dir: roles.skills_dir.clone(),
        roles: roles
            .roles
            .iter()
            .map(|r| RoleInput {
                id: Some(r.id.clone()),
                label: r.label.clone(),
                kinds: r.kinds.clone(),
                skills: r.skills.clone(),
            })
            .collect(),
        shared: roles.shared.clone(),
        taste: None,
    }
}
fn skills(home: &Home) {
    for skill in ["grant-writing", "research-methods", "plain-words"] {
        fs::create_dir_all(home.0.join(".claude/skills").join(skill)).unwrap();
    }
}
fn setup() -> (Home, Roles) {
    let home = Home::new();
    skills(&home);
    let suggested = suggest_roles_in(&home.0, slug()).unwrap();
    let saved = save_roles_in(&home.0, save_request(&suggested)).unwrap();
    (home, saved)
}
fn taste_request(id: &str) -> TasteRequest {
    TasteRequest {
        slug: "pebble".into(),
        id: id.into(),
    }
}
fn snapshot(home: &Home) -> Vec<u8> {
    fs::read(home.member().join("facets.json")).unwrap()
}

#[test]
fn suggestion_without_a_skills_folder_can_be_saved() {
    let home = Home::new();
    assert!(!home.0.join(".claude/skills").exists());
    let suggested = suggest_roles_in(&home.0, slug()).unwrap();
    assert!(suggested.check.passed, "{:?}", suggested.check);
    assert_eq!(suggested.check.skills_folder, SkillsFolder::None);
    let saved = save_roles_in(&home.0, save_request(&suggested)).unwrap();
    assert!(saved.check.passed);
    let map: serde_json::Value = serde_json::from_slice(&snapshot(&home)).unwrap();
    assert!(map.get("skills_dir").is_none());
}

#[test]
fn saving_suggested_skills_folder_keeps_discovery_and_refuses_another_path() {
    let home = Home::new();
    skills(&home);
    let suggested = suggest_roles_in(&home.0, slug()).unwrap();
    let suggested_json = serde_json::to_value(&suggested).unwrap();
    assert_eq!(suggested_json["skillsDir"], "~/.claude/skills");
    let mut request = serde_json::to_value(save_request(&suggested)).unwrap();
    request["skillsDir"] = suggested_json["skillsDir"].clone();
    let saved = save_roles_in(&home.0, serde_json::from_value(request).unwrap()).unwrap();
    let map: serde_json::Value = serde_json::from_slice(&snapshot(&home)).unwrap();
    assert_eq!(map["skills_dir"], "~/.claude/skills");
    assert_eq!(saved.check.skills_folder, SkillsFolder::Checked);
    fs::create_dir_all(home.0.join(".claude/skills/new-skill")).unwrap();
    let checked = roles_in(&home.0, slug()).unwrap();
    assert!(
        checked
            .check
            .problems
            .contains(&RolesProblem::UnownedSkill {
                skill: "new-skill".into(),
            })
    );

    let before = snapshot(&home);
    let mut request = serde_json::to_value(save_request(&saved)).unwrap();
    request["skillsDir"] = serde_json::json!("~/another-folder");
    let refused = save_roles_in(&home.0, serde_json::from_value(request).unwrap()).unwrap_err();
    assert_eq!(
        refused.message,
        "Keep the current skills folder, or use the usual skills folder on this computer."
    );
    assert_eq!(snapshot(&home), before);
}

#[test]
fn saving_keeps_a_configured_skills_folder_when_unchanged_or_omitted() {
    let (home, _) = setup();
    fs::rename(
        home.0.join(".claude/skills"),
        home.0.join(".claude/custom-skills"),
    )
    .unwrap();
    let mut map: serde_json::Value = serde_json::from_slice(&snapshot(&home)).unwrap();
    map["skills_dir"] = serde_json::json!("~/.claude/custom-skills");
    fs::write(
        home.member().join("facets.json"),
        serde_json::to_vec(&map).unwrap(),
    )
    .unwrap();
    let current = roles_in(&home.0, slug()).unwrap();
    let saved = save_roles_in(&home.0, save_request(&current)).unwrap();
    assert_eq!(saved.skills_dir.as_deref(), Some("~/.claude/custom-skills"));
    let mut request = save_request(&saved);
    request.skills_dir = None;
    let saved = save_roles_in(&home.0, request).unwrap();
    assert_eq!(saved.skills_dir.as_deref(), Some("~/.claude/custom-skills"));
    assert_eq!(saved.check.skills_folder, SkillsFolder::Checked);
}

#[test]
fn suggest_save_read_and_python_check_round_trip() {
    use std::process::Command;
    let home = Home::new();
    skills(&home);
    let before = snapshot(&home);
    let suggested = suggest_roles_in(&home.0, slug()).unwrap();
    assert_eq!(snapshot(&home), before, "suggestion must not write");
    assert!(suggested.check.passed, "{:?}", suggested.check);
    assert_eq!(
        suggested.skills_on_computer,
        ["grant-writing", "plain-words", "research-methods"]
    );
    let saved = save_roles_in(&home.0, save_request(&suggested)).unwrap();
    assert!(saved.check.passed);
    assert_eq!(
        saved.check.skills_folder,
        SkillsFolder::Checked,
        "save preserves the suggestion's skills folder"
    );
    assert_ne!(saved.version, suggested.version);
    assert_eq!(saved, roles_in(&home.0, slug()).unwrap());
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let output = Command::new("python3")
        .args(["-I"])
        .arg(repo.join("scripts/crew_decisions.py"))
        .arg("--member")
        .arg(home.member().join("member.json"))
        .args(["facet", "check"])
        .env("HOME", &home.0)
        .current_dir(&repo)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!(
            "facet check: clean, {} facets, {} categories, 3 skills\n",
            saved.roles.len(),
            saved.kinds.len()
        )
    );
}

#[test]
fn stale_version_and_invalid_labels_write_nothing() {
    let (home, saved) = setup();
    let before = snapshot(&home);
    let mut request = save_request(&saved);
    request.version = "none".into();
    assert_eq!(
        save_roles_in(&home.0, request).unwrap_err().message,
        "Pebble's roles changed since you opened them. Look again."
    );
    for label in [
        "bad\nlabel",
        "bad\u{7f}label",
        "bad\u{85}label",
        "bad\u{2028}label",
        "bad\u{2029}label",
        "",
        "                                         ",
        "A name that is much too long to fit in the forty character limit",
    ] {
        let mut request = save_request(&saved);
        request.roles[0].label = label.into();
        assert!(save_roles_in(&home.0, request).is_err(), "{label:?}");
        assert_eq!(snapshot(&home), before);
    }
}

#[test]
fn owned_and_shared_skills_cannot_disappear_even_without_scan() {
    let (home, saved) = setup();
    let mut config: serde_json::Value =
        serde_json::from_slice(&fs::read(home.member().join("member.json")).unwrap()).unwrap();
    config["compartments"] = serde_json::json!({"fenced": true});
    fs::write(
        home.member().join("private.json"),
        serde_json::to_vec(&serde_json::json!({"compartments": config["compartments"]})).unwrap(),
    )
    .unwrap();
    fs::remove_dir_all(home.0.join(".claude/skills")).unwrap();
    let current = roles_in(&home.0, slug()).unwrap();
    assert_eq!(current.check.skills_folder, SkillsFolder::NotChecked);
    assert_eq!(current.skills_on_computer.len(), 3);
    let mut request = save_request(&saved);
    for role in &mut request.roles {
        role.skills.retain(|s| s != "plain-words");
    }
    let before = snapshot(&home);
    assert_eq!(
        save_roles_in(&home.0, request).unwrap_err().message,
        "plain-words needs a role, or share it with every role."
    );
    assert_eq!(snapshot(&home), before);
    let mut request = save_request(&current);
    for role in &mut request.roles {
        role.skills.retain(|s| s != "plain-words");
    }
    request.shared.push(SharedSkill {
        skill: "plain-words".into(),
        reason: "All roles use plain words.".into(),
    });
    let shared = save_roles_in(&home.0, request).unwrap();
    let mut request = save_request(&shared);
    request.shared.clear();
    assert_eq!(
        save_roles_in(&home.0, request).unwrap_err().message,
        "plain-words needs a role, or share it with every role."
    );
}

#[test]
fn compartment_map_skips_skill_folder_and_never_opens_compartments() {
    use std::os::unix::fs::symlink;
    let (home, _) = setup();
    let mut map: serde_json::Value = serde_json::from_slice(&snapshot(&home)).unwrap();
    map["skills_dir"] = serde_json::json!("~/.claude/skills");
    fs::write(
        home.member().join("facets.json"),
        serde_json::to_vec(&map).unwrap(),
    )
    .unwrap();
    let saved = roles_in(&home.0, slug()).unwrap();
    fs::write(
        home.member().join("private.json"),
        r#"{"compartments":null}"#,
    )
    .unwrap();
    fs::remove_dir_all(home.0.join(".claude/skills")).unwrap();
    // An unreadable/non-directory skills path would fail discovery if it were attempted.
    fs::write(home.0.join(".claude/skills"), "not a folder").unwrap();
    symlink("does-not-exist", home.member().join("compartments")).unwrap();
    for result in [
        roles_in(&home.0, slug()).unwrap(),
        suggest_roles_in(&home.0, slug()).unwrap(),
        save_roles_in(&home.0, save_request(&saved)).unwrap(),
    ] {
        assert_eq!(result.check.skills_folder, SkillsFolder::NotChecked);
        assert!(result.check.passed);
        assert_eq!(
            result.skills_on_computer,
            ["grant-writing", "plain-words", "research-methods"]
        );
    }
}

#[test]
fn linked_decisions_are_refused_without_writes() {
    use std::os::unix::fs::symlink;
    let (home, saved) = setup();
    let path = home.member().join("decisions.md");
    let outside = home.0.join("protected-decisions.md");
    fs::rename(&path, &outside).unwrap();
    let before = fs::read(&outside).unwrap();
    let map_before = snapshot(&home);
    symlink(&outside, &path).unwrap();
    assert!(roles_in(&home.0, slug()).is_err());
    assert!(suggest_roles_in(&home.0, slug()).is_err());
    assert!(save_roles_in(&home.0, save_request(&saved)).is_err());
    assert_eq!(snapshot(&home), map_before);
    assert_eq!(fs::read(outside).unwrap(), before);
}

#[test]
fn linked_map_folder_and_taste_are_refused_without_writes() {
    use std::os::unix::fs::symlink;
    for target in ["facets.json", "facets", "facets/planner.md"] {
        let (home, saved) = setup();
        let before = snapshot(&home);
        let path = home.member().join(target);
        let outside = home.0.join("protected");
        if target == "facets.json" {
            fs::write(&outside, &before).unwrap();
            fs::remove_file(&path).unwrap();
        } else if target == "facets" {
            fs::remove_dir_all(&path).unwrap();
            fs::create_dir(&outside).unwrap();
        } else {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&outside, "untouched").unwrap();
            fs::remove_file(&path).unwrap();
        }
        symlink(&outside, &path).unwrap();
        assert!(roles_in(&home.0, slug()).is_err(), "{target}");
        let mut request = save_request(&saved);
        request.taste = Some(TasteInput {
            version: String::new(),
            id: "planner".into(),
            text: "changed".into(),
        });
        assert!(save_roles_in(&home.0, request).is_err(), "{target}");
        assert!(read_taste_in(&home.0, taste_request("planner")).is_err());
        assert!(
            show_taste_file_in(&home.0, taste_request("planner"), |_| panic!(
                "must not reveal a link"
            ))
            .is_err()
        );
        assert_eq!(snapshot(&home), before);
        if target == "facets" {
            assert!(fs::read_dir(&outside).unwrap().next().is_none());
        }
        if target == "facets/planner.md" {
            assert_eq!(fs::read_to_string(outside).unwrap(), "untouched");
        }
    }
}

#[test]
fn taste_is_private_bounded_and_remains_after_role_removal() {
    use std::os::unix::fs::PermissionsExt;
    let (home, saved) = setup();
    fs::remove_dir_all(home.member().join("facets")).unwrap();
    let mut request = save_request(&saved);
    request.taste = Some(TasteInput {
        version: String::new(),
        id: "planner".into(),
        text: "Prefer small steps.\n".into(),
    });
    let saved = save_roles_in(&home.0, request).unwrap();
    let taste = saved
        .roles
        .iter()
        .find(|r| r.id == "planner")
        .unwrap()
        .taste
        .as_ref()
        .unwrap();
    assert_eq!(taste.file, "facets/planner.md");
    assert_eq!(taste.bytes, 20);
    assert_eq!(taste.changed_on.len(), 10);
    assert_eq!(
        read_taste_in(&home.0, taste_request("planner"))
            .unwrap()
            .text,
        "Prefer small steps.\n"
    );
    show_taste_file_in(&home.0, taste_request("planner"), |path| {
        assert_eq!(
            path,
            home.member()
                .canonicalize()
                .unwrap()
                .join("facets/planner.md")
        );
        Ok(())
    })
    .unwrap();
    assert_eq!(
        fs::metadata(home.member().join("facets"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    for path in ["facets/planner.md", "facets.json"] {
        assert_eq!(
            fs::metadata(home.member().join(path))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
    let before = snapshot(&home);
    for text in ["\0".into(), "x".repeat(65537)] {
        let mut request = save_request(&saved);
        request.taste = Some(TasteInput {
            version: String::new(),
            id: "planner".into(),
            text,
        });
        assert!(save_roles_in(&home.0, request).is_err());
        assert_eq!(snapshot(&home), before);
        assert_eq!(
            read_taste_in(&home.0, taste_request("planner"))
                .unwrap()
                .text,
            "Prefer small steps.\n"
        );
    }
    let mut request = save_request(&saved);
    let at = request
        .roles
        .iter()
        .position(|r| r.id.as_deref() == Some("planner"))
        .unwrap();
    let removed = request.roles.remove(at);
    request.roles[0].kinds.extend(removed.kinds);
    request.roles[0].skills.extend(removed.skills);
    save_roles_in(&home.0, request).unwrap();
    assert_eq!(
        fs::read_to_string(home.member().join("facets/planner.md")).unwrap(),
        "Prefer small steps.\n"
    );
}

#[test]
fn kept_extras_and_generated_ids_survive_save() {
    let (home, _) = setup();
    let mut map: serde_json::Value = serde_json::from_slice(&snapshot(&home)).unwrap();
    map["future"] = serde_json::json!({"enabled": true});
    map["facets"]["planner"]["future"] = serde_json::json!([3, 2, 1]);
    fs::write(
        home.member().join("facets.json"),
        serde_json::to_vec(&map).unwrap(),
    )
    .unwrap();
    let current = roles_in(&home.0, slug()).unwrap();
    let mut request = save_request(&current);
    for label in ["  Fresh Writer  ", "Fresh Writer", "123", "💡"] {
        request.roles.push(RoleInput {
            id: None,
            label: label.into(),
            kinds: vec![],
            skills: vec![],
        });
    }
    let saved = save_roles_in(&home.0, request).unwrap();
    let ids = saved
        .roles
        .iter()
        .map(|r| r.id.as_str())
        .collect::<Vec<_>>();
    for id in ["fresh-writer", "fresh-writer-2", "role", "role-2"] {
        assert!(ids.contains(&id));
    }
    let map: serde_json::Value = serde_json::from_slice(&snapshot(&home)).unwrap();
    assert_eq!(map["future"], serde_json::json!({"enabled":true}));
    assert_eq!(
        map["facets"]["planner"]["future"],
        serde_json::json!([3, 2, 1])
    );
    assert_eq!(map["facets"]["fresh-writer"]["label"], "Fresh Writer");
}

#[test]
fn member_computer_and_busy_lock_refuse_changes() {
    use voice_save::record::{self, Role, SaveRecord};
    let (home, saved) = setup();
    let state = home.0.join(".claude/state/pebble");
    record::write_record(
        &state,
        &SaveRecord::Github {
            owner: "invented-owner".into(),
            name: "private-kit".into(),
            branch: "main".into(),
            role: Role::Member,
            builder: Some("Juniper".into()),
        },
    )
    .unwrap();
    let current = roles_in(&home.0, slug()).unwrap();
    assert!(!current.editable);
    let message = voice_save::text::member_computer("Pebble", Some("Juniper"));
    assert_eq!(current.not_editable.as_deref(), Some(message.as_str()));
    let before = snapshot(&home);
    assert_eq!(
        save_roles_in(&home.0, save_request(&saved))
            .unwrap_err()
            .message,
        message
    );
    assert_eq!(snapshot(&home), before);
    let _lock = voice_ingest::private::lock_state(&home.0, "pebble").unwrap();
    assert!(
        roles_in(&home.0, slug())
            .unwrap_err()
            .message
            .contains("already")
    );
}

#[test]
fn check_problems_are_plain_sentences_and_do_not_write_taste() {
    let (home, saved) = setup();
    let taste_before = fs::read(home.member().join("facets/planner.md")).unwrap();
    let mut request = save_request(&saved);
    let category = request.roles[0].kinds.remove(0);
    request.taste = Some(TasteInput {
        version: String::new(),
        id: "planner".into(),
        text: "must not write".into(),
    });
    let before = snapshot(&home);
    assert_eq!(
        save_roles_in(&home.0, request).unwrap_err().message,
        format!("{category} has no role.")
    );
    assert_eq!(snapshot(&home), before);
    assert_eq!(
        fs::read(home.member().join("facets/planner.md")).unwrap(),
        taste_before
    );
}

#[test]
fn configured_skills_folder_is_scanned_and_missing_folder_is_a_problem() {
    let (home, _) = setup();
    let mut map: serde_json::Value = serde_json::from_slice(&snapshot(&home)).unwrap();
    map["skills_dir"] = serde_json::json!("~/.claude/skills");
    fs::write(
        home.member().join("facets.json"),
        serde_json::to_vec(&map).unwrap(),
    )
    .unwrap();
    let current = roles_in(&home.0, slug()).unwrap();
    assert_eq!(current.check.skills_folder, SkillsFolder::Checked);
    assert!(current.check.passed);
    fs::create_dir(home.0.join(".claude/skills/new-skill")).unwrap();
    let current = roles_in(&home.0, slug()).unwrap();
    assert_eq!(
        current.check.problems,
        vec![RolesProblem::UnownedSkill {
            skill: "new-skill".into()
        }]
    );
    assert_eq!(
        save_roles_in(&home.0, save_request(&current))
            .unwrap_err()
            .message,
        "new-skill needs a role, or share it with every role."
    );
    fs::remove_dir_all(home.0.join(".claude/skills")).unwrap();
    let current = roles_in(&home.0, slug()).unwrap();
    assert!(!current.check.passed);
    let sentence = "The skills folder Pebble's roles name is missing. Make that folder again, or ask whoever set it up, then save.";
    assert_eq!(roles_check_text(&current), sentence);
    assert_eq!(
        save_roles_in(&home.0, save_request(&current))
            .unwrap_err()
            .message,
        sentence
    );
    assert!(matches!(
        current.check.problems.as_slice(),
        [RolesProblem::NoSkillsFolder { .. }]
    ));
}

#[test]
fn read_taste_refuses_bad_utf8_nul_large_files_and_unsafe_ids() {
    let (home, _) = setup();
    for bytes in [vec![0xff], vec![0], vec![b'x'; 65537]] {
        fs::write(home.member().join("facets/planner.md"), bytes).unwrap();
        assert!(read_taste_in(&home.0, taste_request("planner")).is_err());
    }
    for id in ["../member", "", "missing", "a/b", "a\0b"] {
        assert!(read_taste_in(&home.0, taste_request(id)).is_err());
        assert!(
            show_taste_file_in(&home.0, taste_request(id), |_| panic!("unsafe reveal")).is_err()
        );
    }
}

#[test]
fn linked_assistant_folder_is_resolved_once_and_missing_map_can_be_saved() {
    use std::os::unix::fs::symlink;
    let home = Home::new();
    skills(&home);
    let original = home.member();
    let relocated = home.0.join("relocated");
    fs::rename(&original, &relocated).unwrap();
    symlink(&relocated, &original).unwrap();
    fs::remove_file(original.join("facets.json")).unwrap();
    let suggested = suggest_roles_in(&home.0, slug()).unwrap();
    assert_eq!(suggested.version, "none");
    let saved = save_roles_in(&home.0, save_request(&suggested)).unwrap();
    assert!(saved.check.passed);
    assert!(relocated.join("facets.json").is_file());
}

#[test]
fn known_kinds_follow_codebook_then_sections_and_are_deduplicated() {
    let home = Home::new();
    fs::write(
        home.member().join("private.json"),
        r#"{"codebook":{"categories":["other","scope","other"]}}"#,
    )
    .unwrap();
    fs::write(home.member().join("decisions.md"), "# Decisions\n## By kind of question\n### scope\n### craft\n### craft\n## Later\n### ignored\n").unwrap();
    assert_eq!(
        roles_in(&home.0, slug()).unwrap().kinds,
        ["other", "scope", "craft"]
    );
}

#[test]
fn role_requests_reject_unknown_fields_and_problems_have_a_kind_tag() {
    assert!(
        serde_json::from_value::<TasteRequest>(
            serde_json::json!({"slug":"pebble","id":"planner","path":"elsewhere"})
        )
        .is_err()
    );
    assert!(
        serde_json::from_value::<RoleInput>(
            serde_json::json!({"id":null,"label":"Writer","kinds":[],"skills":[],"extra":true})
        )
        .is_err()
    );
    assert_eq!(
        serde_json::to_value(RolesProblem::UnownedCategory {
            category: "scope".into()
        })
        .unwrap(),
        serde_json::json!({"kind":"unownedCategory","category":"scope"})
    );
}

#[test]
fn suggestion_omits_a_non_directory_skills_path_without_writing() {
    let home = Home::new();
    fs::write(home.0.join(".claude/skills"), "not a folder").unwrap();
    let before = snapshot(&home);
    let result = suggest_roles_in(&home.0, slug()).unwrap();
    assert!(result.check.passed, "{:?}", result.check);
    assert_eq!(result.check.skills_folder, SkillsFolder::None);
    assert_eq!(snapshot(&home), before);
}

#[test]
fn taste_byte_count_is_a_json_number_in_generated_types() {
    use ts_rs::TS;
    assert!(
        Taste::decl(&ts_rs::Config::default()).contains("bytes: number"),
        "{}",
        Taste::decl(&ts_rs::Config::default())
    );
}

#[test]
fn suggestion_preserves_missing_owned_and_shared_skills() {
    let (home, _) = setup();
    let mut map: serde_json::Value = serde_json::from_slice(&snapshot(&home)).unwrap();
    map["facets"]["planner"]["skills"]
        .as_array_mut()
        .unwrap()
        .push("gone".into());
    map["exempt_skills"]["old"] = "Every role uses it.".into();
    fs::write(
        home.member().join("facets.json"),
        serde_json::to_vec(&map).unwrap(),
    )
    .unwrap();
    let suggested = suggest_roles_in(&home.0, slug()).unwrap();
    let saved = save_roles_in(&home.0, save_request(&suggested)).unwrap();
    assert!(
        saved
            .roles
            .iter()
            .any(|r| r.skills.iter().any(|s| s == "gone"))
    );
    assert_eq!(
        saved
            .shared
            .iter()
            .find(|s| s.skill == "old")
            .unwrap()
            .reason,
        "Every role uses it."
    );
}

#[test]
fn taste_versions_refuse_outside_edits_and_allow_unchanged_files() {
    use sha2::{Digest, Sha256};
    let (home, saved) = setup();
    let path = home.member().join("facets/planner.md");
    let loaded =
        serde_json::to_value(read_taste_in(&home.0, taste_request("planner")).unwrap()).unwrap();
    assert_eq!(
        loaded["version"],
        format!("{:x}", Sha256::digest(fs::read(&path).unwrap()))
    );
    let make_request = || {
        let mut request = save_request(&saved);
        request.roles[0].label = "Quill".into();
        request.taste = Some(serde_json::from_value(serde_json::json!({"id":"planner", "text":"New taste.", "version":loaded["version"]})).unwrap());
        request
    };
    let before = snapshot(&home);
    fs::write(&path, "Outside edit.").unwrap();
    assert_eq!(
        save_roles_in(&home.0, make_request()).unwrap_err().message,
        "Planner's taste notes changed since you opened them. Open them again, then save."
    );
    assert_eq!(snapshot(&home), before);
    assert_eq!(fs::read_to_string(&path).unwrap(), "Outside edit.");
    fs::write(&path, loaded["text"].as_str().unwrap()).unwrap();
    save_roles_in(&home.0, make_request()).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "New taste.");
}

#[test]
fn absent_taste_has_empty_version_and_refuses_a_file_created_since_read() {
    let (home, saved) = setup();
    let path = home.member().join("facets/planner.md");
    fs::remove_file(&path).unwrap();
    let loaded =
        serde_json::to_value(read_taste_in(&home.0, taste_request("planner")).unwrap()).unwrap();
    assert_eq!(loaded, serde_json::json!({"text":"", "version":""}));
    let mut request = save_request(&saved);
    request.taste = Some(
        serde_json::from_value(
            serde_json::json!({"id":"planner", "text":"New taste.", "version":""}),
        )
        .unwrap(),
    );
    fs::write(&path, "Outside creation.").unwrap();
    let before = snapshot(&home);
    assert!(
        save_roles_in(&home.0, request)
            .unwrap_err()
            .message
            .contains("taste notes changed")
    );
    assert_eq!(snapshot(&home), before);
    assert_eq!(fs::read_to_string(path).unwrap(), "Outside creation.");
}

#[test]
fn new_roles_skip_removed_ids_and_orphaned_taste_files() {
    let (home, _) = setup();
    let mut map: serde_json::Value = serde_json::from_slice(&snapshot(&home)).unwrap();
    map["facets"]["planner"]["weight"] = 3.into();
    fs::write(
        home.member().join("facets.json"),
        serde_json::to_vec(&map).unwrap(),
    )
    .unwrap();
    let current = roles_in(&home.0, slug()).unwrap();
    let old_taste = fs::read(home.member().join("facets/planner.md")).unwrap();
    let mut request = save_request(&current);
    let at = request
        .roles
        .iter()
        .position(|r| r.id.as_deref() == Some("planner"))
        .unwrap();
    let removed = request.roles.remove(at);
    request.roles.push(RoleInput {
        id: None,
        label: "Planner!".into(),
        kinds: removed.kinds,
        skills: removed.skills,
    });
    let saved = save_roles_in(&home.0, request).unwrap();
    let new_role = saved.roles.iter().find(|r| r.label == "Planner!").unwrap();
    assert_eq!(new_role.id, "planner-2");
    assert!(new_role.taste.is_none());
    let map: serde_json::Value = serde_json::from_slice(&snapshot(&home)).unwrap();
    assert!(map["facets"]["planner-2"].get("weight").is_none());
    assert_eq!(
        fs::read(home.member().join("facets/planner.md")).unwrap(),
        old_taste
    );
    fs::write(home.member().join("facets/planner-3.md"), "Orphaned taste.").unwrap();
    let mut request = save_request(&saved);
    request.roles.push(RoleInput {
        id: None,
        label: "Planner".into(),
        kinds: vec![],
        skills: vec![],
    });
    let saved = save_roles_in(&home.0, request).unwrap();
    assert_eq!(saved.roles.last().unwrap().id, "planner-4");
    assert!(saved.roles.last().unwrap().taste.is_none());
}

#[test]
fn a_role_id_longer_than_64_characters_is_refused_without_writes() {
    let (home, saved) = setup();
    let mut request = save_request(&saved);
    request.roles[0].id = Some("a".repeat(65));
    let before = snapshot(&home);
    let taste_before = fs::read(home.member().join("facets/planner.md")).unwrap();
    assert_eq!(
        save_roles_in(&home.0, request).unwrap_err().message,
        "A role's id can be at most 64 characters."
    );
    assert_eq!(snapshot(&home), before);
    assert_eq!(
        fs::read(home.member().join("facets/planner.md")).unwrap(),
        taste_before
    );
}

#[test]
fn missing_decisions_names_the_decisions_file() {
    let (home, _) = setup();
    fs::remove_file(home.member().join("decisions.md")).unwrap();
    let before = snapshot(&home);
    let error = roles_in(&home.0, slug()).unwrap_err().message;
    assert_eq!(
        error,
        "Voice couldn't read decisions.md. Make sure it is a plain UTF-8 file, then try again."
    );
    assert_eq!(snapshot(&home), before);
}

#[test]
fn a_current_70_character_id_stays_savable() {
    let (home, _) = setup();
    let id = "a".repeat(70);
    let mut map: serde_json::Value = serde_json::from_slice(&snapshot(&home)).unwrap();
    let planner = map["facets"]
        .as_object_mut()
        .unwrap()
        .remove("planner")
        .unwrap();
    map["facets"][&id] = planner;
    fs::write(
        home.member().join("facets.json"),
        serde_json::to_vec(&map).unwrap(),
    )
    .unwrap();
    let current = roles_in(&home.0, slug()).unwrap();
    let saved = save_roles_in(&home.0, save_request(&current)).unwrap();
    assert_eq!(saved.roles, current.roles);
    let after: serde_json::Value = serde_json::from_slice(&snapshot(&home)).unwrap();
    assert_eq!(after, map);
}

#[test]
fn new_roles_skip_a_link_at_a_candidate_taste() {
    use std::os::unix::fs::symlink;
    let (home, current) = setup();
    let target = home.member().join("facets/planner.md");
    let before = fs::read(&target).unwrap();
    symlink(&target, home.member().join("facets/planner-2.md")).unwrap();
    let mut request = save_request(&current);
    request.roles.push(RoleInput {
        id: None,
        label: "Planner".into(),
        kinds: vec![],
        skills: vec![],
    });
    let saved = save_roles_in(&home.0, request).unwrap();
    assert_eq!(saved.roles.last().unwrap().id, "planner-3");
    assert_eq!(fs::read(target).unwrap(), before);
    assert!(
        fs::symlink_metadata(home.member().join("facets/planner-2.md"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
}

#[test]
fn new_role_refuses_an_unsearchable_taste_folder_without_waiting_or_writing() {
    use std::{os::unix::fs::PermissionsExt, sync::mpsc, thread, time::Duration};
    let home = Home::new();
    fs::remove_file(home.member().join("facets.json")).unwrap();
    let current = roles_in(&home.0, slug()).unwrap();
    let folder = home.member().join("facets");
    let entries = fs::read_dir(&folder).unwrap().count();
    let mut request = save_request(&current);
    request.roles.push(RoleInput {
        id: None,
        label: "Writer".into(),
        kinds: current.kinds,
        skills: vec![],
    });
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o600)).unwrap();
    let path = home.0.clone();
    let (sender, receiver) = mpsc::channel();
    let worker = thread::spawn(move || {
        sender.send(save_roles_in(&path, request)).unwrap();
    });
    let result = receiver.recv_timeout(Duration::from_secs(2));
    // Restore search permission even when the old candidate loop times out.
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    worker.join().unwrap();
    let failure = result
        .expect("saving must return without waiting for folder permissions")
        .unwrap_err();
    assert_eq!(
        failure.message,
        "Voice couldn't read these roles. Make sure facets.json and the role taste files are plain files, and facets is a plain folder, then try again."
    );
    assert!(!home.member().join("facets.json").exists());
    assert_eq!(fs::read_dir(folder).unwrap().count(), entries);
}

#[test]
fn new_role_refuses_after_one_thousand_taken_candidates_without_writing() {
    let (home, current) = setup();
    for suffix in 1..=1000 {
        let id = if suffix == 1 {
            "writer".into()
        } else {
            format!("writer-{suffix}")
        };
        fs::write(
            home.member().join(format!("facets/{id}.md")),
            "Keep the evidence.",
        )
        .unwrap();
    }
    let before = snapshot(&home);
    let mut request = save_request(&current);
    request.roles.push(RoleInput {
        id: None,
        label: "Writer".into(),
        kinds: vec![],
        skills: vec![],
    });
    let failure = save_roles_in(&home.0, request).unwrap_err();
    assert_eq!(
        failure.message,
        "Voice couldn't read these roles. Make sure facets.json and the role taste files are plain files, and facets is a plain folder, then try again."
    );
    assert_eq!(snapshot(&home), before);
    assert!(!home.member().join("facets/writer-1001.md").exists());
}
