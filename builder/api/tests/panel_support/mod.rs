//! Isolated invented assistants, a stand-in Radio and a Claude Code substitute shared by panel
//! boundary tests.
#![allow(dead_code, reason = "each test file uses its own part")]
#[path = "../../../test-support/radio_rooms.rs"]
mod radio_rooms;
#[path = "../../../test-support/radio_socket.rs"]
mod radio_socket;
use radio_socket::RadioSocket;
use serde_json::json;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};
use voice_api::{agree_consent_in, dto::*, new_assistant_in};
static NEXT: AtomicUsize = AtomicUsize::new(0);
pub struct Home {
    pub path: PathBuf,
    pub bin: PathBuf,
    /// None once the test stops Radio.
    pub radio: Option<RadioSocket>,
}
impl Home {
    pub fn new(consent: bool) -> Self {
        // Short: a socket's whole path has to fit in about 100 bytes.
        let path = Path::new("/tmp").join(format!(
            "vpb-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        let path = path.canonicalize().unwrap();
        for name in ["Pebble", "Quill"] {
            let assistant = new_assistant_in(
                &path,
                &path.join(".claude"),
                NewAssistantRequest {
                    name: name.into(),
                    pronouns: "she/her".into(),
                    principal: "Rowan Vale".into(),
                    principal_pronouns: "they/them".into(),
                },
            )
            .unwrap();
            fs::write(
                path.join(".claude/crew")
                    .join(&assistant.slug)
                    .join("decisions.md"),
                "Prefer a short, reversible trial.",
            )
            .unwrap();
            if consent {
                agree_consent_in(
                    &path,
                    SlugRequest {
                        slug: assistant.slug,
                    },
                )
                .unwrap();
            }
        }
        let bin = path.join("bin");
        fs::create_dir(&bin).unwrap();
        let python = Command::new("python3")
            .args(["-c", "import sys; print(sys.executable)"])
            .output()
            .unwrap();
        assert!(
            python.status.success(),
            "python3 is required for the Claude substitute"
        );
        let stub = bin.join("claude");
        fs::write(
            &stub,
            format!(
                "#!{} -I\n{}",
                String::from_utf8(python.stdout).unwrap().trim(),
                include_str!("claude.py")
            ),
        )
        .unwrap();
        fs::set_permissions(stub, fs::Permissions::from_mode(0o755)).unwrap();
        let radio = Some(RadioSocket::listen(&path));
        Self { path, bin, radio }
    }
    /// A panel closed before panels ran on Radio, whose dissent names its member under `key`.
    pub fn old_panel(&self, key: &str) -> String {
        let id = "dl-20261030T120000Z-abc123";
        let panels = self.path.join(".claude/voice/panels");
        let room = panels.join(id);
        for folder in [&self.path.join(".claude/voice"), &panels, &room] {
            fs::create_dir_all(folder).unwrap();
            fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let save = |file: &str, text: &str| {
            fs::write(room.join(file), text).unwrap();
            fs::set_permissions(room.join(file), fs::Permissions::from_mode(0o600)).unwrap();
        };
        let at = "2026-10-30T12:00:00Z";
        let mut state = radio_panels::DeliberationState::new(
            radio_panels::Kind::List,
            Some(1),
            vec!["pebble".into(), "quill".into()],
        )
        .unwrap();
        state.round_no = 1;
        let mut dissent = json!({"holdout": true, "objections": "Too slow for a first try."});
        dissent[key] = json!("quill");
        for (file, text) in [
            (
                "convene.json",
                json!({"question": "Which old trial?", "background": "", "kind": "list:1",
                    "seats": ["pebble", "quill"], "time_box": "deadlock", "created_at": at}),
            ),
            (
                "status.json",
                json!({"status": "closed", "round": 1, "outcome": "deadlock", "updated_at": at}),
            ),
            ("state.json", state.to_json()),
            (
                "result.json",
                json!({"id": id, "label": "", "outcome": "deadlock", "kind": "list:1",
                    "answer": null, "groups": [], "dissent": [dissent],
                    "trajectory": {"D": [0.5], "rounds": 1, "elapsed_s": 2.0, "usage": {}}}),
            ),
        ] {
            save(file, &text.to_string());
        }
        save("result.md", "They couldn't agree.\n");
        id.into()
    }
    /// Another Radio in the old one's place, which knows no members and no rooms.
    pub fn new_radio(&mut self) {
        self.radio = None;
        self.radio = Some(RadioSocket::listen(&self.path));
    }
    pub fn agree_notes(&self) -> PathBuf {
        let source = self.path.join(".claude/skills/notes/SKILL.md");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "Write short notes.\n").unwrap();
        voice_api::agree_skills_in(
            &self.path,
            SkillsRequest {
                slug: "pebble".into(),
                ids: vec!["claude:notes".into()],
            },
        )
        .unwrap();
        source
    }
    pub fn request(&self) -> ConvenePanelRequest {
        ConvenePanelRequest {
            question: "Which trial should we try?".into(),
            background: "Keep it easy to undo.".into(),
            kind: "list:1".into(),
            seats: vec!["pebble".into(), "quill".into()],
            time_box: Some("15m".into()),
        }
    }
}
impl Drop for Home {
    fn drop(&mut self) {
        self.radio = None;
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub const SKILLS_NOT_REFRESHED: &str = "Voice couldn't bring Pebble's copy of your skills up to date, so the panel goes on without it. To see why, run voice skills refresh in a terminal.";

pub fn running_as_root() -> bool {
    unsafe extern "C" {
        fn geteuid() -> u32;
    }
    // SAFETY: geteuid reads the effective user id and has no preconditions.
    unsafe { geteuid() == 0 }
}

pub struct UnreadablePlaceholders(PathBuf);
impl UnreadablePlaceholders {
    pub fn new(h: &Home) -> Self {
        voice_api::refresh_skills_in(
            &h.path,
            SlugRequest {
                slug: "pebble".into(),
            },
        )
        .unwrap();
        let path = h
            .path
            .join(".claude/state/pebble/anonymizer/placeholders.json");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        Self(path)
    }
}
impl Drop for UnreadablePlaceholders {
    fn drop(&mut self) {
        fs::set_permissions(&self.0, fs::Permissions::from_mode(0o600)).unwrap();
    }
}
