#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
mod commands;
mod lifecycle;
mod navigation;

use std::time::Duration;
use tauri::Manager;

fn main() {
    let shows_window = lifecycle::shows_window_at_launch(
        std::env::args_os(),
        voice_api::KEEPS_RUNNING_IN_BACKGROUND,
    );
    let builder = tauri::Builder::default()
        .plugin(
            tauri::plugin::Builder::<_, ()>::new("nav-guard")
                .on_navigation(|_, url| navigation::is_allowed_navigation(url, tauri::is_dev()))
                .build(),
        )
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && lifecycle::on_close_requested(
                    window.label(),
                    voice_api::KEEPS_RUNNING_IN_BACKGROUND,
                ) == lifecycle::CloseAction::Hide
            {
                api.prevent_close();
                if let Err(error) = window.hide() {
                    eprintln!("Voice couldn't hide its window: {error}");
                }
            }
        });
    #[cfg(target_os = "macos")]
    let builder = builder.activate_ignoring_other_apps(shows_window);
    let app = builder
        // Radio links this computer to your others; Voice works without it, so nothing waits on it.
        .setup(move |app| {
            if shows_window
                && let Some(window) = app.get_webview_window(lifecycle::MAIN_WINDOW)
                && let Err(error) = window.show().and_then(|()| window.set_focus())
            {
                eprintln!("Voice couldn't show its window: {error}");
            }
            drop(voice_api::radio::install_on_start());
            // Weekly learning runs while Voice runs; nothing waits on it.
            voice_api::weekly::start_on_launch();
            // Other apps can give your assistants a seat in a panel; they answer while Voice runs.
            voice_api::panels::watch::start_on_launch();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::list_assistants,
            commands::new_assistant,
            commands::find_existing,
            commands::bring_in_assistant,
            commands::show_assistant_folder,
            commands::consent_text,
            commands::agree_consent,
            commands::claude_check,
            commands::claude_sign_in,
            commands::claude_sign_in_cancel,
            commands::claude_save_key,
            commands::claude_sign_out,
            commands::save_options,
            commands::open_link,
            commands::github_sign_in_start,
            commands::github_sign_in_finish,
            commands::github_sign_in_cancel,
            commands::github_sign_out,
            commands::save_choose,
            commands::save_push,
            commands::saved_on_github,
            commands::open_saved,
            commands::take_newest,
            commands::radio_link_address,
            commands::radio_set_link_address,
            commands::radio_invite,
            commands::radio_join,
            commands::radio_name,
            commands::radio_send_history,
            commands::radio_take_deliveries,
            commands::radio_history_status,
            commands::radio_start,
            commands::radio_restart,
            commands::radio_person,
            commands::radio_call,
            commands::radio_show_log,
            commands::flights_status,
            commands::flights_runs,
            commands::flights_held,
            commands::flights_held_item,
            commands::flights_approve,
            commands::flights_decline,
            commands::claude_code_folders,
            commands::read_claude_code,
            commands::choose_claudeai_export,
            commands::claudeai_export_status,
            commands::list_claudeai_chats,
            commands::mark_claudeai_chats,
            commands::read_claudeai,
            commands::merge_histories,
            commands::claude_code_status,
            commands::turn_on,
            commands::turn_off,
            commands::claude_ai_files,
            commands::make_claude_ai_files,
            commands::show_claude_ai_files,
            commands::forget_preview,
            commands::forget,
            commands::build_assistant,
            commands::stop_build,
            commands::spend_today,
            commands::spending_limit,
            commands::set_spending_limit,
            commands::assistant_provider,
            commands::set_assistant_provider,
            commands::other_panels,
            commands::set_other_panels,
            commands::interview_status,
            commands::draft_interview,
            commands::save_interview_answers,
            commands::keep_interview_answers,
            commands::show_report,
            commands::review_status,
            commands::keep_answer,
            commands::draft_refresh,
            commands::answer_refresh,
            commands::waiting_change,
            commands::answer_waiting_change,
            commands::practice_round,
            commands::answer_practice_round,
            commands::apply_refresh,
            commands::convene_panel,
            commands::resume_panel,
            commands::stop_panel,
            commands::list_panels,
            commands::panel,
            commands::roles,
            commands::suggest_roles,
            commands::save_roles,
            commands::read_taste,
            commands::show_taste_file,
            commands::list_skills,
            commands::agree_skills,
            commands::withdraw_skills,
            commands::refresh_skills,
            commands::list_permissions,
            commands::give_permission,
            commands::turn_off_permission,
            commands::choose_calendar_export,
            commands::audit_log,
            commands::ask_assistant,
        ])
        .build(tauri::generate_context!());
    match app {
        // `_app` is read only on macOS, where the Dock can reopen the window.
        Ok(app) => app.run(|_app, event| match event {
            tauri::RunEvent::Exit => {
                voice_api::claude_sign_in_shutdown(Duration::from_secs(1));
            }
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen {
                has_visible_windows,
                ..
            } => {
                if lifecycle::show_main_on_reopen(has_visible_windows)
                    && let Some(window) = _app.get_webview_window(lifecycle::MAIN_WINDOW)
                    && let Err(error) = window
                        .unminimize()
                        .and_then(|()| window.show())
                        .and_then(|()| window.set_focus())
                {
                    eprintln!("Voice couldn't show its window: {error}");
                }
            }
            _ => {}
        }),
        Err(error) => {
            eprintln!("Voice couldn't start: {error}");
            std::process::exit(1);
        }
    }
}
