//! Panels through the app's public boundary, with invented assistants only.
mod panel_support;
use panel_support::Home;
use std::{fs, path::Path};
use voice_api::{dto::*, *};

#[test]
fn convene_streams_rounds_and_closes_through_claude_code() {
    let h = Home::new(true);
    let mut progress = Vec::new();
    let result = convene_panel_in(
        &Panels::new(),
        &h.path,
        Some(h.bin.as_os_str()),
        &[],
        h.request(),
        &|member| voice_api::panels::refresh_mirror_here(&h.path, member),
        &mut |p| progress.push(p),
    );
    assert!(result.is_ok(), "panel should close: {result:?}");
    let result = result.unwrap();
    assert_eq!(result.status, "closed");
    assert_eq!(result.outcome.as_deref(), Some("agreed"));
    assert!(result.id.starts_with("dl-"));
    assert!(!progress.is_empty(), "round progress was not delivered");
    assert!(
        progress
            .iter()
            .all(|p| p.id == result.id && p.round > 0 && !p.line.is_empty())
    );
    // Radio holds what was said, and Voice's folder no copy of it.
    let radio = h.radio.as_ref().unwrap();
    assert_eq!(
        radio.asked.lock().unwrap()[..3],
        ["hello", "register", "deliberation_convene"]
    );
    let mut rooms = radio.rooms.lock().unwrap();
    let said = &rooms.room(&result.id).unwrap().messages;
    assert!(said.iter().any(|post| post.body.contains("A short trial")));
    let folder = h.path.join(".claude/voice/panels").join(result.id);
    let mut files = 0;
    for file in fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        assert!(
            !fs::read_to_string(&path).unwrap().contains("A short trial"),
            "{path:?}"
        );
        files += 1;
    }
    assert!(files >= 3, "the panel's own files are missing");
}

#[test]
fn list_and_detail_return_the_closed_panels_dtos() {
    let h = Home::new(true);
    let ran = convene_panel_in(
        &Panels::new(),
        &h.path,
        Some(h.bin.as_os_str()),
        &[],
        h.request(),
        &|member| voice_api::panels::refresh_mirror_here(&h.path, member),
        &mut |_| {},
    );
    assert!(ran.is_ok(), "fixture panel should close: {ran:?}");
    let ran = ran.unwrap();
    let summaries = list_panels_in(&h.path);
    assert!(summaries.is_ok(), "listing should succeed: {summaries:?}");
    let summaries = summaries.unwrap();
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].id, ran.id);
    assert_eq!(summaries[0].question, "Which trial should we try?");
    assert_eq!(summaries[0].status, "closed");
    assert_eq!(summaries[0].outcome.as_deref(), Some("agreed"));
    assert!(summaries[0].round > 0 && !summaries[0].updated_at.is_empty());
    let detail = panel_in(&h.path, PanelIdRequest { id: ran.id.clone() });
    assert!(detail.is_ok(), "detail should be readable: {detail:?}");
    let detail = detail.unwrap();
    assert_eq!(detail.summary, summaries[0]);
    assert_eq!(detail.kind, "list:1");
    assert_eq!(detail.seats, ["pebble", "quill"]);
    assert_eq!(detail.time_box.as_deref(), Some("15m"));
    assert!(!detail.asked);
    assert!(!detail.rounds.is_empty());
    assert!(
        detail
            .rounds
            .iter()
            .all(|r| r.withheld.is_empty() && r.failed.is_empty())
    );
    assert!(detail.result.is_some(), "closed panel needs a result");
    let result = detail.result.unwrap();
    assert_eq!(result.outcome, "agreed");
    assert_eq!(result.answer_items, ["A short trial"]);
    assert!(result.answer_text.is_none());
    assert!(result.dissent.is_empty());
    assert!(!result.groups.is_empty());
    let (_, markdown) = h
        .radio
        .as_ref()
        .unwrap()
        .rooms
        .lock()
        .unwrap()
        .result(&ran.id)
        .unwrap();
    assert_eq!(result.markdown, markdown.trim_end());
    assert_eq!(
        list_panels_in(&h.path).unwrap(),
        std::slice::from_ref(&detail.summary)
    );
    let json = serde_json::to_value(detail.summary).unwrap();
    assert_eq!(json["readOnly"], false);
    assert!(json.get("updatedAt").is_some());
    assert!(json.get("updated_at").is_none());
}

#[test]
fn a_panel_from_before_radio_still_reads_with_radio_stopped() {
    // Panels closed before the protocol moved to radio-panels saved a member as `crewmate`.
    for key in ["member", "crewmate"] {
        let mut h = Home::new(true);
        h.radio = None;
        let id = h.old_panel(key);
        let detail = panel_in(&h.path, PanelIdRequest { id: id.clone() }).unwrap();
        let listed = list_panels_in(&h.path).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0], detail.summary);
        assert_eq!(detail.summary.question, "Which old trial?");
        assert!(detail.summary.read_only);
        let result = detail.result.unwrap();
        assert_eq!(result.markdown, "They couldn't agree.\n");
        assert_eq!(
            result.dissent,
            [PanelDissent {
                seat: "quill".into(),
                holdout: true,
                objections: "Too slow for a first try.".into(),
            }]
        );
        let request = ResumePanelRequest {
            id,
            steer: Some("Try a smaller trial.".into()),
            time_box: None,
        };
        assert_eq!(
            resume(&h, request).unwrap_err().message,
            voice_panel_runner::text::OLD_PANEL
        );
    }
}

fn resume(h: &Home, request: ResumePanelRequest) -> Result<PanelRan, Failure> {
    resume_panel_in(
        &Panels::new(),
        &h.path,
        Some(h.bin.as_os_str()),
        &[],
        request,
        &|_| true,
        &mut |_| {},
    )
}
fn convene(h: &Home) -> Result<PanelRan, Failure> {
    convene_panel_in(
        &Panels::new(),
        &h.path,
        Some(h.bin.as_os_str()),
        &[],
        h.request(),
        &|_| true,
        &mut |_| {},
    )
}

#[test]
fn a_panel_says_which_of_the_persons_posts_no_brief_held() {
    let h = Home::new(true);
    let id = convene(&h).unwrap().id;
    let detail = |id: &str| panel_in(&h.path, PanelIdRequest { id: id.into() }).unwrap();
    assert_eq!(detail(&id).left_out, None);
    let person = radio_client::Member {
        kind: "human".into(),
        name: "Robin".into(),
    };
    let mut rooms = h.radio.as_ref().unwrap().rooms.lock().unwrap();
    rooms
        .room(&id)
        .unwrap()
        .say(&person, "Look in ~/notes/plan.");
    drop(rooms);
    let mut progress = Vec::new();
    resume_panel_in(
        &Panels::new(),
        &h.path,
        Some(h.bin.as_os_str()),
        &[],
        ResumePanelRequest {
            id: id.clone(),
            steer: Some("Try a smaller trial.".into()),
            time_box: None,
        },
        &|_| true,
        &mut |p| progress.push(p),
    )
    .unwrap();
    let line = "1 of your posts in the room was left out of what the assistants read: it has a file or folder location.";
    let told: Vec<_> = progress.iter().filter(|p| p.line == line).collect();
    assert_eq!(told.len(), 1, "{progress:?}");
    assert_eq!((&told[0].id, told[0].round), (&id, progress[0].round));
    assert_eq!(detail(&id).left_out.as_deref(), Some(line));
    let json = serde_json::to_value(detail(&id)).unwrap();
    assert_eq!(json["leftOut"], line);
}

#[test]
fn a_panel_needs_radio_and_says_so_plainly() {
    let mut h = Home::new(true);
    let ran = convene(&h).unwrap();
    h.radio = None;
    let down = voice_panel_runner::text::RADIO_DOWN;
    assert_eq!(convene(&h).unwrap_err().message, down);
    assert_eq!(list_panels_in(&h.path).unwrap_err().message, down);
    let request = ResumePanelRequest {
        id: ran.id.clone(),
        steer: Some("Try a smaller trial.".into()),
        time_box: None,
    };
    assert_eq!(resume(&h, request).unwrap_err().message, down);
    assert_eq!(
        panel_in(&h.path, PanelIdRequest { id: ran.id })
            .unwrap_err()
            .message,
        down
    );
    // The one folder is the first panel's: the one that couldn't start made none.
    assert_eq!(
        fs::read_dir(h.path.join(".claude/voice/panels"))
            .unwrap()
            .count(),
        1
    );
}

#[test]
fn the_panel_screen_pins_the_sentences_it_acts_on() {
    let source = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/src/screens/panels/words.ts"),
    )
    .unwrap();
    // The screen shows the first sentence and a button; the rest is for the terminal.
    let (needed, _) = voice_panel_runner::text::RADIO_DOWN
        .split_once(" To start it")
        .unwrap();
    for (name, sentence) in [
        ("RADIO_NEEDED", needed),
        ("RADIO_DOWN", voice_panel_runner::text::RADIO_DOWN),
        ("OLD_PANEL", voice_panel_runner::text::OLD_PANEL),
    ] {
        assert!(
            source.contains(&format!("export const {name} = \"{sentence}\"\n")),
            "{name}"
        );
    }
    for kind in ["email", "path", "term", "private", "secret"] {
        let words = voice_panel_runner::text::finding(kind);
        assert!(
            source.contains(&format!("case '{kind}': return '{words}'\n")),
            "{kind}"
        );
    }
    let other = voice_panel_runner::text::finding("unknown");
    assert!(source.contains(&format!("default: return '{other}'\n")));
}

#[test]
fn a_shared_computers_radio_refuses_a_panel_and_says_why() {
    let h = Home::new(true);
    *h.radio.as_ref().unwrap().refuses.lock().unwrap() =
        Some(("register", "a shared computer has no members of its own"));
    let message = convene(&h).unwrap_err().message;
    assert!(
        message.contains("a shared computer has no members of its own"),
        "{message}"
    );
    assert!(!h.path.join(".claude/voice/panels").exists());
}

#[test]
fn forgetting_an_assistant_says_what_it_wrote_in_panels_stays_in_radio() {
    let h = Home::new(true);
    let forget = |slug: &str| {
        let request = SlugRequest { slug: slug.into() };
        let files = forget_preview_in(&h.path, request).unwrap().files;
        let request = ForgetRequest {
            slug: slug.into(),
            files,
        };
        forget_in(&h.path, request).unwrap().message
    };
    // A panel from before Radio left nothing there.
    h.old_panel("member");
    let stays = " What Pebble wrote in panels stays in Radio on this computer.";
    assert!(!forget("pebble").contains("Radio"));
    agree_consent_in(
        &h.path,
        SlugRequest {
            slug: "pebble".into(),
        },
    )
    .unwrap();
    convene(&h).unwrap();
    let said = forget("pebble");
    assert!(said.ends_with(stays), "{said}");
}

#[test]
fn a_panel_requires_each_assistants_permission_before_writing() {
    let h = Home::new(true);
    fs::remove_file(h.path.join(".claude/state/quill/consent.json")).unwrap();
    let mut progress = Vec::new();
    let result = convene_panel_in(
        &Panels::new(),
        &h.path,
        Some(h.bin.as_os_str()),
        &[],
        h.request(),
        &|member| voice_api::panels::refresh_mirror_here(&h.path, member),
        &mut |p| progress.push(p),
    );
    assert_eq!(
        result.err().map(|e| e.message).as_deref(),
        Some("Voice needs your permission before it reads anything. Give it in the first step.")
    );
    assert!(progress.is_empty());
    assert!(!h.path.join(".claude/voice/panels").exists());
    for slug in ["pebble", "quill"] {
        assert!(
            !h.path
                .join(".claude/state")
                .join(slug)
                .join("runs.jsonl")
                .exists()
        );
    }
}

#[test]
fn panel_requests_reject_unknown_fields_and_accept_camel_case() {
    let request: ConvenePanelRequest = serde_json::from_str(r#"{"question":"Which trial?","background":"","kind":"text","seats":["pebble","quill"],"timeBox":"15m"}"#).unwrap();
    assert_eq!(request.time_box.as_deref(), Some("15m"));
    for value in [
        serde_json::json!({"id":"dl-example","extra":true}),
        serde_json::json!({"id":"dl-example","steer":null,"timeBox":null,"extra":true}),
    ] {
        assert!(serde_json::from_value::<PanelIdRequest>(value.clone()).is_err());
        assert!(serde_json::from_value::<ResumePanelRequest>(value).is_err());
    }
    let mut value = serde_json::to_value(request).unwrap();
    value["extra"] = serde_json::json!(true);
    assert!(serde_json::from_value::<ConvenePanelRequest>(value).is_err());
}

fn convene_with_progress(h: &Home) -> (PanelRan, Vec<PanelProgress>) {
    let mut progress = Vec::new();
    let ran = convene_panel_in(
        &Panels::new(),
        &h.path,
        Some(h.bin.as_os_str()),
        &[],
        h.request(),
        &|member| voice_api::panels::refresh_mirror_here(&h.path, member),
        &mut |p| progress.push(p),
    )
    .unwrap();
    assert_eq!(ran.status, "closed");
    (ran, progress)
}
fn manifest(h: &Home) -> std::path::PathBuf {
    h.path.join(".claude/state/pebble/mirror/.manifest.json")
}
fn notes_hash(h: &Home) -> serde_json::Value {
    let value: serde_json::Value = serde_json::from_slice(&fs::read(manifest(h)).unwrap()).unwrap();
    value["skills"]["notes"]["SKILL.md"].clone()
}
fn refresh_notes(h: &Home) {
    refresh_skills_in(
        &h.path,
        SlugRequest {
            slug: "pebble".into(),
        },
    )
    .unwrap();
}

#[test]
fn convene_refreshes_agreed_skills_and_leaves_unused_mirror_absent() {
    let h = Home::new(true);
    h.agree_notes();
    assert!(!manifest(&h).parent().unwrap().exists());
    let (_, progress) = convene_with_progress(&h);
    assert!(
        manifest(&h).is_file(),
        "agreed skill needs a fresh manifest"
    );
    assert!(notes_hash(&h).as_str().is_some_and(|hash| hash.len() == 64));
    assert_eq!(
        fs::read_to_string(manifest(&h).parent().unwrap().join("notes/SKILL.md")).unwrap(),
        "Write short notes.\n"
    );
    assert!(!h.path.join(".claude/state/quill/mirror").exists());
    assert!(
        progress
            .iter()
            .all(|p| !p.line.starts_with("Voice couldn't bring"))
    );
}

#[test]
fn convene_updates_stale_skill_copy_and_hash() {
    let h = Home::new(true);
    let source = h.agree_notes();
    refresh_notes(&h);
    let before = notes_hash(&h);
    fs::write(source, "Write clear notes.\n").unwrap();
    convene_with_progress(&h);
    assert_ne!(notes_hash(&h), before);
    assert_eq!(
        fs::read_to_string(manifest(&h).parent().unwrap().join("notes/SKILL.md")).unwrap(),
        "Write clear notes.\n"
    );
}

#[test]
fn failed_skill_refresh_is_private_progress_before_first_round_and_panel_closes() {
    if panel_support::running_as_root() {
        return;
    }
    let h = Home::new(true);
    h.agree_notes();
    let _mode = panel_support::UnreadablePlaceholders::new(&h);
    let (_, progress) = convene_with_progress(&h);
    let failures: Vec<_> = progress
        .iter()
        .enumerate()
        .filter(|(_, p)| p.line == panel_support::SKILLS_NOT_REFRESHED)
        .collect();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].1.round, 1);
    assert!(
        failures[0].0
            < progress
                .iter()
                .position(|p| p.line == "Round 1 is starting.")
                .unwrap()
    );
    for p in progress {
        for private in ["notes", "placeholders", "~/"] {
            assert!(!p.line.contains(private), "{}", p.line);
        }
    }
    assert!(!manifest(&h).exists());
}

#[test]
fn resume_refreshes_stale_skill_copy() {
    let h = Home::new(true);
    let source = h.agree_notes();
    refresh_notes(&h);
    let (ran, _) = convene_with_progress(&h);
    let before = notes_hash(&h);
    fs::write(source, "Write clear notes.\n").unwrap();
    let resumed = resume_panel_in(
        &Panels::new(),
        &h.path,
        Some(h.bin.as_os_str()),
        &[],
        ResumePanelRequest {
            id: ran.id,
            steer: Some("Try a smaller trial.".into()),
            time_box: None,
        },
        &|member| voice_api::panels::refresh_mirror_here(&h.path, member),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(resumed.status, "closed");
    assert_ne!(notes_hash(&h), before);
}

#[test]
fn refused_resume_leaves_skill_manifest_unchanged() {
    let h = Home::new(true);
    let source = h.agree_notes();
    refresh_notes(&h);
    let (ran, _) = convene_with_progress(&h);
    let before = fs::read(manifest(&h)).unwrap();
    fs::write(source, "Write clear notes.\n").unwrap();
    let result = resume_panel_in(
        &Panels::new(),
        &h.path,
        Some(h.bin.as_os_str()),
        &[],
        ResumePanelRequest {
            id: ran.id,
            steer: None,
            time_box: None,
        },
        &|member| voice_api::panels::refresh_mirror_here(&h.path, member),
        &mut |_| {},
    );
    assert_eq!(
        result.unwrap_err().message,
        voice_panel_runner::text::NEED_STEER
    );
    assert_eq!(fs::read(manifest(&h)).unwrap(), before);
}

#[path = "../../test-support/model_server.rs"]
mod model_server;

#[test]
fn chosen_servers_run_each_panels_seat_without_claude() {
    let h = Home::new(true);
    fs::remove_file(h.bin.join("claude")).unwrap();
    let servers: Vec<_> = ["pebble", "quill"].into_iter().map(|seat| {
        model_server::set_provider(&h.path.join(".claude/crew").join(seat), Some("self-hosted"));
        model_server::FakeServer::new(&h.path, seat, move |request| {
            let system = request["messages"][0]["content"].as_str().unwrap();
            let name = if seat == "pebble" { "Pebble" } else { "Quill" };
            assert!(system.starts_with(&format!("You are {name},")), "{system}");
            let prompt = request["messages"][1]["content"].as_str().unwrap();
            let position = if prompt.starts_with("Round 1.") { "propose" } else { "agree" };
            serde_json::json!({"post":format!("Try a short trial.\n```deliberation\nposition: {position}\nitems: [\"A short trial\"]\nobjections: \"\"\n```")})
        })
    }).collect();
    let result = convene_panel_in(
        &Panels::new(),
        &h.path,
        Some(h.bin.as_os_str()),
        &[],
        h.request(),
        &|_| true,
        &mut |_| {},
    );
    assert!(
        result.is_ok(),
        "chosen servers should run the panel: {result:?}"
    );
    assert_eq!(result.unwrap().status, "closed");
    assert!(servers.iter().all(|server| server.calls() >= 1));
}

#[test]
fn chosen_panel_server_missing_names_its_seat() {
    let h = Home::new(true);
    fs::remove_file(h.bin.join("claude")).unwrap();
    for seat in ["pebble", "quill"] {
        model_server::set_provider(&h.path.join(".claude/crew").join(seat), Some("self-hosted"));
    }
    let result = convene_panel_in(
        &Panels::new(),
        &h.path,
        Some(h.bin.as_os_str()),
        &[],
        h.request(),
        &|_| true,
        &mut |_| {},
    );
    let message = result.unwrap_err().message;
    assert!(message.contains("pebble"), "missing seat: {message}");
    assert!(
        message.contains("This assistant is set to use a model server, but none is set up for it."),
        "{message}"
    );
}

#[test]
fn panel_refuses_a_member_with_another_slug_before_choosing_a_provider() {
    let h = Home::new(true);
    let file = h.path.join(".claude/crew/pebble/member.json");
    let mut member: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    member["slug"] = serde_json::json!("quill");
    fs::write(file, serde_json::to_vec(&member).unwrap()).unwrap();
    let result = voice_panel_runner::turns::ClaudeTurns::new(
        &h.path,
        Some(h.bin.as_os_str()),
        &[],
        &["pebble".into()],
    );
    assert_eq!(
        result.err().as_deref(),
        Some(
            voice_panel_runner::text::assistant_problem(
                "pebble",
                voice_panel_runner::text::BAD_SETTINGS,
            )
            .as_str()
        )
    );
    assert!(!voice_agent::claude::profile_folder(&h.path).exists());
}

#[test]
fn mixed_panel_routes_each_seat_to_its_chosen_provider() {
    let h = Home::new(true);
    model_server::set_provider(&h.path.join(".claude/crew/pebble"), Some("self-hosted"));
    model_server::set_provider(&h.path.join(".claude/crew/quill"), Some("claude-code"));
    let stub = h.bin.join("claude");
    let script = fs::read_to_string(&stub).unwrap().replace(
        "    prompt = sys.stdin.read()",
        "    from pathlib import Path\n    system = args[args.index('--system-prompt') + 1]\n    assert system.startswith('You are Quill,'), system\n    with Path(__file__).with_name('turns').open('a') as turns:\n        turns.write(system + '\\n')\n    prompt = sys.stdin.read()",
    );
    fs::write(&stub, script).unwrap();
    let server = model_server::FakeServer::new(&h.path, "pebble", |request| {
        let system = request["messages"][0]["content"].as_str().unwrap();
        assert!(system.starts_with("You are Pebble,"), "{system}");
        let prompt = request["messages"][1]["content"].as_str().unwrap();
        let position = if prompt.starts_with("Round 1.") {
            "propose"
        } else {
            "agree"
        };
        serde_json::json!({"post":format!("Try a short trial.\n```deliberation\nposition: {position}\nitems: [\"A short trial\"]\nobjections: \"\"\n```")})
    });
    let result = convene_panel_in(
        &Panels::new(),
        &h.path,
        Some(h.bin.as_os_str()),
        &[],
        h.request(),
        &|_| true,
        &mut |_| {},
    );
    assert!(result.is_ok(), "mixed panel should close: {result:?}");
    assert_eq!(result.unwrap().status, "closed");
    assert!(server.calls() >= 1);
    let turns = fs::read_to_string(h.bin.join("turns")).unwrap();
    assert!(turns.starts_with("You are Quill,"), "{turns}");
}
