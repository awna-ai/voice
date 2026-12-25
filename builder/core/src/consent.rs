pub const VERSION: u32 = 4;

/// The private permission record, shared by the app and CLI so both reject damaged records.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub version: u32,
    pub agreed_on: String,
}

pub struct Section {
    pub heading: &'static str,
    pub lines: &'static [&'static str],
}
pub const TITLE: &str = "Before Voice reads anything";
pub const SECTIONS: &[Section] = &[
    Section {
        heading: "What it reads",
        lines: &[
            "The messages you typed to Claude Code on this computer, including your answers to its questions, each with a short piece of what Claude said just before it.",
            "Your claude.ai chats, only if you download them and add them yourself.",
        ],
    },
    Section {
        heading: "What stays on this computer",
        lines: &[
            "Your history, and everything Voice makes from it, stays in your Claude folder on this computer.",
            "It leaves out messages that look private, such as health, family, legal or money matters and account numbers. It can miss some.",
        ],
    },
    Section {
        heading: "What goes to Claude",
        lines: &[
            "To build your assistant, Voice sends parts of your history to Claude through your own Claude Code, signed in to your own Claude account. The terms of your Claude account apply, as they do to anything else you send through Claude Code.",
            "This uses your own Claude plan's usage, and a build can use a lot of it. Voice stops for the day when it reaches your daily limit or, signed in with a Claude subscription, when Claude Code says your plan is nearly used up. You can stop it at any time.",
            "Other apps on this computer can ask your assistant to answer in their panels. It does that only once you turn it on, and each answer uses your own Claude plan too, up to the number of turns a day you choose.",
        ],
    },
    Section {
        heading: "Nothing else",
        lines: &[
            "Voice sends nothing anywhere else. A copy goes to GitHub only if you choose that later.",
            "You can change your mind: Forget deletes the history it read and its working files. What it wrote into your assistant's folder stays there until you delete that folder.",
        ],
    },
];
/// SHA-1 (hex) of `plain_text()`. When changing the wording, bump VERSION and update this.
pub const WORDING_SHA1: &str = "79ae5f3b106c92af59f227a2851f19ab65a6e118";
pub fn plain_text() -> String {
    let mut text = format!("{TITLE}\n\n");
    for (index, section) in SECTIONS.iter().enumerate() {
        if index > 0 {
            text.push('\n');
        }
        text.push_str(section.heading);
        text.push('\n');
        for line in section.lines {
            text.push_str(line);
            text.push('\n');
        }
    }
    text
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn permission_names_other_apps_panels_and_requires_version_four() {
        let line = "Other apps on this computer can ask your assistant to answer in their panels. It does that only once you turn it on, and each answer uses your own Claude plan too, up to the number of turns a day you choose.";
        let section = SECTIONS
            .iter()
            .find(|section| section.heading == "What goes to Claude")
            .unwrap();
        assert_eq!(
            section.lines.last().copied(),
            Some(line),
            "permission must name other apps' panels as the last line of What goes to Claude"
        );
        assert_eq!(VERSION, 4, "changed panel permission must be version 4");
        assert!(plain_text().contains(line));
        assert_eq!(
            WORDING_SHA1, "79ae5f3b106c92af59f227a2851f19ab65a6e118",
            "the version-4 permission wording must have its pinned SHA-1"
        );
    }

    #[test]
    fn wording_matches_pinned_sha1_and_contains_every_line() {
        let text = plain_text();
        assert!(
            text.starts_with(&format!("{TITLE}\n\n")),
            "permission text must start with its title and a blank line"
        );
        assert!(text.ends_with('\n'));
        for section in SECTIONS {
            assert!(text.contains(section.heading));
            for line in section.lines {
                assert!(text.contains(line), "missing permission line: {line}");
            }
        }
        assert_eq!(
            sha1_smol::Sha1::from(text.as_bytes()).digest().to_string(),
            WORDING_SHA1,
            "permission wording changed without updating its version and SHA-1"
        );
    }
    #[test]
    fn wording_names_the_subscription_stop() {
        let text = plain_text();
        assert!(text.contains(
            "This uses your own Claude plan's usage, and a build can use a lot of it. Voice stops for the day when it reaches your daily limit or, signed in with a Claude subscription, when Claude Code says your plan is nearly used up. You can stop it at any time."
        ));
        assert!(!text.contains("when it reaches a daily limit, and you can stop"));
        assert_eq!(VERSION, 4);
    }
}
