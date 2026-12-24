include!("../src/command_names.rs");

use serde_json::Value;
use std::path::Path;
use voice_api::parity::PARITY;

fn source(name: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(name)).unwrap()
}

fn json(name: &str) -> Value {
    serde_json::from_str(&source(name)).unwrap()
}

#[test]
fn bundle_is_an_ad_hoc_signed_app_only() {
    let config = json("tauri.conf.json");
    assert_eq!(config["bundle"]["targets"], serde_json::json!(["app"]));
    assert_eq!(config["bundle"]["macOS"]["signingIdentity"], "-");
}

fn list_after(text: &str, marker: &str) -> Vec<String> {
    text.split_once(marker)
        .unwrap_or_else(|| panic!("missing {marker}"))
        .1
        .split_once(']')
        .unwrap()
        .0
        .split(',')
        .map(|entry| {
            entry
                .trim()
                .trim_matches('"')
                .trim_start_matches("commands::")
                .to_owned()
        })
        .filter(|entry| !entry.is_empty())
        .collect()
}

#[test]
fn lockdown_1_command_lists_agree_in_order() {
    let expected = COMMANDS;
    assert_eq!(
        expected,
        [
            "app_info",
            "list_assistants",
            "new_assistant",
            "find_existing",
            "bring_in_assistant",
            "show_assistant_folder",
            "consent_text",
            "agree_consent",
            "claude_check",
            "claude_sign_in",
            "claude_sign_in_cancel",
            "claude_save_key",
            "claude_sign_out",
            "save_options",
            "open_link",
            "github_sign_in_start",
            "github_sign_in_finish",
            "github_sign_in_cancel",
            "github_sign_out",
            "save_choose",
            "save_push",
            "saved_on_github",
            "open_saved",
            "take_newest",
            "radio_link_address",
            "radio_set_link_address",
            "radio_invite",
            "radio_join",
            "radio_name",
            "radio_send_history",
            "radio_take_deliveries",
            "radio_history_status",
            "radio_start",
            "radio_restart",
            "radio_person",
            "radio_call",
            "radio_show_log",
            "flights_status",
            "flights_runs",
            "flights_held",
            "flights_held_item",
            "flights_approve",
            "flights_decline",
            "claude_code_folders",
            "read_claude_code",
            "choose_claudeai_export",
            "claudeai_export_status",
            "list_claudeai_chats",
            "mark_claudeai_chats",
            "read_claudeai",
            "merge_histories",
            "claude_code_status",
            "turn_on",
            "turn_off",
            "claude_ai_files",
            "make_claude_ai_files",
            "show_claude_ai_files",
            "forget_preview",
            "forget",
            "build_assistant",
            "stop_build",
            "spend_today",
            "spending_limit",
            "set_spending_limit",
            "assistant_provider",
            "set_assistant_provider",
            "interview_status",
            "draft_interview",
            "save_interview_answers",
            "keep_interview_answers",
            "show_report",
            "review_status",
            "keep_answer",
            "draft_refresh",
            "answer_refresh",
            "waiting_change",
            "answer_waiting_change",
            "practice_round",
            "answer_practice_round",
            "apply_refresh",
            "convene_panel",
            "resume_panel",
            "stop_panel",
            "list_panels",
            "panel",
            "roles",
            "suggest_roles",
            "save_roles",
            "read_taste",
            "show_taste_file",
            "list_skills",
            "agree_skills",
            "withdraw_skills",
            "refresh_skills",
            "list_permissions",
            "give_permission",
            "turn_off_permission",
            "choose_calendar_export",
            "audit_log",
            "ask_assistant",
        ]
    );
    let capability = json("capabilities/default.json");
    let allowed: Vec<_> = capability["permissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap())
        .filter_map(|permission| permission.strip_prefix("allow-"))
        .map(|permission| permission.replace('-', "_"))
        .collect();
    assert_eq!(allowed, expected);
    assert_eq!(
        list_after(&source("src/main.rs"), "generate_handler!["),
        expected
    );
    assert_eq!(
        PARITY.iter().map(|row| row.app).collect::<Vec<_>>(),
        // Flight's companion and Radio's own `radio` command own these operations, and the
        // person's name is only for Radio's screen; they have no Voice CLI equivalent.
        expected
            .iter()
            .copied()
            .filter(|command| {
                ![
                    "flights_status",
                    "flights_runs",
                    "flights_held",
                    "flights_held_item",
                    "flights_approve",
                    "flights_decline",
                    "radio_person",
                    "radio_call",
                    "radio_show_log",
                ]
                .contains(command)
            })
            .collect::<Vec<_>>()
    );
}

#[test]
fn assistant_commands_run_off_the_main_thread() {
    let commands = source("src/commands.rs");
    for command in &COMMANDS[1..] {
        assert!(
            commands.contains(&format!("#[tauri::command(async)]\npub fn {command}(")),
            "{command} must run on the async runtime",
        );
    }
}

#[test]
fn lockdown_2_capability_grants_only_app_commands() {
    let capability = json("capabilities/default.json");
    assert_eq!(capability["identifier"], "default");
    assert_eq!(capability["windows"], serde_json::json!(["main"]));
    let expected: Vec<_> = COMMANDS
        .iter()
        .map(|command| format!("allow-{}", command.replace('_', "-")))
        .collect();
    assert_eq!(capability["permissions"], serde_json::json!(expected));
}

#[test]
fn lockdown_3_webview_has_no_extra_authority() {
    let main = source("src/main.rs");
    assert!(main.contains("is_allowed_navigation(url, tauri::is_dev())"));
    assert!(!main.contains("debug_assertions"));
    let config = json("tauri.conf.json");
    assert_eq!(config["app"]["withGlobalTauri"], false);
    let windows = config["app"]["windows"].as_array().unwrap();
    assert!(!windows.is_empty());
    for window in windows {
        assert_eq!(window["dragDropEnabled"], false);
    }
    assert!(config.get("plugins").is_none());
    let csp = config["app"]["security"]["csp"].as_str().unwrap();
    assert!(!csp.is_empty());
    for directive in csp.split(';').filter(|part| !part.trim().is_empty()) {
        let mut words = directive.split_whitespace();
        let name = words.next().unwrap();
        for origin in words {
            assert!(
                matches!(
                    origin,
                    "'self'" | "'none'" | "ipc:" | "http://ipc.localhost"
                ) || (origin == "'unsafe-inline'" && name == "style-src")
                    || (origin == "data:" && name == "img-src"),
                "disallowed {origin} in {name}"
            );
        }
    }
}

fn is_plugin_line(line: &str) -> bool {
    line.contains("tauri-plugin")
}

#[test]
fn plugin_keys_include_both_toml_quote_styles() {
    for line in [
        "tauri-plugin-fs",
        "\"tauri-plugin-fs\"",
        "'tauri-plugin-fs'",
        "[dependencies.tauri-plugin-fs]",
        "[dependencies.\"tauri-plugin-fs\"]",
        "[dependencies.'tauri-plugin-fs']",
        "foo = { package = \"tauri-plugin-fs\", version = \"2\" }",
    ] {
        assert!(is_plugin_line(line), "missed plugin line: {line}");
    }
    assert!(!is_plugin_line("tauri"));
    assert!(!is_plugin_line("[build-dependencies]"));
}

#[test]
fn lockdown_4_no_external_tauri_plugins() {
    // Check whole lines to catch renamed packages as well as dependency keys and tables.
    for line in source("Cargo.toml").lines() {
        assert!(!is_plugin_line(line), "{line}");
    }
}

#[test]
fn app_exit_stops_a_pending_claude_sign_in() {
    let main = source("src/main.rs");
    assert!(main.contains(".build(tauri::generate_context!())"));
    assert!(main.contains("tauri::RunEvent::Exit"));
    assert!(main.contains("voice_api::claude_sign_in_shutdown(Duration::from_secs(1))"));
}

#[test]
fn closing_the_window_hides_it_where_voice_keeps_running() {
    let main = source("src/main.rs");
    for call in [
        ".on_window_event(",
        "api.prevent_close()",
        "window.hide()",
        "voice_api::KEEPS_RUNNING_IN_BACKGROUND",
        "tauri::RunEvent::Reopen",
        "lifecycle::show_main_on_reopen(",
    ] {
        assert!(main.contains(call), "missing {call}");
    }
}

#[test]
fn background_start_keeps_the_window_hidden() {
    let config = json("tauri.conf.json");
    let main_window = config["app"]["windows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|window| window["label"] == "main")
        .unwrap();
    assert_eq!(main_window["visible"], false);
    let main = source("src/main.rs");
    for call in [
        "lifecycle::shows_window_at_launch(",
        ".activate_ignoring_other_apps(shows_window)",
    ] {
        assert!(main.contains(call), "missing {call}");
    }
    // An ordinary launch shows and focuses the window from setup; the Dock's Reopen arm alone isn't enough.
    let setup = main
        .split_once(".setup(")
        .expect("main.rs has a setup hook")
        .1
        .split_once(".invoke_handler(")
        .expect("setup comes before the command list")
        .0;
    for call in ["if shows_window", "window.show()", "set_focus()"] {
        assert!(setup.contains(call), "setup is missing {call}: {setup}");
    }
    for path in ["../api/src/services.rs", "src/lifecycle.rs"] {
        assert!(
            source(path).contains("\"--background\""),
            "missing argument in {path}"
        );
    }
    // `voice service start` passes the argument through open.
    assert!(source("../api/src/services.rs").contains(r#".args(["--args", BACKGROUND_ARG])"#));
}

fn setup_hook() -> String {
    let main = source("src/main.rs");
    let setup = main
        .split_once(".setup(")
        .expect("main.rs has a setup hook")
        .1;
    let hook = setup.split_once(".invoke_handler(");
    hook.expect("setup comes before the command list")
        .0
        .to_owned()
}

#[test]
fn app_start_installs_radio_once_off_the_window() {
    let main = source("src/main.rs");
    assert_eq!(main.matches("install_on_start").count(), 1);
    let setup = setup_hook();
    let call = "drop(voice_api::radio::install_on_start());";
    assert!(setup.contains(call), "{setup}");
}

#[test]
fn app_start_answers_other_apps_panels_whether_or_not_it_shows_a_window() {
    let setup = setup_hook();
    // Not inside the block that runs only when the window is shown.
    let call = "\n            voice_api::panels::watch::start_on_launch();";
    assert!(setup.contains(call), "{setup}");
}
