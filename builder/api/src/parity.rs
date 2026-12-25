/// Each app command and the `voice` commands that do the same thing.
pub struct Parity {
    pub app: &'static str,
    pub cli: &'static [&'static [&'static str]],
}
pub const PARITY: &[Parity] = &[
    Parity {
        app: "app_info",
        cli: &[&["--version"], &["agents"]],
    },
    Parity {
        app: "list_assistants",
        cli: &[&["assistants"]],
    },
    Parity {
        app: "new_assistant",
        cli: &[&["new"]],
    },
    Parity {
        app: "find_existing",
        cli: &[&["existing"]],
    },
    Parity {
        app: "bring_in_assistant",
        cli: &[&["new", "--bring-in"]],
    },
    Parity {
        app: "show_assistant_folder",
        cli: &[&["assistants"]],
    },
    Parity {
        app: "consent_text",
        cli: &[&["consent", "show"]],
    },
    Parity {
        app: "agree_consent",
        cli: &[&["consent", "agree"]],
    },
    Parity {
        app: "claude_check",
        cli: &[&["claude", "check"]],
    },
    Parity {
        app: "claude_sign_in",
        cli: &[&["claude", "sign-in"]],
    },
    Parity {
        app: "claude_sign_in_cancel",
        cli: &[&["claude", "sign-in"]],
    },
    Parity {
        app: "claude_save_key",
        cli: &[&["claude", "sign-in"]],
    },
    Parity {
        app: "claude_sign_out",
        cli: &[&["claude", "sign-out"]],
    },
    Parity {
        app: "save_options",
        cli: &[&["save", "options"]],
    },
    Parity {
        app: "open_link",
        cli: &[&["save", "options"], &["save", "sign-in"]],
    },
    Parity {
        app: "github_sign_in_start",
        cli: &[&["save", "sign-in"]],
    },
    Parity {
        app: "github_sign_in_finish",
        cli: &[&["save", "sign-in"]],
    },
    Parity {
        app: "github_sign_in_cancel",
        cli: &[&["save", "sign-in"]],
    },
    Parity {
        app: "github_sign_out",
        cli: &[&["save", "sign-out"]],
    },
    Parity {
        app: "save_choose",
        cli: &[&["save", "choose"]],
    },
    Parity {
        app: "save_push",
        cli: &[&["save", "push"]],
    },
    Parity {
        app: "saved_on_github",
        cli: &[&["open"]],
    },
    Parity {
        app: "open_saved",
        cli: &[&["open"]],
    },
    Parity {
        app: "take_newest",
        cli: &[&["open", "--update"]],
    },
    Parity {
        app: "radio_link_address",
        cli: &[&["radio", "address"]],
    },
    Parity {
        app: "radio_set_link_address",
        cli: &[&["radio", "address"]],
    },
    Parity {
        app: "radio_invite",
        cli: &[&["radio", "invite"]],
    },
    Parity {
        app: "radio_join",
        cli: &[&["radio", "join"]],
    },
    Parity {
        app: "radio_name",
        cli: &[&["radio", "name"]],
    },
    Parity {
        app: "radio_send_history",
        cli: &[&["radio", "send"]],
    },
    Parity {
        app: "radio_take_deliveries",
        cli: &[&["radio", "take"]],
    },
    Parity {
        app: "radio_history_status",
        cli: &[&["radio", "history"]],
    },
    Parity {
        app: "radio_start",
        cli: &[&["radio", "install"]],
    },
    Parity {
        app: "radio_restart",
        cli: &[&["radio", "restart"]],
    },
    Parity {
        app: "claude_code_folders",
        cli: &[&["folders"]],
    },
    Parity {
        app: "read_claude_code",
        cli: &[&["mine"]],
    },
    Parity {
        app: "choose_claudeai_export",
        cli: &[&["claudeai", "inspect"]],
    },
    Parity {
        app: "claudeai_export_status",
        cli: &[&["claudeai", "inspect"]],
    },
    Parity {
        app: "list_claudeai_chats",
        cli: &[&["claudeai", "titles"]],
    },
    Parity {
        app: "mark_claudeai_chats",
        cli: &[&["claudeai", "mark"]],
    },
    Parity {
        app: "read_claudeai",
        cli: &[&["claudeai", "mine"]],
    },
    Parity {
        app: "merge_histories",
        cli: &[&["merge"]],
    },
    Parity {
        app: "claude_code_status",
        cli: &[&["status"]],
    },
    Parity {
        app: "turn_on",
        cli: &[&["on"], &["on", "--replace-old"]],
    },
    Parity {
        app: "turn_off",
        cli: &[&["off"]],
    },
    Parity {
        app: "claude_ai_files",
        cli: &[&["pack"]],
    },
    Parity {
        app: "make_claude_ai_files",
        cli: &[&["pack"]],
    },
    Parity {
        app: "show_claude_ai_files",
        cli: &[&["pack"]],
    },
    Parity {
        app: "forget_preview",
        cli: &[&["forget"]],
    },
    Parity {
        app: "forget",
        cli: &[&["forget"]],
    },
    Parity {
        app: "build_assistant",
        cli: &[&["build"]],
    },
    Parity {
        app: "stop_build",
        cli: &[&["build"]],
    },
    Parity {
        app: "spend_today",
        cli: &[&["spend"]],
    },
    Parity {
        app: "spending_limit",
        cli: &[&["limit", "show"]],
    },
    Parity {
        app: "set_spending_limit",
        cli: &[&["limit", "set"]],
    },
    Parity {
        app: "assistant_provider",
        cli: &[&["provider", "show"]],
    },
    Parity {
        app: "set_assistant_provider",
        cli: &[&["provider", "set"]],
    },
    Parity {
        app: "other_panels",
        cli: &[&["other-panels", "show"]],
    },
    Parity {
        app: "set_other_panels",
        cli: &[&["other-panels", "set"]],
    },
    Parity {
        app: "interview_status",
        cli: &[&["interview", "draft"]],
    },
    Parity {
        app: "draft_interview",
        cli: &[&["interview", "draft"]],
    },
    Parity {
        app: "save_interview_answers",
        cli: &[&["interview", "answer"]],
    },
    Parity {
        app: "keep_interview_answers",
        cli: &[&["interview", "answer"]],
    },
    Parity {
        app: "show_report",
        cli: &[&["report"]],
    },
    Parity {
        app: "review_status",
        cli: &[&["cases"], &["refresh", "show"]],
    },
    Parity {
        app: "keep_answer",
        cli: &[&["keep"]],
    },
    Parity {
        app: "draft_refresh",
        cli: &[&["refresh", "propose"]],
    },
    Parity {
        app: "answer_refresh",
        cli: &[&["refresh", "approve"], &["refresh", "reject"]],
    },
    Parity {
        app: "waiting_change",
        cli: &[&["growth", "show"]],
    },
    Parity {
        app: "answer_waiting_change",
        cli: &[&["growth", "answer"]],
    },
    Parity {
        app: "practice_round",
        cli: &[&["growth", "show"]],
    },
    Parity {
        app: "answer_practice_round",
        cli: &[&["growth", "practice"]],
    },
    Parity {
        app: "apply_refresh",
        cli: &[&["refresh", "apply"]],
    },
    Parity {
        app: "convene_panel",
        cli: &[&["panel", "convene"]],
    },
    Parity {
        app: "resume_panel",
        cli: &[&["panel", "resume"]],
    },
    Parity {
        app: "stop_panel",
        cli: &[&["panel", "convene"], &["panel", "resume"]],
    },
    Parity {
        app: "list_panels",
        cli: &[&["panel", "list"]],
    },
    Parity {
        app: "panel",
        cli: &[&["panel", "status"]],
    },
    Parity {
        app: "roles",
        cli: &[&["roles", "list"]],
    },
    Parity {
        app: "suggest_roles",
        cli: &[&["roles", "suggest"]],
    },
    Parity {
        app: "save_roles",
        cli: &[&["roles", "save"]],
    },
    Parity {
        app: "read_taste",
        cli: &[&["roles", "taste"]],
    },
    Parity {
        app: "show_taste_file",
        cli: &[&["roles", "taste"]],
    },
    Parity {
        app: "list_skills",
        cli: &[&["skills", "list"]],
    },
    Parity {
        app: "agree_skills",
        cli: &[&["skills", "agree"]],
    },
    Parity {
        app: "withdraw_skills",
        cli: &[&["skills", "withdraw"]],
    },
    Parity {
        app: "refresh_skills",
        cli: &[&["skills", "refresh"]],
    },
    Parity {
        app: "list_permissions",
        cli: &[&["grants", "show"]],
    },
    Parity {
        app: "give_permission",
        cli: &[&["grants", "give"]],
    },
    Parity {
        app: "turn_off_permission",
        cli: &[&["grants", "revoke"]],
    },
    Parity {
        app: "choose_calendar_export",
        cli: &[&["calendar", "choose"]],
    },
    Parity {
        app: "audit_log",
        cli: &[&["audit", "show"]],
    },
    Parity {
        app: "ask_assistant",
        cli: &[&["ask"]],
    },
];

#[cfg(test)]
mod tests {
    use super::PARITY;

    #[test]
    fn radio_pairing_commands_have_cli_parity() {
        for (app, cli) in [
            ("radio_link_address", "address"),
            ("radio_set_link_address", "address"),
            ("radio_invite", "invite"),
            ("radio_join", "join"),
            ("radio_name", "name"),
            ("radio_send_history", "send"),
            ("radio_take_deliveries", "take"),
            ("radio_history_status", "history"),
            ("radio_start", "install"),
            ("radio_restart", "restart"),
        ] {
            let row = PARITY.iter().find(|row| row.app == app);
            assert!(row.is_some(), "{app} must have CLI parity");
            assert_eq!(row.unwrap().cli, &[&["radio", cli][..]]);
        }
    }
}
