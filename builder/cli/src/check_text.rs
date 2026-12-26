//! Read one bounded text and print only fixed finding kinds.
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::ExitCode,
};
use voice_core::error::{Error, Result};

const MAX_BYTES: usize = 64 * 1024;
// Only a completed check with a personal list and no missed model check is clean.
const CLEAN: u8 = 0;
// Findings take precedence over missing lists and a model check that did not run.
const FOUND: u8 = 3;
// The rules passed, but the requested model check did not run.
const MODEL_NOT_RUN: u8 = 4;
// Voice's own checks passed, but the person's own list was absent.
const NO_LIST: u8 = 5;
const SETTINGS: &str =
    "The text was not checked because this assistant's settings could not be read or were invalid.";
const NO_PRIVATE_LIST: &str = "This assistant has no anonymizer list, so nothing from the person's own list was checked. Only Voice's built-in checks and the member's filters ran.";

pub fn run(member_dir: PathBuf, model_check: bool) -> Result<ExitCode> {
    // A slice panic can quote the input. Install this before reading any text.
    std::panic::set_hook(Box::new(|_| {
        let _ = writeln!(std::io::stderr().lock(), "voice: The text check crashed.");
    }));
    let mut bytes = Vec::new();
    std::io::stdin()
        .lock()
        .take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Invalid("The text could not be read from stdin.".into()))?;
    if bytes.len() > MAX_BYTES {
        return Err(Error::Invalid("The text must be at most 64 KiB.".into()));
    }
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| Error::Invalid("The text must be UTF-8.".into()))?;
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(Error::Invalid(
            "The text was not checked because it contains control characters other than a newline, carriage return or tab.".into(),
        ));
    }
    if voice_ingest::anonymize::scrub(text).trim().is_empty() {
        return Err(Error::Invalid(
            "The text must contain more than white space.".into(),
        ));
    }
    let home = super::home()?;
    let member_dir = super::expand_home(member_dir, &home);
    match std::fs::symlink_metadata(member_dir.join("private.json")) {
        Ok(metadata) if metadata.is_file() => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        _ => return Err(Error::Invalid(SETTINGS.into())),
    }
    let member =
        super::checked_member(&member_dir, &home).map_err(|_| Error::Invalid(SETTINGS.into()))?;
    let has_private_list = member.extra.contains_key("anonymizer");
    let checked = voice_api::check_text::run(&member, &home, text, model_check)
        .map_err(|_| Error::Invalid(SETTINGS.into()))?;
    if !has_private_list {
        eprintln!("{NO_PRIVATE_LIST}");
    }
    if let Some(note) = &checked.model_not_run {
        eprintln!("{note}");
    }
    let mut stdout = std::io::stdout().lock();
    for kind in &checked.found {
        writeln!(stdout, "{kind}").map_err(output_error)?;
    }
    stdout.flush().map_err(output_error)?;
    Ok(ExitCode::from(if !checked.found.is_empty() {
        FOUND
    } else if !has_private_list {
        NO_LIST
    } else if checked.model_not_run.is_some() {
        MODEL_NOT_RUN
    } else {
        CLEAN
    }))
}

fn output_error(source: std::io::Error) -> Error {
    Error::Io {
        path: "stdout".into(),
        source,
    }
}
