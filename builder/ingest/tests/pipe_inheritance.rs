#![cfg(target_os = "macos")]

mod common;
#[path = "../../test-support/pipe_window.rs"]
mod pipe_window;

use common::Scratch;
use std::{fs, path::PathBuf};
use voice_ingest::check::tracked_or_walked;

#[test]
fn listing_a_folder_answers_while_a_child_started_beside_it_still_runs() {
    let scratch = Scratch::new("pipe-folder");
    fs::write(scratch.0.join("one.md"), "One fictional note.\n").unwrap();
    let files = pipe_window::beside_a_long_child(|| tracked_or_walked(&scratch.0)).unwrap();
    assert_eq!(files, vec![PathBuf::from("one.md")]);
}
