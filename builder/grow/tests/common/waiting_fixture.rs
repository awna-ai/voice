#![allow(dead_code)]
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};
use voice_core::{
    crew::{Decisions, NewMember, new_member},
    member::Member,
};
use voice_grow::{diff, keep, record::*, store::Store, version::version};
use voice_ingest::{filters::Filters, private::write_private_at};
pub const NOW: &str = "2026-03-04T15:20:00Z";
pub const BASE: &str = "# Decisions\n\nKeep the first step small.\n";
static NEXT: AtomicUsize = AtomicUsize::new(0);
pub struct Fixture {
    pub home: PathBuf,
    pub dir: PathBuf,
    pub member: Member,
    pub proposal: Proposal,
}
impl Fixture {
    pub fn new() -> Self {
        let home = std::env::temp_dir().join(format!(
            "voice-waiting-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&home).unwrap();
        let home = home.canonicalize().unwrap();
        let dir = home.join("crew/wren");
        new_member(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../crew/_template"),
            &dir,
            &NewMember {
                decisions: Decisions::Python,
                name: "Wren",
                pronouns: "she/her",
                principal: "Robin",
                principal_pronouns: "they/them",
                repo_shown: "~/ai",
                date: "2026-03-04",
            },
        )
        .unwrap();
        let member: Member =
            serde_json::from_slice(&fs::read(dir.join("member.json")).unwrap()).unwrap();
        fs::write(dir.join("decisions.md"), BASE).unwrap();
        let store = Store::open(&home, &member).unwrap();
        keep::keep(&store, &member, &Filters::compile(&member.filters).unwrap(),
            &serde_json::to_vec(&json!({"kind":"instruction", "area":"scope", "situation":"Choose the next classroom activity.", "wanted":"Start with a quiet exercise before a group task."})).unwrap(), NOW).unwrap();
        let proposal = Proposal {
            schema: PROPOSAL_V1.into(),
            id: "prop-2026-03-04-001".into(),
            persona: member.slug.clone(),
            persona_kind: PersonaKind::Person,
            created: NOW.into(),
            base: version(BASE.as_bytes()),
            summary: "Start with a small exercise.".into(),
            changes: vec![Change {
                file: "decisions.md".into(),
                diff: diff::unified(
                    "decisions.md",
                    BASE,
                    &format!("{BASE}Try a quiet exercise.\n"),
                )
                .unwrap(),
                why: "Leave room to adjust.".into(),
            }],
            cases: store
                .cases()
                .unwrap()
                .iter()
                .map(|c| c.id.clone())
                .collect(),
        };
        store.save_proposal(&proposal).unwrap();
        Self {
            home,
            dir,
            member,
            proposal,
        }
    }
    pub fn store(&self) -> Store {
        Store::open(&self.home, &self.member).unwrap()
    }
    pub fn path(&self) -> PathBuf {
        self.home
            .join(".claude/state/wren/growth/waiting-change.json")
    }
    pub fn value(&self) -> Value {
        json!({"schema":"voice.waiting-change/v1", "change":self.proposal.id, "member":self.member.slug,
        "drafted":NOW, "summary":self.proposal.summary, "proposal":self.path().with_file_name(format!("{}.json", self.proposal.id)),
        "base":self.proposal.base, "answers":[], "closed":null})
    }
    pub fn write(&self, value: &Value) {
        write_private_at(
            &self.home,
            &self.member.slug,
            Some("growth"),
            "waiting-change.json",
            &serde_json::to_vec(value).unwrap(),
        )
        .unwrap();
    }
    pub fn answered(&self) -> Value {
        let mut value = self.value();
        value["answers"] = json!([{"answer":"approve", "via":"command", "at":NOW}]);
        value
    }
    pub fn read(&self) -> Value {
        serde_json::from_slice(&fs::read(self.path()).unwrap()).unwrap()
    }
    pub fn move_base(&self) {
        fs::write(
            self.dir.join("decisions.md"),
            format!("{BASE}A later decision.\n"),
        )
        .unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.home);
    }
}
