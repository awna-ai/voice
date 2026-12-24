//! Radio's own screen in Voice (the `radio-ui` package): the only requests its page may send to
//! Radio, and the buttons a page can't act on itself.
use super::{Radio, plain_phrase, text};
use crate::{
    assistants::{failure, home, list_assistants_in, opener_args},
    dto,
    pairing::radio_error,
};
use serde_json::{Map, Value, json};
use std::path::Path;

type Result<T> = std::result::Result<T, dto::Failure>;

/// The ops the screen sends and the only fields it sends with each: the table in `awna-ai/radio`'s
/// README, "A screen for your app", at the commit `builder/ui/package.json` pins. `networks` and
/// `network` are left out on purpose: with them the same ops reach rooms that other people's
/// computers are in.
const SCREEN_OPS: &[(&str, &[&str])] = &[
    ("about", &[]),
    ("list_rooms", &["limit", "after"]),
    ("read", &["room", "since", "limit"]),
    ("status", &["room"]),
    ("create_room", &["room", "title"]),
    ("post", &["room", "author", "body"]),
    ("deliberation_state", &["room"]),
    ("deliberation_result", &["room"]),
    ("computer_list", &[]),
    ("computer_accept", &["computer"]),
    ("computer_block", &["computer"]),
    ("computer_trust", &["computer"]),
    ("computer_remove", &["computer"]),
    ("code_create", &["ttl"]),
    ("code_revoke", &["id"]),
    ("deliveries", &["app", "after", "limit"]),
    ("log_read", &["after", "limit"]),
];

/// The person's name when their assistants don't settle one.
const PERSON: &str = "You";
/// Radio's longest member name, in bytes.
const NAME_MAX_BYTES: usize = 64;

/// Whether the screen may send this op with these fields.
fn listed(op: &str, fields: &Map<String, Value>) -> bool {
    SCREEN_OPS
        .iter()
        .find(|(have, _)| *have == op)
        .is_some_and(|(_, known)| fields.keys().all(|field| known.contains(&field.as_str())))
}

/// Whether Radio stores this name as it is: it turns these characters into spaces, trims, and
/// refuses an empty or longer name (`is_invisible` and `name` in its `radio-rooms`).
fn radio_keeps(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.len() <= NAME_MAX_BYTES
        && !name.chars().any(|c| {
            c.is_control()
                || matches!(c,
                    '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}'..='\u{1160}'
                    | '\u{17B4}'..='\u{17B5}' | '\u{180B}'..='\u{180F}'
                    | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
                    | '\u{2060}'..='\u{206F}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}'
                    | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFB}'
                    | '\u{1BCA0}'..='\u{1BCA3}' | '\u{1D173}'..='\u{1D17A}'
                    | '\u{E0000}'..='\u{E0FFF}')
        })
}

/// The name the person's posts carry: the one name every assistant on this computer learns from,
/// when Radio keeps it as it is.
pub fn person_in(home: &Path) -> Result<String> {
    let mut names = list_assistants_in(home)?
        .into_iter()
        .map(|assistant| assistant.principal);
    Ok(names
        .next()
        .filter(|name| names.all(|other| other == *name))
        .filter(|name| radio_keeps(name))
        .unwrap_or_else(|| PERSON.into()))
}

/// Sends one request of the screen and answers Radio's own answer, `ok: false` included. It fails
/// only when Radio isn't running, which the screen then says.
pub fn call_in(home: &Path, request: dto::RadioCallRequest) -> Result<dto::RadioAnswer> {
    call_on(&Radio::for_home(home), || person_in(home), request)
}

fn call_on(
    radio: &Radio,
    person: impl FnOnce() -> Result<String>,
    request: dto::RadioCallRequest,
) -> Result<Value> {
    if !listed(&request.op, &request.request) {
        return Ok(refused("not allowed"));
    }
    // The screen posts only as the person.
    if request.op == "post" {
        match person() {
            Ok(name) => {
                let author = json!({"kind": "human", "name": name});
                if request.request.get("author") != Some(&author) {
                    return Ok(refused("not allowed"));
                }
            }
            Err(unread) => return Ok(refused(&unread.message)),
        }
    }
    match radio_client::call_json(&radio.socket, &request.op, Value::Object(request.request)) {
        Ok(answer) => Ok(match answer.error.as_deref() {
            Some(phrase) if !answer.ok && !plain_phrase(phrase) => refused("no reason given"),
            _ => serde_json::to_value(answer).unwrap_or(Value::Null),
        }),
        Err(phrase) if phrase == radio_client::NOT_RUNNING => Err(failure(text::NOT_RUNNING)),
        // Radio may have done it: the screen reads `null` as an answer it can't read, and says to
        // look before sending again. A refusal would say that nothing happened.
        Err(phrase) if phrase == radio_client::NO_ANSWER => Ok(Value::Null),
        Err(phrase) => Ok(refused(&phrase)),
    }
}

fn refused(phrase: &str) -> Value {
    json!({"ok": false, "error": phrase})
}

pub fn show_log_in(home: &Path, open: impl FnOnce(&Path) -> std::io::Result<()>) -> Result<()> {
    let log = radio_client::socket_path(home).with_file_name("radio.log");
    if !std::fs::symlink_metadata(&log).is_ok_and(|meta| meta.is_file()) {
        return Err(failure(text::NO_LOG));
    }
    open(&log).map_err(|_| failure(text::LOG_NOT_SHOWN))
}

pub fn radio_person() -> Result<String> {
    person_in(&home(text::NO_HOME)?)
}

pub fn radio_call(request: dto::RadioCallRequest) -> Result<dto::RadioAnswer> {
    call_in(&home(text::NO_HOME)?, request)
}

pub fn radio_start() -> Result<()> {
    super::install(&home(text::NO_HOME)?)
        .map(drop)
        .map_err(radio_error)
}

pub fn radio_restart() -> Result<()> {
    super::restart(&home(text::NO_HOME)?)
        .map(drop)
        .map_err(radio_error)
}

pub fn radio_show_log() -> Result<()> {
    show_log_in(&home(text::NO_HOME)?, |log| {
        let (program, args) = opener_args(log);
        std::process::Command::new(program)
            .args(args)
            .status()
            .map(drop)
    })
}

#[cfg(test)]
mod tests;
