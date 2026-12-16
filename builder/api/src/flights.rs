//! A bounded client for Flight's local companion. No Flight state files are opened.
use crate::dto::*;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    io::{Read, Write},
    os::{fd::AsRawFd, unix::net::UnixStream},
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};
use voice_core::error::{Error, Result};
const IO_WAIT: Duration = Duration::from_secs(5);
const READ_WAIT: Duration = Duration::from_secs(150);
const ANSWER_MAX: usize = 4 * 1024 * 1024;
pub mod text {
    pub const NOT_RUNNING: &str = "Flight isn't running on this computer.";
    pub const NO_ANSWER: &str = "Flight didn't answer. Try again in a moment.";
    pub const BUSY: &str = "Flight is busy. Try again in a moment.";
    pub const STOPPING: &str = "Flight is stopping. Try again once it has started again.";
    pub const OTHER_USER: &str = "Flight belongs to another user on this computer.";
    pub const NO_HELD: &str = "That result isn't held any more. Refresh to see what is.";
    pub const VERSION: &str =
        "This Voice and the Flight on this computer don't speak the same version. Update both.";
    pub const FAILED: &str =
        "Flight couldn't do that. Try again; if it fails again, please report it.";
    pub const NO_HOME: &str = "Voice can't find your home folder, so it can't reach Flight.";
}
fn failure(sentence: &str) -> Error {
    Error::Invalid(sentence.into())
}
fn no_answer() -> Error {
    failure(text::NO_ANSWER)
}
fn phrase(phrase: &str) -> Error {
    failure(match phrase {
        "the companion is not running" => text::NOT_RUNNING,
        "the companion did not answer" => text::NO_ANSWER,
        "busy" => text::BUSY,
        "the companion is stopping" => text::STOPPING,
        "refused: another user" => text::OTHER_USER,
        "no such held result" => text::NO_HELD,
        "not a request" | "unsupported version" | "request too long" => text::VERSION,
        _ => text::FAILED,
    })
}
fn socket_for_home(home: Option<OsString>) -> Result<PathBuf> {
    let home = home
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| failure(text::NO_HOME))?;
    Ok(home.join(".local/state/flight/flight.sock"))
}
fn socket() -> Result<PathBuf> {
    socket_for_home(std::env::var_os("HOME"))
}
fn validate(key: &HeldRequest) -> Result<()> {
    if key.room.is_empty()
        || key.room.len() > 256
        || key.room.chars().any(char::is_control)
        || key.seq == 0
        || key.seq > (1u64 << 53) - 1
    {
        return Err(failure(text::VERSION));
    }
    Ok(())
}
fn request(op: &str, key: Option<&HeldRequest>) -> Result<Value> {
    let mut value = json!({"v":1,"op":op});
    if op == "runs" {
        value["limit"] = json!(50);
    }
    if let Some(key) = key {
        validate(key)?;
        value["room"] = json!(key.room);
        value["seq"] = json!(key.seq);
    }
    Ok(value)
}
fn call(path: &Path, request: Value, deadline: Duration) -> Result<Value> {
    let mut bytes = serde_json::to_vec(&request).map_err(|_| no_answer())?;
    bytes.push(b'\n');
    if bytes.len() > 4096 {
        return Err(failure(text::VERSION));
    }
    let path = path.to_owned();
    let (send, receive) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .spawn(move || {
            let _ = send.send(UnixStream::connect(path));
        })
        .map_err(|_| no_answer())?;
    let stream = receive
        .recv_timeout(IO_WAIT)
        .map_err(|_| no_answer())?
        .map_err(|e| {
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
            ) {
                failure(text::NOT_RUNNING)
            } else {
                no_answer()
            }
        })?;
    exchange(stream, &bytes, deadline)
}
fn require_same_user(peer: libc::uid_t, current: libc::uid_t) -> Result<()> {
    if peer != current {
        return Err(failure(text::OTHER_USER));
    }
    Ok(())
}
fn check_peer(stream: &UnixStream, current: libc::uid_t) -> Result<()> {
    #[cfg(not(target_os = "linux"))]
    {
        let mut uid = 0;
        let mut gid = 0;
        // SAFETY: the stream owns a live socket; uid and gid are writable output pointers.
        if unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) } != 0 {
            return Err(failure(text::OTHER_USER));
        }
        require_same_user(uid, current)
    }
    #[cfg(target_os = "linux")]
    {
        // SAFETY: an all-zero ucred is a valid initial value for the output buffer.
        let mut credentials: libc::ucred = unsafe { std::mem::zeroed() };
        let mut size = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        // SAFETY: the stream owns a live socket; credentials and size are writable
        // output pointers sized for SO_PEERCRED.
        if unsafe {
            libc::getsockopt(
                stream.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                (&mut credentials as *mut libc::ucred).cast(),
                &mut size,
            )
        } != 0
            || size as usize != std::mem::size_of::<libc::ucred>()
        {
            return Err(failure(text::OTHER_USER));
        }
        require_same_user(credentials.uid, current)
    }
}
fn exchange(stream: UnixStream, bytes: &[u8], deadline: Duration) -> Result<Value> {
    // SAFETY: geteuid has no preconditions.
    exchange_as(stream, bytes, deadline, unsafe { libc::geteuid() })
}
fn exchange_as(
    mut stream: UnixStream,
    bytes: &[u8],
    deadline: Duration,
    current: libc::uid_t,
) -> Result<Value> {
    check_peer(&stream, current)?;
    if let Err(error) = stream.set_write_timeout(Some(IO_WAIT))
        && error.kind() != std::io::ErrorKind::InvalidInput
    {
        return Err(no_answer());
    }
    // A refusal can already be waiting when the peer closes our write side.
    let _ = stream.write_all(bytes);
    let line = read_line(&mut stream, deadline)?;
    let value: Value = serde_json::from_slice(&line).map_err(|_| no_answer())?;
    match value.get("ok").and_then(Value::as_bool) {
        Some(true) => Ok(value),
        Some(false) => Err(value
            .get("error")
            .and_then(Value::as_str)
            .map(phrase)
            .unwrap_or_else(no_answer)),
        None => Err(no_answer()),
    }
}
fn read_line(stream: &mut UnixStream, deadline: Duration) -> Result<Vec<u8>> {
    let start = Instant::now();
    let mut line = Vec::new();
    let mut buffer = [0; 8192];
    loop {
        let left = deadline
            .checked_sub(start.elapsed())
            .filter(|d| !d.is_zero())
            .ok_or_else(no_answer)?;
        if let Err(error) = stream.set_read_timeout(Some(left)) {
            // macOS rejects the timeout after peer close, even with buffered bytes to read.
            if error.kind() != std::io::ErrorKind::InvalidInput {
                return Err(no_answer());
            }
        }
        let count = buffer.len().min(ANSWER_MAX + 1 - line.len());
        let n = match stream.read(&mut buffer[..count]) {
            Ok(0) => return Err(no_answer()),
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(no_answer()),
        };
        if start.elapsed() >= deadline {
            return Err(no_answer());
        }
        let end = buffer[..n].iter().position(|b| *b == b'\n');
        line.extend_from_slice(&buffer[..end.map_or(n, |i| i + 1)]);
        if line.len() > ANSWER_MAX {
            return Err(no_answer());
        }
        if end.is_some() {
            return Ok(line);
        }
    }
}
fn decode<T: DeserializeOwned>(value: Value) -> Result<T> {
    serde_json::from_value(value).map_err(|_| no_answer())
}
// Flight enum values are strings; Serde's default also accepts tagged objects.
fn string_enum<'de, D, T>(deserializer: D) -> std::result::Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: DeserializeOwned,
{
    let word = String::deserialize(deserializer)?;
    serde_json::from_value(Value::String(word)).map_err(serde::de::Error::custom)
}
#[derive(Deserialize)]
struct StatusAnswer {
    #[serde(deserialize_with = "required_running")]
    running: Option<Running>,
    waiting: u32,
    held: u32,
    version: String,
}
fn required_running<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<Running>, D::Error> {
    Option::<Running>::deserialize(d)
}
#[derive(Deserialize)]
struct Running {
    room: String,
    seq: u64,
    flight: String,
}
#[derive(Deserialize)]
struct RunsAnswer {
    runs: Vec<Run>,
}
#[derive(Deserialize)]
struct Run {
    room: String,
    seq: u64,
    flight: String,
    started: u64,
    ended: Option<u64>,
    #[serde(deserialize_with = "string_enum")]
    status: RecordStatus,
    reason: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum RecordStatus {
    Started,
    Done,
    Refused,
    Failed,
}
impl RecordStatus {
    fn word(&self) -> &str {
        match self {
            Self::Started => "started",
            Self::Done => "done",
            Self::Refused => "refused",
            Self::Failed => "failed",
        }
    }
}
#[derive(Deserialize)]
struct HeldList {
    held: Vec<Held>,
}
#[derive(Deserialize)]
struct Held {
    room: String,
    seq: u64,
    flight: String,
    #[serde(deserialize_with = "string_enum")]
    action: Action,
    repo: String,
    pr: u64,
    held_at: u64,
    expires_at: u64,
    head_moved: bool,
    summary: String,
    comments: u32,
}
#[derive(Deserialize)]
enum Action {
    #[serde(rename = "pr.review")]
    Review,
    #[serde(rename = "pr.summarize")]
    Summarize,
    #[serde(rename = "ci.explain")]
    Explain,
}
impl Action {
    fn word(&self) -> &str {
        match self {
            Self::Review => "pr.review",
            Self::Summarize => "pr.summarize",
            Self::Explain => "ci.explain",
        }
    }
}
impl Held {
    fn dto(self) -> HeldSummary {
        HeldSummary {
            room: self.room,
            seq: self.seq,
            flight: self.flight,
            action: self.action.word().into(),
            repo: self.repo,
            pr: self.pr,
            held_at: self.held_at,
            expires_at: self.expires_at,
            head_moved: self.head_moved,
            summary: self.summary,
            comments: self.comments,
        }
    }
}
#[derive(Deserialize)]
struct ItemAnswer {
    item: Item,
    expires_at: u64,
}
#[derive(Deserialize)]
struct Item {
    room: String,
    seq: u64,
    flight: String,
    #[serde(deserialize_with = "string_enum")]
    action: Action,
    repo: String,
    pr: u64,
    held_at: u64,
    head_moved: bool,
    summary: String,
    review: Option<Review>,
}
#[derive(Deserialize)]
struct Review {
    body: String,
    comments: Vec<Comment>,
}
#[derive(Deserialize)]
struct Comment {
    path: String,
    line: u64,
    #[serde(deserialize_with = "string_enum")]
    side: Side,
    body: String,
}
#[derive(Deserialize)]
enum Side {
    #[serde(rename = "LEFT")]
    Left,
    #[serde(rename = "RIGHT")]
    Right,
}
#[derive(Deserialize)]
struct Approval {
    #[serde(deserialize_with = "string_enum")]
    outcome: Outcome,
    link: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Posted,
    Expired,
    Closed,
    HeadMoved,
}
#[derive(Deserialize)]
struct Decline {
    #[serde(deserialize_with = "string_enum")]
    outcome: DeclineOutcome,
}
#[derive(Deserialize)]
enum DeclineOutcome {
    #[serde(rename = "declined")]
    Declined,
}
pub fn flights_status() -> Result<FlightsStatus> {
    flights_status_in(&socket()?)
}
fn flights_status_in(path: &Path) -> Result<FlightsStatus> {
    let answer: StatusAnswer = decode(call(path, request("status", None)?, READ_WAIT)?)?;
    let running = answer.running.map(|r| RunningFlight {
        room: r.room,
        seq: r.seq,
        flight: r.flight,
    });
    Ok(FlightsStatus {
        running,
        waiting: answer.waiting,
        held: answer.held,
        version: answer.version,
    })
}
pub fn flights_runs() -> Result<Vec<FlightRun>> {
    flights_runs_in(&socket()?)
}
fn flights_runs_in(path: &Path) -> Result<Vec<FlightRun>> {
    let answer: RunsAnswer = decode(call(path, request("runs", None)?, READ_WAIT)?)?;
    Ok(answer
        .runs
        .into_iter()
        .map(|r| FlightRun {
            room: r.room,
            seq: r.seq,
            flight: r.flight,
            started: r.started,
            ended: r.ended,
            status: r.status.word().into(),
            reason: r.reason,
        })
        .collect())
}
pub fn flights_held() -> Result<Vec<HeldSummary>> {
    flights_held_in(&socket()?)
}
fn flights_held_in(path: &Path) -> Result<Vec<HeldSummary>> {
    let answer: HeldList = decode(call(path, request("held", None)?, READ_WAIT)?)?;
    Ok(answer.held.into_iter().map(Held::dto).collect())
}
pub fn flights_held_item(key: HeldRequest) -> Result<HeldDetail> {
    validate(&key)?;
    flights_held_item_in(&socket()?, key)
}
fn flights_held_item_in(path: &Path, key: HeldRequest) -> Result<HeldDetail> {
    let answer: ItemAnswer = decode(call(path, request("held", Some(&key))?, READ_WAIT)?)?;
    let i = answer.item;
    let (body, line_comments) = match i.review {
        None => (None, Vec::new()),
        Some(r) => (
            Some(r.body),
            r.comments
                .into_iter()
                .map(|c| FlightLineComment {
                    path: c.path,
                    line: c.line,
                    side: match c.side {
                        Side::Left => "LEFT",
                        Side::Right => "RIGHT",
                    }
                    .into(),
                    body: c.body,
                })
                .collect::<Vec<_>>(),
        ),
    };
    let comments = u32::try_from(line_comments.len()).map_err(|_| no_answer())?;
    Ok(HeldDetail {
        summary: HeldSummary {
            room: i.room,
            seq: i.seq,
            flight: i.flight,
            action: i.action.word().into(),
            repo: i.repo,
            pr: i.pr,
            held_at: i.held_at,
            expires_at: answer.expires_at,
            head_moved: i.head_moved,
            summary: i.summary,
            comments,
        },
        body,
        line_comments,
    })
}
pub fn flights_approve(key: HeldRequest) -> Result<Approved> {
    validate(&key)?;
    flights_approve_in(&socket()?, key)
}
fn flights_approve_in(path: &Path, key: HeldRequest) -> Result<Approved> {
    let a: Approval = decode(call(path, request("approve", Some(&key))?, READ_WAIT)?)?;
    Ok(Approved {
        outcome: a.outcome.into(),
        link: a.link,
    })
}
pub fn flights_decline(key: HeldRequest) -> Result<Declined> {
    validate(&key)?;
    flights_decline_in(&socket()?, key)
}
fn flights_decline_in(path: &Path, key: HeldRequest) -> Result<Declined> {
    let answer: Decline = decode(call(path, request("decline", Some(&key))?, READ_WAIT)?)?;
    match answer.outcome {
        DeclineOutcome::Declined => Ok(Declined {}),
    }
}
#[cfg(test)]
mod tests;

impl From<Outcome> for ApprovalOutcome {
    fn from(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Posted => Self::Posted,
            Outcome::Expired => Self::Expired,
            Outcome::Closed => Self::Closed,
            Outcome::HeadMoved => Self::HeadMoved,
        }
    }
}
