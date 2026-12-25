#![cfg(target_os = "macos")]

#[allow(dead_code)] // This test uses only the shared scratch folder.
mod common;
#[path = "../../test-support/pipe_window.rs"]
mod pipe_window;

use common::Scratch;
use std::{fs, os::unix::fs::PermissionsExt, process::Command};
use voice_save::git::Git;

#[test]
fn git_answers_while_a_child_started_beside_it_still_runs() {
    let scratch = Scratch::new("pipe-git-version");
    let stub = scratch.0.join("git");
    fs::write(&stub, "#!/bin/sh\nprintf 'git version 2.50.0\\n'\n").unwrap();
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).unwrap();
    pipe_window::beside_a_long_child(|| Git::at(stub).check_version()).unwrap();
}

#[test]
fn finding_a_repo_answers_while_a_child_started_beside_it_still_runs() {
    let scratch = Scratch::new("pipe-find-repo");
    let status = Command::new("git")
        .args(["init", "-q"])
        .arg(&scratch.0)
        .status()
        .unwrap();
    assert!(status.success());
    let found = pipe_window::beside_a_long_child(|| Git::system().find_repo(&scratch.0))
        .unwrap()
        .expect("the throwaway repository must be found");
    assert_eq!(found.root, scratch.0.canonicalize().unwrap());
    assert_eq!(
        found.git_dir,
        scratch.0.join(".git").canonicalize().unwrap()
    );
}
