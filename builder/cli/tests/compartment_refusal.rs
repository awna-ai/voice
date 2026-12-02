use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};
use voice_core::crew::{Decisions, NewMember, new_member};

static NEXT: AtomicUsize = AtomicUsize::new(0);
const TEXT: &str = "Use the small patch.";

struct Fixture {
    home: PathBuf,
    member: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let home = std::env::temp_dir().join(format!(
            "pb-compartment-refusal-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&home).unwrap();
        let member = home.join("crew/wren");
        new_member(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../crew/_template"),
            &member,
            &NewMember {
                decisions: Decisions::Python,
                name: "Wren",
                pronouns: "she/her",
                principal: "Robin",
                principal_pronouns: "they/them",
                repo_shown: "~/ai",
                date: "2026-10-24",
            },
        )
        .unwrap();
        let folder = home.join(".claude/projects/projects-demo");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("session.jsonl"), format!(r#"{{"type":"user","timestamp":"2026-01-01","origin":{{"kind":"human"}},"message":{{"content":"{TEXT}"}}}}"#)).unwrap();
        Self { home, member }
    }

    fn command(&self, command: &str, args: &[&str]) -> Command {
        let mut process = Command::new(env!("CARGO_BIN_EXE_voice"));
        process
            .env_clear()
            .env("HOME", &self.home)
            .env("PATH", std::env::var_os("PATH").unwrap())
            .current_dir(&self.home)
            .arg(command)
            .arg(&self.member)
            .args(args);
        process
    }

    fn run(&self, command: &str, args: &[&str]) -> Output {
        self.command(command, args).output().unwrap()
    }

    fn seed(&self) {
        for (command, args) in [
            ("mine", &[][..]),
            ("merge", &["--in", "decisions-claude-code.jsonl"][..]),
        ] {
            let out = self.run(command, args);
            assert_eq!(
                out.status.code(),
                Some(0),
                "{command}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        assert!(
            self.home
                .join(".claude/state/wren/decisions.jsonl")
                .is_file()
        );
    }

    fn add_map(&self, value: Value) {
        let path = self.member.join("member.json");
        let mut member: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        member["compartments"] = value;
        fs::write(path, member.to_string()).unwrap();
    }

    fn snapshot(&self) -> Vec<(PathBuf, Vec<u8>)> {
        fn collect(root: &Path, folder: &Path, files: &mut Vec<(PathBuf, Vec<u8>)>) {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    collect(root, &path, files);
                } else {
                    files.push((
                        path.strip_prefix(root).unwrap().into(),
                        fs::read(path).unwrap(),
                    ));
                }
            }
        }
        let root = self.home.join(".claude/state");
        let mut files = Vec::new();
        if root.exists() {
            collect(&root, &root, &mut files);
        }
        files.sort();
        files
    }

    fn assert_refused(&self, out: &Output, command: &str) {
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert_eq!(
            out.stderr,
            format!(
                "voice: Wren keeps history by compartment, and voice {command} can't do that yet, so it stopped before \
                 reading your history. From your copy of Voice, run python3 scripts/crew_decisions.py --member {} \
                 {command} instead; add --help to see its options. After you add a fenced folder, run that script's merge again before voice build, because history merged earlier still holds records from that folder.\n",
                self.member.join("member.json").display(),
            )
            .as_bytes()
        );
        assert!(!String::from_utf8_lossy(&out.stderr).contains(TEXT));
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.home);
    }
}

#[test]
fn mine_refuses_a_map_in_member_json() {
    let f = Fixture::new();
    f.add_map(json!("compartments.json"));
    f.assert_refused(&f.run("mine", &[]), "mine");
    assert!(!f.home.join(".claude/state").exists());
}

#[test]
fn mine_refuses_a_map_in_private_json() {
    let f = Fixture::new();
    fs::write(
        f.member.join("private.json"),
        json!({"compartments": "compartments.json"}).to_string(),
    )
    .unwrap();
    f.assert_refused(&f.run("mine", &[]), "mine");
    assert!(!f.home.join(".claude/state").exists());
}

#[test]
fn mine_dry_run_refuses_a_map() {
    let f = Fixture::new();
    f.add_map(json!("compartments.json"));
    f.assert_refused(&f.run("mine", &["--dry-run"]), "mine");
}

#[test]
fn mine_refuses_a_map_whatever_its_value() {
    for value in [json!(null), json!({}), json!(1)] {
        let f = Fixture::new();
        f.add_map(value);
        f.assert_refused(&f.run("mine", &[]), "mine");
        assert!(!f.home.join(".claude/state").exists());
    }
}

#[test]
fn folders_refuses_a_map() {
    let f = Fixture::new();
    f.add_map(json!("compartments.json"));
    let out = f.run("folders", &[]);
    f.assert_refused(&out, "folders");
    assert!(!String::from_utf8_lossy(&out.stdout).contains("projects-demo"));
}

#[test]
fn merge_refuses_a_map() {
    let f = Fixture::new();
    f.seed();
    f.add_map(json!("compartments.json"));
    let before = f.snapshot();
    f.assert_refused(
        &f.run("merge", &["--in", "decisions-claude-code.jsonl"]),
        "merge",
    );
    assert_eq!(f.snapshot(), before);
}

#[test]
fn merge_refuses_a_map_before_the_state_folder_exists() {
    let f = Fixture::new();
    f.add_map(json!("compartments.json"));
    f.assert_refused(
        &f.run("merge", &["--in", "decisions-claude-code.jsonl"]),
        "merge",
    );
    assert!(!f.home.join(".claude/state").exists());
}

#[test]
fn similar_refuses_a_map() {
    let f = Fixture::new();
    f.seed();
    f.add_map(json!("compartments.json"));
    f.assert_refused(&f.run("similar", &["--query", "small patch"]), "similar");
}

#[test]
fn similar_refuses_a_map_before_the_corpus_is_read() {
    let f = Fixture::new();
    f.add_map(json!("compartments.json"));
    f.assert_refused(&f.run("similar", &["--query", "small patch"]), "similar");
    assert!(!f.home.join(".claude/state").exists());
}

#[test]
fn similar_stdin_refuses_a_map() {
    let f = Fixture::new();
    f.seed();
    f.add_map(json!("compartments.json"));
    let mut child = f
        .command("similar", &["--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"query": "small patch"}"#)
        .unwrap();
    f.assert_refused(&child.wait_with_output().unwrap(), "similar");
}

#[test]
fn chunk_refuses_a_map() {
    let f = Fixture::new();
    f.seed();
    f.add_map(json!("compartments.json"));
    let before = f.snapshot();
    f.assert_refused(
        &f.run(
            "chunk",
            &["--corpus", "decisions.jsonl", "--out-dir", "chunks"],
        ),
        "chunk",
    );
    assert_eq!(f.snapshot(), before);
}

#[test]
fn split_refuses_a_map() {
    let f = Fixture::new();
    f.seed();
    f.add_map(json!("compartments.json"));
    let before = f.snapshot();
    for dry_run in [false, true] {
        let mut args = vec![
            "--corpus",
            "decisions.jsonl",
            "--questions",
            "q.jsonl",
            "--answers",
            "a.jsonl",
        ];
        if dry_run {
            args.push("--dry-run");
        }
        f.assert_refused(&f.run("split", &args), "split");
        assert_eq!(f.snapshot(), before);
    }
}

#[test]
fn tally_refuses_a_map() {
    let f = Fixture::new();
    f.seed();
    f.add_map(json!("compartments.json"));
    let before = f.snapshot();
    f.assert_refused(
        &f.run(
            "tally",
            &["--corpus", "decisions.jsonl", "--labels", "labels.json"],
        ),
        "tally",
    );
    assert_eq!(f.snapshot(), before);
}

#[test]
fn distil_in_refuses_a_map() {
    let f = Fixture::new();
    f.seed();
    f.add_map(json!("compartments.json"));
    let before = f.snapshot();
    f.assert_refused(
        &f.run(
            "distil-in",
            &[
                "--corpus",
                "decisions.jsonl",
                "--labels",
                "labels.json",
                "--out-dir",
                "distil",
            ],
        ),
        "distil-in",
    );
    assert_eq!(f.snapshot(), before);
}

#[test]
fn stored_readers_refuse_a_map_before_the_state_folder_exists() {
    for (command, args) in [
        (
            "chunk",
            vec!["--corpus", "decisions.jsonl", "--out-dir", "chunks"],
        ),
        (
            "split",
            vec![
                "--corpus",
                "decisions.jsonl",
                "--questions",
                "q.jsonl",
                "--answers",
                "a.jsonl",
            ],
        ),
        (
            "tally",
            vec!["--corpus", "decisions.jsonl", "--labels", "labels.json"],
        ),
        (
            "distil-in",
            vec![
                "--corpus",
                "decisions.jsonl",
                "--labels",
                "labels.json",
                "--out-dir",
                "distil",
            ],
        ),
    ] {
        let f = Fixture::new();
        f.add_map(json!("compartments.json"));
        f.assert_refused(&f.run(command, &args), command);
        assert!(!f.home.join(".claude/state").exists(), "{command}");
    }
}

#[test]
fn without_a_map_the_commands_still_run() {
    let f = Fixture::new();
    f.seed();
    for (command, args) in [
        (
            "chunk",
            vec!["--corpus", "decisions.jsonl", "--out-dir", "chunks"],
        ),
        (
            "split",
            vec![
                "--corpus",
                "decisions.jsonl",
                "--questions",
                "q.jsonl",
                "--answers",
                "a.jsonl",
            ],
        ),
    ] {
        let out = f.run(command, &args);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{command}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let folders = f.run("folders", &[]);
    assert_eq!(folders.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&folders.stdout).contains("projects-demo"));
    assert_eq!(
        f.run("similar", &["--query", "small patch"]).status.code(),
        Some(0)
    );
}
