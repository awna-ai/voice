//! Voice and its Radio: the copy Voice.app carries, its install, and the socket ops that link computers
//! and hold panels.
//! Radio's contract is `CONTRACT.md` in `awna-ai/radio` at the tag `Cargo.toml` pins.
pub use radio_client::{
    Computer, Deliberation, DeliberationResult, Delivery, Fleet, Member, Message, Room,
};
use radio_client::{PROTOCOL_MAJOR, PROTOCOL_MINOR, Request, Response};
use std::{
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use voice_core::error::{Error, Result};

pub mod screen;

/// Voice's app name in Radio.
pub const APP: &str = "voice";
/// Radio's longest member name, in characters.
const SEAT_NAME_MAX: usize = 64;
/// The most messages Voice reads from one room. A panel's turns are at most 1,200 (50 rounds of 24
/// seats); any process of the person's own can add posts beside them.
const ROOM_MESSAGES_MAX: usize = 5_000;
// Radio's install waits up to 120 s for another install's lock; leave it room to finish.
const INSTALL_WAIT: Duration = Duration::from_secs(180);
const PHRASE_MAX: usize = 200;
/// The ops Voice uses, to link computers and to hold panels; `hello` refuses a Radio that lacks one.
const USED_OPS: &[&str] = &[
    "hello",
    "register",
    "fleet_init",
    "code_create",
    "join",
    "resign",
    "link_address_add",
    "link_address_list",
    "link_address_remove",
    "computer_list",
    "send",
    "delivery_folder_set",
    "deliveries",
    "list_rooms",
    "read",
    "deliberation_convene",
    "deliberation_turn",
    "deliberation_step",
    "deliberation_time_box",
    "deliberation_state",
    "deliberation_result",
];

pub mod text {
    pub const CANT_FIND_BUILDER: &str = "Voice can't tell which of your computers builds this assistant. Link this computer again with a new join code from that computer.";
    pub const NOT_REACHED_BUILDER: &str = "Voice couldn't reach the computer that builds this assistant. Check that both are on the VPN and Voice is open there. This computer sends it again next time.";
    pub const BUILDER_NOT_READY: &str = "The computer that builds this assistant isn't ready to take history yet. Make a join code there once, then try again.";
    pub const BUSY_BUILDER: &str =
        "The computer that builds this assistant is busy. Try again in a moment.";

    pub const NO_COPY: &str =
        "Voice can't find its copy of Radio. Install Voice again with install.sh, then try again.";
    pub const COPY_UNSAFE: &str = "Another user could change Voice's copy of Radio, so Voice won't run it. Install Voice again with install.sh, then try again.";
    pub const INSTALLED: &str = "Radio is installed and running.";
    pub const INSTALL_FAILED: &str = "Radio couldn't be installed on this computer. Try again; if it fails again, please report it.";
    pub const INSTALL_REFUSED: &str = "Radio refused to install for Voice. Another user may be able to change Voice where it is: move Voice to the Applications folder in your home folder, then try again.";
    pub const NO_SCREEN: &str = "Radio can only be installed while you're signed in at this computer's own screen. Sign in there, then try again.";
    pub const INSTALL_STOPPED: &str = "Radio stopped before it finished installing. Try again.";
    pub const INSTALL_TOO_LONG: &str =
        "Radio took too long to install, so Voice stopped it. Try again.";
    pub const NOT_RUNNING: &str = "Radio isn't running on this computer.";
    pub const RESTARTED: &str = "Radio restarted.";
    pub const RESTART_FAILED: &str = "Radio couldn't be restarted. Try again in a moment.";
    pub const NO_LOG: &str = "Radio hasn't written a log on this computer yet.";
    pub const LOG_NOT_SHOWN: &str = "Voice couldn't show Radio's log.";
    pub const NO_HOME: &str = "Voice can't find your home folder, so it can't reach Radio.";
    pub const NO_ANSWER: &str = "Radio didn't answer. Try again in a moment.";
    pub const REFUSED: &str = "Radio refused, without saying why.";
    pub const TOO_OLD: &str = "The Radio on this computer is older than this Voice. Run voice radio install to update it.";
    pub const NO_COMPUTERS: &str = "Linked computers: none yet.";
    pub const OTHER_MAJOR: &str =
        "The Radio on this computer speaks a version this Voice doesn't. Install the newest Voice.";
    pub const NOT_TEXT: &str = "Voice can't hand Radio a file whose path isn't plain text.";
    pub const NOT_AN_ADDRESS: &str =
        "That isn't a VPN address. Type the numbers only, like 10.0.0.5, with no port.";
    pub const NEEDS_ADDRESS: &str =
        "Add this computer's VPN address first, so your other computers can find it.";
    pub const NOT_A_NAME: &str = "Give this computer a name of 1 to 64 characters, such as Work laptop, without symbols like @, #, $ or brackets.";
    pub const NOT_A_CODE: &str = "That isn't a join code. Copy the whole code from the computer that builds your assistant, then try again.";
    pub const CODE_REFUSED: &str = "The other computer turned that code down. It may be used or out of date: make a new one there, then try again.";
    pub const NOT_REACHED: &str = "Voice couldn't reach the other computer. Check that both are on the VPN and Voice is open there, then try again.";
    pub const CODE_NO_ADDRESS: &str = "That code doesn't say where the other computer is. Add its VPN address there, make a new code, then try again.";
    pub const ALREADY_LINKED: &str = "This computer is already linked to your other computers.";
    pub const NOT_LINKED: &str = "This computer isn't linked to your other computers yet. Join them first, or make a join code here.";
    pub const ROOM_TOO_LONG: &str = "This panel holds more messages than Voice can read.";
    pub fn recovery(path: &str) -> String {
        format!(
            "Radio saved a recovery key for your computers in {path}. Move it into your password manager, then delete that file."
        )
    }
}

/// The copy of Radio beside the `voice` command: in Voice.app on a Mac (PB8.9c1 puts it there), in
/// `/usr/lib/voice/` on Linux (the `.deb`, plan VL, VL3.3). A release build
/// refuses a Voice that isn't in a place that lasts, as turning an assistant on does.
pub fn shipped_radio(home: &Path) -> Result<PathBuf> {
    radio_beside(&voice_core::cli_command::shipped_lasting_cli(home)?)
}

fn radio_beside(voice: &Path) -> Result<PathBuf> {
    let radio = voice.with_file_name("radio");
    copy_to_run(&radio)?;
    Ok(radio)
}

// A link or a folder in a copy's place is a damaged copy. A copy another user could change is
// refused as Radio refuses such a handler: owned by someone else, or writable by group or others.
fn copy_to_run(path: &Path) -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_file() => meta,
        _ => return Err(Error::Invalid(text::NO_COPY.into())),
    };
    // SAFETY: geteuid takes no arguments and cannot fail.
    let euid = unsafe { libc::geteuid() };
    if (meta.uid() != euid && meta.uid() != 0) || meta.mode() & 0o022 != 0 {
        return Err(Error::Invalid(text::COPY_UNSAFE.into()));
    }
    Ok(())
}

/// Installs or upgrades Radio for Voice, or adds Voice as a client of a newer Radio already there.
/// The handler is Voice's own `voice` command, which Radio records as the only program it runs for
/// Voice, so both come from a place that lasts.
pub fn install(home: &Path) -> Result<&'static str> {
    let voice = voice_core::cli_command::shipped_lasting_cli(home)?;
    install_within(&radio_beside(&voice)?, &voice, INSTALL_WAIT)
}

/// The install Voice runs once each time it starts, on a thread of its own so the window never waits
/// on it: a Voice upgraded by drag and drop upgrades its Radio too, and a same-or-newer Radio makes it
/// a quick check while Radio answers. Voice works without Radio, so the app drops the handle and its
/// result. A development build installs nothing on start: its `voice` lives in a build folder.
pub fn install_on_start() -> std::thread::JoinHandle<Result<&'static str>> {
    in_background(|| {
        if cfg!(debug_assertions) {
            return Err(Error::Invalid(text::NO_COPY.into()));
        }
        let home = std::env::var_os("HOME")
            .filter(|home| !home.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| Error::Invalid(text::INSTALL_FAILED.into()))?;
        install(&home)
    })
}

/// Restarts the Radio that is installed, whichever app installed it: `radio restart` acts on its
/// launch agent, so Voice runs its own copy, which it has checked nobody else can change.
pub fn restart(home: &Path) -> Result<&'static str> {
    restart_within(&shipped_radio(home)?, INSTALL_WAIT)
}

fn in_background(
    install: impl FnOnce() -> Result<&'static str> + Send + 'static,
) -> std::thread::JoinHandle<Result<&'static str>> {
    std::thread::spawn(install)
}

fn install_within(radio: &Path, handler: &Path, wait: Duration) -> Result<&'static str> {
    let install = [
        "install",
        "--app",
        APP,
        "--app-version",
        env!("CARGO_PKG_VERSION"),
        "--handler",
    ];
    let sentence = match run_copy(radio, |copy| copy.args(install).arg(handler), wait)? {
        // 4: installed, but older rooms weren't brought in; Voice passes none.
        Ended::Exited(Some(0 | 4)) => return Ok(text::INSTALLED),
        Ended::Exited(Some(1)) => text::INSTALL_FAILED,
        Ended::Exited(Some(2)) => text::INSTALL_REFUSED,
        Ended::Exited(Some(3)) => text::NO_SCREEN,
        Ended::Exited(_) => text::INSTALL_STOPPED,
        Ended::TooLong => text::INSTALL_TOO_LONG,
    };
    Err(Error::Invalid(sentence.into()))
}

fn restart_within(radio: &Path, wait: Duration) -> Result<&'static str> {
    match run_copy(radio, |copy| copy.arg("restart"), wait)? {
        Ended::Exited(Some(0)) => Ok(text::RESTARTED),
        _ => Err(Error::Invalid(text::RESTART_FAILED.into())),
    }
}

enum Ended {
    /// Its exit code; none when a signal ended it, or its end can't be read.
    Exited(Option<i32>),
    /// Voice stopped it at the deadline.
    TooLong,
}

/// Runs a copy of Radio that Voice has checked, with nothing of Voice's environment but the home.
fn run_copy(
    radio: &Path,
    arguments: impl FnOnce(&mut Command) -> &mut Command,
    wait: Duration,
) -> Result<Ended> {
    let no_copy = || Error::Invalid(text::NO_COPY.into());
    // Only an absolute path: a bare name would be looked up on PATH.
    if !radio.is_absolute() {
        return Err(no_copy());
    }
    copy_to_run(radio)?;
    let mut child = awna_run::spawn(
        arguments(&mut Command::new(radio))
            // Radio reads its home and a launchctl override from its environment: hand it only the home.
            .env_clear()
            .envs(std::env::var_os("HOME").map(|home| ("HOME", home)))
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // Its own process group, so giving up stops whatever it started too.
            .process_group(0),
    )
    .map_err(|_| no_copy())?;
    let deadline = Instant::now() + wait;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(Ended::Exited(status.code())),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            waited => {
                // SAFETY: kill takes no pointers; a negative pid names the child's own group.
                unsafe { libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL) };
                let _ = child.wait();
                return Ok(if waited.is_err() {
                    Ended::Exited(None)
                } else {
                    Ended::TooLong
                });
            }
        }
    }
}

/// What `hello` says about the Radio that answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Hello {
    pub radio: String,
    pub major: u32,
    pub minor: u32,
}

/// A one-time join code. Its secret goes only to the person and to Radio's socket, so `Debug` hides
/// it and dropping it zeroes it. `radio_client`'s `Request::Join` and `Response` print it in `Debug`:
/// never log or `{:?}` either.
#[derive(Clone, PartialEq)]
pub struct JoinCode {
    code: String,
    pub id: String,
    pub expires_at: f64,
}

impl JoinCode {
    pub fn code(&self) -> &str {
        &self.code
    }
}

impl Drop for JoinCode {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.code);
    }
}

impl std::fmt::Debug for JoinCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JoinCode")
            .field("code", &"<hidden>")
            .field("id", &self.id)
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

/// This computer's link addresses and the link's fixed port.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkAddresses {
    pub port: u16,
    pub addresses: Vec<String>,
}

/// Radio's socket, spoken through the ops Voice uses only.
#[derive(Debug, Clone)]
pub struct Radio {
    socket: PathBuf,
}

/// An assistant as a member of this computer's Radio.
pub fn seat(slug: &str) -> Member {
    Member {
        kind: voice_panel_runner::rooms::SEAT_KIND.into(),
        name: slug.into(),
    }
}

/// A new deliberation, in a room of this computer only.
#[derive(Debug, Clone)]
pub struct Convening<'a> {
    pub room: &'a str,
    pub title: &'a str,
    pub author: Member,
    /// `list` or `text`.
    pub kind: &'a str,
    /// The length of a `list`; a `text` has none.
    pub n: Option<i64>,
    pub seats: Vec<Member>,
    pub time_box: Option<&'a str>,
}

/// Why an ask failed. A refusal keeps Radio's raw phrase for the engine to act on; only `sentence`
/// may show it.
#[derive(Debug)]
pub enum AskError {
    Refused(String),
    Other(Error),
}
impl AskError {
    pub fn sentence(self) -> Error {
        match self {
            Self::Refused(phrase) => Error::Invalid(refusal(Some(&phrase))),
            Self::Other(error) => error,
        }
    }
}
impl From<Error> for AskError {
    fn from(error: Error) -> Self {
        Self::Other(error)
    }
}

impl Radio {
    pub fn at(socket: PathBuf) -> Self {
        Self { socket }
    }

    /// The socket Radio listens on for this home folder.
    pub fn for_home(home: &Path) -> Self {
        Self::at(radio_client::socket_path(home))
    }

    fn ask(&self, request: Request) -> Result<Response> {
        self.ask_phrase(request).map_err(AskError::sentence)
    }

    fn ask_phrase(&self, request: Request) -> std::result::Result<Response, AskError> {
        let response = radio_client::request(&self.socket, &request).map_err(|phrase| {
            Error::Invalid(
                if phrase == radio_client::NOT_RUNNING {
                    text::NOT_RUNNING
                } else {
                    text::NO_ANSWER
                }
                .into(),
            )
        })?;
        if response.ok {
            Ok(response)
        } else if response.error.as_deref() == Some("unsupported_version") {
            Err(AskError::Other(Error::Invalid(text::OTHER_MAJOR.into())))
        } else {
            Err(AskError::Refused(response.error.unwrap_or_default()))
        }
    }

    /// Radio's version, refusing another major, one older than this Voice, or one
    /// missing an op Voice uses.
    pub fn hello(&self) -> Result<Hello> {
        let response = self.ask(Request::Hello {})?;
        let protocol = response.protocol.ok_or_else(no_answer)?;
        let ops = response.ops.unwrap_or_default();
        if protocol.major != PROTOCOL_MAJOR {
            return Err(Error::Invalid(text::OTHER_MAJOR.into()));
        }
        if protocol.minor < PROTOCOL_MINOR
            || !USED_OPS.iter().all(|op| ops.iter().any(|have| have == op))
        {
            return Err(Error::Invalid(text::TOO_OLD.into()));
        }
        Ok(Hello {
            radio: response.radio.ok_or_else(no_answer)?,
            major: protocol.major,
            minor: protocol.minor,
        })
    }

    // Replaces Voice's whole member list in Radio: only the two below may call it.
    fn register(&self, members: Vec<Member>) -> std::result::Result<(), AskError> {
        self.ask_phrase(Request::Register {
            app: APP.into(),
            app_version: env!("CARGO_PKG_VERSION").into(),
            members: members.into_iter().map(Into::into).collect(),
        })
        .map(drop)
    }

    /// Registers Voice with these assistants, so each can hold a seat. Always send all of them:
    /// Radio replaces the list, so one left out loses its seat in a running panel.
    pub(crate) fn register_seats<'a>(
        &self,
        slugs: impl Iterator<Item = &'a str>,
    ) -> std::result::Result<(), AskError> {
        // A folder copied by hand can have a longer name, and one of those refuses the whole list.
        let seats = slugs
            .filter(|slug| slug.len() <= SEAT_NAME_MAX)
            .map(seat)
            .collect();
        self.register(seats)
    }

    /// As `register_seats`, for an action that needs no seat: a shared computer may hold no
    /// members, so there Voice registers with none.
    pub(crate) fn register_assistants<'a>(
        &self,
        slugs: impl Iterator<Item = &'a str>,
    ) -> std::result::Result<(), AskError> {
        match self.register_seats(slugs) {
            Err(AskError::Refused(phrase))
                if phrase == "a shared computer has no members of its own" =>
            {
                self.register(vec![])
            }
            answer => answer,
        }
    }

    /// Makes a fleet with this computer as its founder; also answers the recovery key's file.
    pub fn fleet_init(&self, name: &str) -> Result<(Fleet, String)> {
        self.fleet_init_phrase(name).map_err(AskError::sentence)
    }

    pub(crate) fn fleet_init_phrase(
        &self,
        name: &str,
    ) -> std::result::Result<(Fleet, String), AskError> {
        let response = self.ask_phrase(Request::FleetInit { name: name.into() })?;
        Ok((
            response.fleet.ok_or_else(no_answer)?,
            response.recovery_file.ok_or_else(no_answer)?,
        ))
    }

    pub fn code_create(&self, name: Option<&str>, ttl: Option<u64>) -> Result<JoinCode> {
        let response = self.ask(Request::CodeCreate {
            name: name.map(str::to_owned),
            ttl,
        })?;
        Ok(JoinCode {
            code: response.code.ok_or_else(no_answer)?,
            id: response.code_id.ok_or_else(no_answer)?,
            expires_at: response.expires_at.ok_or_else(no_answer)?,
        })
    }

    /// Joins the fleet of the computer that made `code`. The code travels only through the socket.
    pub fn join(&self, code: &str) -> Result<Fleet> {
        self.join_phrase(code).map_err(AskError::sentence)
    }

    pub(crate) fn join_phrase(&self, code: &str) -> std::result::Result<Fleet, AskError> {
        Ok(self
            .ask_phrase(Request::Join { code: code.into() })?
            .fleet
            .ok_or_else(no_answer)?)
    }

    pub fn resign_section(&self, section: &str) -> Result<()> {
        self.resign_section_phrase(section)
            .map_err(AskError::sentence)
    }

    pub(crate) fn resign_section_phrase(&self, section: &str) -> std::result::Result<(), AskError> {
        self.ask_phrase(Request::Resign {
            app: APP.into(),
            section: Some(section.into()),
            roles: None,
        })
        .map(drop)
    }

    pub fn link_address_add(&self, address: &str) -> Result<LinkAddresses> {
        addresses(self.ask(Request::LinkAddressAdd {
            address: address.into(),
        })?)
    }

    pub fn link_address_list(&self) -> Result<LinkAddresses> {
        addresses(self.ask(Request::LinkAddressList {})?)
    }

    pub fn link_address_remove(&self, address: &str) -> Result<LinkAddresses> {
        addresses(self.ask(Request::LinkAddressRemove {
            address: address.into(),
        })?)
    }

    pub fn computer_list(&self) -> Result<Vec<Computer>> {
        self.ask(Request::ComputerList {})?
            .computers
            .ok_or_else(no_answer)
    }

    /// Sends one file to Voice on another computer of the fleet; answers the bytes sent.
    pub fn send(&self, computer: &str, name: &str, file: &Path) -> Result<u64> {
        self.send_phrase(computer, name, file)
            .map_err(AskError::sentence)
    }

    pub(crate) fn send_phrase(
        &self,
        computer: &str,
        name: &str,
        file: &Path,
    ) -> std::result::Result<u64, AskError> {
        Ok(self
            .ask_phrase(Request::Send {
                app: APP.into(),
                computer: computer.into(),
                name: name.into(),
                file: plain_path(file)?,
                network: None,
            })?
            .size
            .ok_or_else(no_answer)?)
    }

    /// Names the folder Radio makes for Voice's arrivals on this computer.
    pub fn delivery_folder_set(&self, folder: &Path) -> Result<()> {
        self.delivery_folder_set_phrase(folder)
            .map_err(AskError::sentence)
    }

    pub(crate) fn delivery_folder_set_phrase(
        &self,
        folder: &Path,
    ) -> std::result::Result<(), AskError> {
        self.ask_phrase(Request::DeliveryFolderSet {
            app: APP.into(),
            folder: plain_path(folder)?,
        })
        .map(drop)
    }

    pub fn deliveries(&self, after: Option<u64>, limit: Option<u32>) -> Result<Vec<Delivery>> {
        self.ask(Request::Deliveries {
            app: APP.into(),
            after,
            limit,
        })?
        .deliveries
        .ok_or_else(no_answer)
    }

    /// Opens a room whose seats, all registered members, work one question out in rounds.
    pub fn deliberation_convene(&self, new: Convening<'_>) -> std::result::Result<(), AskError> {
        self.ask_phrase(Request::DeliberationConvene {
            network: None,
            room: new.room.into(),
            title: new.title.into(),
            author: new.author,
            kind: new.kind.into(),
            n: new.n,
            seats: new.seats,
            time_box: new.time_box.map(str::to_owned),
            drafted_from: None,
            leak_check: None,
        })
        .map(drop)
    }

    /// Posts a seat's turn; the last seat's turn steps the round.
    pub fn deliberation_turn(
        &self,
        room: &str,
        author: &Member,
        body: &str,
    ) -> std::result::Result<Deliberation, AskError> {
        self.deliberation(Request::DeliberationTurn {
            networks: false,
            room: room.into(),
            author: author.clone(),
            body: body.into(),
            drafted_from: None,
            leak_check: None,
        })
    }

    /// Steps the open round with the seats that have posted. `author` is one of the seats.
    pub fn deliberation_step(
        &self,
        room: &str,
        author: &Member,
    ) -> std::result::Result<Deliberation, AskError> {
        self.deliberation(Request::DeliberationStep {
            room: room.into(),
            author: author.clone(),
            networks: false,
        })
    }

    /// Sets the time box of an open deliberation convened without one, counted from now.
    pub fn deliberation_time_box(
        &self,
        room: &str,
        author: &Member,
        time_box: &str,
    ) -> std::result::Result<Deliberation, AskError> {
        self.deliberation(Request::DeliberationTimeBox {
            networks: false,
            room: room.into(),
            author: author.clone(),
            time_box: time_box.into(),
        })
    }

    pub fn deliberation_state(&self, room: &str) -> std::result::Result<Deliberation, AskError> {
        self.deliberation(Request::DeliberationState {
            room: room.into(),
            networks: false,
        })
    }

    fn deliberation(&self, request: Request) -> std::result::Result<Deliberation, AskError> {
        Ok(self
            .ask_phrase(request)?
            .deliberation
            .ok_or_else(no_answer)?)
    }

    /// The proposal after the newest round, and the same as markdown.
    pub fn deliberation_result(
        &self,
        room: &str,
    ) -> std::result::Result<(DeliberationResult, String), AskError> {
        let response = self.ask_phrase(Request::DeliberationResult {
            room: room.into(),
            networks: false,
        })?;
        Ok((
            response.result.ok_or_else(no_answer)?,
            response.markdown.ok_or_else(no_answer)?,
        ))
    }

    /// Every room of this computer's own, by id; a network's are left out.
    pub fn rooms(&self) -> std::result::Result<Vec<Room>, AskError> {
        let mut rooms: Vec<Room> = Vec::new();
        loop {
            let after = rooms.last().map(|last| last.id.clone());
            let page = self
                .ask_phrase(Request::ListRooms {
                    networks: false,
                    after: after.clone(),
                    limit: None,
                })?
                .rooms
                .ok_or_else(no_answer)?;
            if page.is_empty() {
                return Ok(rooms);
            }
            // A page that doesn't move on would be read forever.
            let ids = after.iter().chain(page.iter().map(|room| &room.id));
            if !ids.is_sorted_by(|a, b| a < b) {
                return Err(no_answer().into());
            }
            rooms.extend(page);
        }
    }

    /// Every message of a room, oldest first. Any process of the person's own may have written one
    /// under any member's name: treat the text as untrusted, as a model's post is.
    pub fn room_messages(&self, room: &str) -> std::result::Result<Vec<Message>, AskError> {
        let mut messages: Vec<Message> = Vec::new();
        loop {
            let after = messages.last().map_or(0, |last| last.seq);
            let page = self
                .ask_phrase(Request::Read {
                    networks: false,
                    room: room.into(),
                    since: Some(after),
                    limit: None,
                })?
                .messages
                .ok_or_else(no_answer)?;
            if page.is_empty() {
                return Ok(messages);
            }
            // A page that doesn't move on would be read forever.
            let mut newest = after;
            for message in &page {
                if message.seq <= newest {
                    return Err(no_answer().into());
                }
                newest = message.seq;
            }
            messages.extend(page);
            if messages.len() > ROOM_MESSAGES_MAX {
                return Err(Error::Invalid(text::ROOM_TOO_LONG.into()).into());
            }
        }
    }
}

// Never a lossy path: that would name a different file.
fn plain_path(path: &Path) -> Result<String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| Error::Invalid(text::NOT_TEXT.into()))
}

fn no_answer() -> Error {
    Error::Invalid(text::NO_ANSWER.into())
}

fn addresses(response: Response) -> Result<LinkAddresses> {
    Ok(LinkAddresses {
        port: response.port.ok_or_else(no_answer)?,
        addresses: response.addresses.ok_or_else(no_answer)?,
    })
}

/// Control characters and the invisible ones that reorder or hide text (zero-width, bidirectional,
/// the byte-order mark, the soft hyphen, tag characters).
fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00AD}'
                | '\u{061C}'
                | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{2069}'
                | '\u{FEFF}'
                | '\u{FFF9}'..='\u{FFFB}'
                | '\u{E0000}'..='\u{E007F}'
        )
}

/// A line for the terminal, with each hidden character from the daemon shown as `?`.
pub(crate) fn shown(line: String) -> String {
    if line.chars().any(hidden) {
        line.chars()
            .map(|c| if hidden(c) { '?' } else { c })
            .collect()
    } else {
        line
    }
}

/// Radio's refusals are fixed ASCII phrases; show one only when it is one short line of them.
fn refusal(phrase: Option<&str>) -> String {
    match phrase {
        Some(phrase) if plain_phrase(phrase) => format!("Radio said: {phrase}."),
        _ => text::REFUSED.into(),
    }
}

fn plain_phrase(phrase: &str) -> bool {
    !phrase.is_empty()
        && phrase.chars().count() <= PHRASE_MAX
        && phrase.chars().all(|c| c == ' ' || c.is_ascii_graphic())
}

/// `voice radio status`: where Voice's copy is, whether Radio answers, and the linked computers.
/// The flag is whether Radio answered.
pub fn status_lines(copy: Result<PathBuf>, radio: &Radio) -> (Vec<String>, bool) {
    let mut lines = vec![match copy {
        Ok(path) => format!("Voice's copy of Radio: {}", path.display()),
        Err(error) => format!("Voice's copy of Radio: {error}"),
    }];
    let hello = match radio.hello() {
        Ok(hello) => hello,
        Err(error) => {
            lines.push(error.to_string());
            return (lines.into_iter().map(shown).collect(), false);
        }
    };
    lines.push(format!(
        "Radio is running: version {}, protocol {}.{}.",
        hello.radio, hello.major, hello.minor
    ));
    lines.push(match radio.computer_list() {
        Ok(computers) if computers.is_empty() => text::NO_COMPUTERS.into(),
        Ok(computers) => format!(
            "Linked computers: {}.",
            computers
                .iter()
                .map(|computer| format!(
                    "{} ({})",
                    computer.name.as_deref().unwrap_or(&computer.id),
                    computer.state
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Err(error) => error.to_string(),
    });
    // Radio checks names, but every line is printed: never pass on a hidden character.
    (lines.into_iter().map(shown).collect(), true)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) mod test_support;
