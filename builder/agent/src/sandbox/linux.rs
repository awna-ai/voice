//! Linux's sandbox: bubblewrap with the argument list the VL1.1 spike measured against each rule
//! of claude-code.sb (docs/spikes/VL1-linux-sandbox.md), narrowed as that spike asks, with the
//! password-and-key masks (VL1.3b), the starter that limits what may start (VL1.3c) and the
//! egress bridge (VL1.4): the sandbox has no network but its own `lo`, where the starter's bridge
//! listens on the proxy's port and copies each connection over a socket in the run folder to
//! Voice's relay, which copies it on to the egress proxy. For sign-in (VL1.5), Voice passes a
//! Unix socketpair end for each browser connection over its callback channel to a second bridge
//! inside. Voice keeps every host TCP socket; the bridge copies bytes to Claude Code's callback.

use super::HELPER;
use std::{
    ffi::{CString, OsStr, OsString},
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    net::{Ipv4Addr, Ipv6Addr, Shutdown, TcpListener, TcpStream},
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::{
            ffi::{OsStrExt, OsStringExt},
            fs::{OpenOptionsExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use voice_core::deny::DenyList;

/// What covers one password-or-key name found in a writable folder when the sandbox starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mask {
    /// A folder: an empty read-only tmpfs over it.
    Folder(PathBuf),
    /// Anything else: /dev/null bound read-only over it, so opening it fails.
    File(PathBuf),
}

/// Why the mask scan refused the launch.
#[derive(Debug)]
pub enum MaskError {
    /// A folder or entry couldn't be read.
    Scan,
    /// A link carries a denied name; bubblewrap can't place a mask on a link.
    Link(PathBuf),
}

/// Every entry under the given folders whose path matches Seatbelt's denied names and sequences
/// (`voice_core::deny`'s built-in list, the one claude-code.sb repeats), as the masks bubblewrap
/// places at launch. Seatbelt matches each access; this is a snapshot of what exists now. Never
/// follows a link, never looks inside a masked folder, and refuses on any read error. `kept` is
/// the one regular file left open: the profile's own `.credentials.json`, as claude-code.sb allows.
pub fn masks(folders: &[&Path], kept: &Path) -> Result<Vec<Mask>, MaskError> {
    let deny = DenyList::builtin();
    let mut found = Vec::new();
    let mut pending: Vec<PathBuf> = folders
        .iter()
        .rev()
        .map(|folder| folder.to_path_buf())
        .collect();
    while let Some(folder) = pending.pop() {
        let listing = match fs::read_dir(&folder) {
            Ok(listing) => listing,
            // A folder below a root that is gone since it was listed has nothing left to mask.
            Err(error) if !folders.contains(&folder.as_path()) && gone(&error) => continue,
            Err(_) => return Err(MaskError::Scan),
        };
        let mut entries = listing
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| MaskError::Scan)?;
        entries.sort();
        let mut below = Vec::new();
        for path in entries {
            // Claude Code makes and removes files in the profile as it runs (VL1.3b's Verifier
            // measured it), and a launch may scan while another runs: gone is nothing to mask.
            let kind = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata.file_type(),
                Err(error) if gone(&error) => continue,
                Err(_) => return Err(MaskError::Scan),
            };
            // The whole path, written as bwrap will see it: a sequence may begin in the folder's
            // own path, and every folder above this entry is known not to match.
            if deny.denied_relative(&path) {
                if kind.is_symlink() {
                    return Err(MaskError::Link(path));
                }
                if kind.is_dir() {
                    found.push(Mask::Folder(path));
                } else if !(kind.is_file() && path == kept) {
                    found.push(Mask::File(path));
                }
            } else if kind.is_dir() {
                below.push(path);
            }
        }
        pending.extend(below.into_iter().rev());
    }
    Ok(found)
}

fn gone(error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::NotFound
}

/// System code, read-only. Never `/usr` whole: `/usr/local`, `/usr/src` and `/usr/include` stay out.
const SYSTEM: [&str; 6] = [
    "/usr/bin",
    "/usr/lib",
    "/usr/libexec",
    "/usr/sbin",
    "/usr/share",
    "/usr/lib64",
];

/// The `/etc` entries Claude Code needs, read-only. A closed list: never `/etc` whole, and never
/// `/etc/ssl/private`. No certificate folder either: their entries are `*.pem` links, which
/// Seatbelt's names deny and bubblewrap can't mask, and Claude Code 2.1.292 reached the API with
/// no `/etc/ssl` at all (VL1.3b, measured on the Debian 13 build server).
const SETTINGS: [&str; 10] = [
    "/etc/ld.so.cache",
    "/etc/ld.so.conf",
    "/etc/ld.so.conf.d",
    "/etc/passwd",
    "/etc/group",
    "/etc/nsswitch.conf",
    "/etc/hosts",
    "/etc/localtime",
    "/etc/ssl/openssl.cnf",
    "/etc/alternatives",
];

/// bubblewrap's arguments before `--` and the program. `exists` decides which optional system
/// paths are bound, so the list a test sees is the list that runs. Only paths and flags: the list
/// is readable inside the sandbox at /proc/1/cmdline.
pub fn bwrap_arguments(
    program: &Path,
    starter: &Path,
    profile: &Path,
    run: &Path,
    sign_in: bool,
    masks: &[Mask],
    exists: impl Fn(&Path) -> bool,
) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = [
        "--unshare-all",
        "--unshare-user",
        "--disable-userns",
        "--die-with-parent",
        "--new-session",
        "--cap-drop",
        "ALL",
    ]
    .map(OsString::from)
    .into();
    for folder in SYSTEM.map(Path::new) {
        if exists(folder) {
            bind(&mut arguments, "--ro-bind", folder);
        }
    }
    let mut links = vec![
        ("usr/bin", "/bin"),
        ("usr/lib", "/lib"),
        ("usr/sbin", "/sbin"),
    ];
    if exists(Path::new("/usr/lib64")) {
        links.push(("usr/lib64", "/lib64"));
    }
    for (target, link) in links {
        arguments.extend(["--symlink", target, link].map(OsString::from));
    }
    for entry in SETTINGS.map(Path::new) {
        if exists(entry) {
            bind(&mut arguments, "--ro-bind", entry);
        }
    }
    arguments.extend(["--dev", "/dev", "--proc", "/proc"].map(OsString::from));
    bind(&mut arguments, "--bind", profile);
    bind(&mut arguments, "--bind", run);
    // Over the writable folders they sit in, so a later bind can't uncover them.
    for mask in masks {
        match mask {
            Mask::Folder(folder) => {
                arguments.push("--tmpfs".into());
                arguments.push(folder.into());
                arguments.push("--remount-ro".into());
                arguments.push(folder.into());
            }
            Mask::File(file) => {
                arguments.extend(["--ro-bind".into(), "/dev/null".into(), file.into()]);
            }
        }
    }
    // After the writable folders, so the program and the starter stay read-only even inside one.
    bind(&mut arguments, "--ro-bind", program);
    bind(&mut arguments, "--ro-bind", starter);
    if sign_in {
        // Seatbelt's "the helper can't be changed": bound read-only over itself, so the child
        // can write the sign-in link beside it but never rewrite or remove the helper.
        bind(&mut arguments, "--ro-bind", &run.join(HELPER));
    }
    arguments.extend(["--remount-ro", "/dev", "--remount-ro", "/", "--chdir"].map(OsString::from));
    arguments.push(run.into());
    arguments
}

fn bind(arguments: &mut Vec<OsString>, flag: &str, path: &Path) {
    arguments.extend([flag.into(), path.into(), path.into()]);
}

/// The starter's name: Voice's own small program, beside Voice's other programs, that bubblewrap
/// runs first inside the sandbox (VL1.3c).
pub const STARTER: &str = "voice-sandbox-start";

/// What bubblewrap runs after `--`: the starter, the programs it may start besides the program
/// (while signing in, the helper and the `/bin/bash` it names, as claude-code.sb allows), the
/// egress bridge's port and socket (VL1.4), then the program. Only paths and a port: this list is
/// readable inside the sandbox too.
pub fn start_arguments(
    starter: &Path,
    program: &Path,
    run: &Path,
    sign_in: bool,
    bridge: Option<(u16, &Path)>,
    callback: Option<&Path>,
) -> Vec<OsString> {
    let mut arguments = vec![starter.as_os_str().to_owned()];
    if sign_in {
        for allowed in [run.join(HELPER).as_path(), Path::new("/bin/bash")] {
            arguments.extend(["--allow".into(), allowed.as_os_str().to_owned()]);
        }
    }
    if let Some((port, socket)) = bridge {
        arguments.extend([
            "--bridge".into(),
            port.to_string().into(),
            socket.as_os_str().to_owned(),
        ]);
    }
    if let Some(socket) = callback {
        arguments.extend(["--callback".into(), socket.as_os_str().to_owned()]);
    }
    arguments.extend(["--".into(), program.as_os_str().to_owned()]);
    arguments
}

/// The starter's work, inside the sandbox once bubblewrap has set it up: close every descriptor
/// from 3 up, so nothing Voice held open without close-on-exec reaches the program; leave Voice's
/// session keyring for a new empty one (`--new-session` is only `setsid`, and the keyring carries
/// through the new user namespace); let only the program, each `--allow` and the loader each one
/// names be started from then on (Landlock's execute right, which must come after bubblewrap's
/// mounts: Landlock forbids mounting); refuse every keyring call from then on (a seccomp filter:
/// the person's keyrings stay reachable by serial number from inside the user namespace); then
/// start the egress bridge, which shares all of that (VL1.4); then become the program. Returns
/// only on failure, and then nothing has started. Call it only from a single-threaded process (the
/// starter's `main`): the bridge is forked, and its child goes on running ordinary code.
pub fn start(arguments: &[OsString]) -> std::io::Error {
    let Some(Start {
        allowed,
        bridge,
        callback,
        program,
    }) = parse_start(arguments)
    else {
        return std::io::Error::other(
            "usage: voice-sandbox-start [--allow <path>]... [--bridge <port> <socket>] [--callback <socket>] -- <program> [<argument>]...",
        );
    };
    // SAFETY: close_range takes three integers and touches only this process's descriptors.
    if unsafe { libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, 0u32) } != 0 {
        return std::io::Error::last_os_error();
    }
    // SAFETY: with a null name, KEYCTL_JOIN_SESSION_KEYRING makes and joins a new anonymous
    // session keyring for this process; it reads no memory.
    if unsafe {
        libc::syscall(
            libc::SYS_keyctl,
            KEYCTL_JOIN_SESSION_KEYRING,
            std::ptr::null::<libc::c_char>(),
        )
    } < 0
    {
        return std::io::Error::last_os_error();
    }
    let mut paths = vec![Path::new(&program[0])];
    paths.extend(allowed.iter().map(Path::new));
    if let Err(error) = limit_execution(&paths).and_then(|()| deny_keyrings()) {
        return error;
    }
    let Ok(program) = program
        .iter()
        .map(|argument| CString::new(argument.as_bytes()))
        .collect::<Result<Vec<_>, _>>()
    else {
        return std::io::Error::other("an argument has a null byte");
    };
    if let Some((port, socket)) = bridge
        && let Err(error) = start_bridge(port, socket)
    {
        return error;
    }
    if let Some(socket) = callback
        && let Err(error) = start_callback(socket)
    {
        return error;
    }
    let mut pointers: Vec<*const libc::c_char> = program.iter().map(|a| a.as_ptr()).collect();
    pointers.push(std::ptr::null());
    // SAFETY: pointers is a null-terminated array of live, null-terminated strings; execv keeps
    // this process's environment, which bubblewrap passed on from Voice's cleared one.
    unsafe { libc::execv(pointers[0], pointers.as_ptr()) };
    std::io::Error::last_os_error()
}

struct Start<'a> {
    allowed: Vec<&'a OsStr>,
    bridge: Option<(u16, &'a Path)>,
    callback: Option<&'a Path>,
    program: &'a [OsString],
}

fn parse_start(arguments: &[OsString]) -> Option<Start<'_>> {
    let mut allowed = Vec::new();
    let mut bridge = None;
    let mut callback = None;
    let mut rest = arguments;
    loop {
        match rest {
            [flag, path, more @ ..] if flag == "--allow" && Path::new(path).is_absolute() => {
                allowed.push(path.as_os_str());
                rest = more;
            }
            [flag, port, socket, more @ ..]
                if flag == "--bridge" && bridge.is_none() && Path::new(socket).is_absolute() =>
            {
                bridge = Some((parse_port(port)?, Path::new(socket.as_os_str())));
                rest = more;
            }
            [flag, socket, more @ ..]
                if flag == "--callback"
                    && callback.is_none()
                    && Path::new(socket).is_absolute() =>
            {
                callback = Some(Path::new(socket.as_os_str()));
                rest = more;
            }
            [end, program @ ..]
                if end == "--" && program.first().is_some_and(|p| Path::new(p).is_absolute()) =>
            {
                return Some(Start {
                    allowed,
                    bridge,
                    callback,
                    program,
                });
            }
            _ => return None,
        }
    }
}

/// A port as `start_arguments` writes one: 1 to 65535 in decimal, with no leading zero.
fn parse_port(text: &OsStr) -> Option<u16> {
    let bytes = text.as_bytes();
    if bytes.is_empty() || bytes[0] == b'0' || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(bytes).ok()?.parse().ok()
}

/// The egress bridge, inside the sandbox: listen on the proxy's port on the sandbox's own `lo`,
/// then fork. The child copies each connection to Voice's relay over the socket; the parent goes
/// on to become the program, so the program stays bubblewrap's child and its exit status is the
/// launch's. The listener is close-on-exec, so the program never holds it.
fn start_bridge(port: u16, socket: &Path) -> std::io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    fork_helper(|| serve_bridge(&listener, socket))
}

// Only the single-threaded starter calls this: each helper dies with the program and holds
// none of its standard descriptors open.
fn fork_helper(work: impl FnOnce()) -> io::Result<()> {
    // SAFETY: getpid only reads this process's id.
    let starter = unsafe { libc::getpid() };
    // SAFETY: the starter is single-threaded, so the child may go on running ordinary code.
    match unsafe { libc::fork() } {
        -1 => Err(std::io::Error::last_os_error()),
        0 => {
            // SAFETY: PR_SET_PDEATHSIG takes a signal number; the rest are unused and zero. When
            // the program ends, so does the bridge. Defence in depth: bubblewrap, the sandbox's
            // pid 1, exits with the program, and the kernel ends the bridge with it in any case.
            unsafe {
                libc::prctl(
                    libc::PR_SET_PDEATHSIG,
                    libc::SIGKILL as libc::c_ulong,
                    0 as libc::c_ulong,
                    0 as libc::c_ulong,
                    0 as libc::c_ulong,
                )
            };
            // SAFETY: getppid only reads this process's parent's id; a starter already gone
            // (its exec failed) ends the bridge too.
            if unsafe { libc::getppid() } != starter {
                // SAFETY: _exit ends this child at once, running nothing of the parent's.
                unsafe { libc::_exit(0) }
            }
            quiet_standard_descriptors();
            work();
            // SAFETY: _exit ends this child at once, running nothing of the parent's.
            unsafe { libc::_exit(0) }
        }
        _ => Ok(()),
    }
}

fn start_callback(socket: &Path) -> io::Result<()> {
    fork_helper(|| {
        let Ok(connection) = through_folder(socket, |short| UnixStream::connect(short)) else {
            return;
        };
        let Ok(port) = receive_port(&connection) else {
            return;
        };
        serve_callback(&connection, port);
    })
}

fn serve_callback(channel: &UnixStream, port: u16) {
    let live = Arc::new(AtomicUsize::new(0));
    loop {
        let client = match receive_stream(channel) {
            Ok(client) => client,
            Err(_) => return,
        };
        if live.fetch_add(1, Ordering::SeqCst) >= RELAYED {
            live.fetch_sub(1, Ordering::SeqCst);
            continue;
        }
        let count = live.clone();
        if thread::Builder::new()
            .spawn(move || {
                let inside = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).or_else(|error| {
                    if error.kind() == io::ErrorKind::ConnectionRefused {
                        TcpStream::connect((Ipv6Addr::LOCALHOST, port))
                    } else {
                        Err(error)
                    }
                });
                if let Ok(inside) = inside {
                    copy_both_ways(client, inside);
                }
                count.fetch_sub(1, Ordering::SeqCst);
            })
            .is_err()
        {
            live.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

/// The bridge never writes, and must not hold the program's input or output open.
fn quiet_standard_descriptors() {
    if let Ok(null) = OpenOptions::new().read(true).write(true).open("/dev/null") {
        for target in 0..3 {
            // SAFETY: dup2 onto 0, 1 and 2 replaces only those descriptors with /dev/null.
            unsafe { libc::dup2(null.as_raw_fd(), target) };
        }
    }
}

fn serve_bridge(listener: &TcpListener, socket: &Path) {
    loop {
        let client = match listener.accept() {
            Ok((client, _)) => client,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            // Out of descriptors, say: wait, rather than spin.
            Err(_) => {
                thread::sleep(Duration::from_millis(10));
                continue;
            }
        };
        let socket = socket.to_owned();
        let _ = thread::Builder::new().spawn(move || {
            if let Ok(relay) = through_folder(&socket, |short| UnixStream::connect(short)) {
                copy_both_ways(client, relay);
            }
        });
    }
}

/// A Unix socket's address holds at most 108 bytes, and a run folder's path can be longer; through
/// the folder's own descriptor in `/proc/self/fd` the address stays short.
fn through_folder<T>(socket: &Path, call: impl FnOnce(&Path) -> io::Result<T>) -> io::Result<T> {
    let (Some(folder), Some(name)) = (socket.parent(), socket.file_name()) else {
        return Err(io::Error::other("a socket needs a folder and a name"));
    };
    let folder = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_PATH | libc::O_DIRECTORY)
        .open(folder)?;
    let mut short = PathBuf::from(format!("/proc/self/fd/{}", folder.as_raw_fd()));
    short.push(name);
    call(&short)
}

/// One end of a copied connection.
trait End: Read + Write + Send + Sized + 'static {
    fn twin(&self) -> io::Result<Self>;
    fn close_write(&self);
}

impl End for TcpStream {
    fn twin(&self) -> io::Result<Self> {
        self.try_clone()
    }
    fn close_write(&self) {
        let _ = self.shutdown(Shutdown::Write);
    }
}

impl End for UnixStream {
    fn twin(&self) -> io::Result<Self> {
        self.try_clone()
    }
    fn close_write(&self) {
        let _ = self.shutdown(Shutdown::Write);
    }
}

/// Copies each way until that way ends, then passes the end on; returns when both have ended.
fn copy_both_ways<A: End, B: End>(mut a: A, mut b: B) {
    let (Ok(mut a_twin), Ok(mut b_twin)) = (a.twin(), b.twin()) else {
        return;
    };
    let Ok(forward) = thread::Builder::new().spawn(move || {
        let _ = io::copy(&mut a_twin, &mut b_twin);
        b_twin.close_write();
    }) else {
        return;
    };
    let _ = io::copy(&mut b, &mut a);
    a.close_write();
    let _ = forward.join();
}

/// At most this many connections are relayed at once: as many as the egress proxy itself takes
/// (`egress.rs`), so a child can hold only so many of Voice's threads and descriptors.
const RELAYED: usize = 16;

static SOCKETS: AtomicU64 = AtomicU64::new(0);

/// The egress socket's name in a run folder: unique to this launch, so two launches on one given
/// run folder never share or remove each other's.
pub(crate) fn egress_socket_name() -> String {
    format!(
        "egress-{}-{}.sock",
        std::process::id(),
        SOCKETS.fetch_add(1, Ordering::Relaxed)
    )
}

/// The callback uses the same counter as egress, so no launch shares a channel name.
pub(crate) fn callback_socket_name() -> String {
    format!(
        "callback-{}-{}.sock",
        std::process::id(),
        SOCKETS.fetch_add(1, Ordering::Relaxed)
    )
}

/// Voice owns this channel: it never dials a name the child can replace.
pub(crate) struct Callback {
    socket: PathBuf,
    listener: Mutex<Option<UnixListener>>,
    stop: Arc<AtomicBool>,
    accept: Mutex<Option<JoinHandle<()>>>,
    live: Arc<Live>,
}

impl Callback {
    pub(crate) fn start(socket: &Path) -> io::Result<Callback> {
        Ok(Callback {
            socket: socket.to_owned(),
            listener: Mutex::new(Some(listen_private(socket)?)),
            stop: Arc::new(AtomicBool::new(false)),
            accept: Mutex::new(None),
            live: Arc::new(Live::default()),
        })
    }

    pub(crate) fn socket(&self) -> &Path {
        &self.socket
    }

    pub(crate) fn open(&self, port: u16, wait: Duration) -> io::Result<()> {
        let listener = self
            .listener
            .lock()
            .map_err(|_| io::Error::other("callback lock failed"))?
            .take()
            .ok_or_else(|| io::Error::other("callback already opened"))?;
        let (low, high) = ephemeral_ports()?;
        if !(low..=high).contains(&port) {
            return Err(io::Error::other(
                "a callback port must be in the ephemeral range",
            ));
        }
        let tcp_listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let started = Instant::now();
        let mut connection = loop {
            if started.elapsed() >= wait {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "no callback bridge connected",
                ));
            }
            match listener.accept() {
                Ok((connection, _)) => {
                    // SAFETY: credentials and size are writable and sized for SO_PEERCRED;
                    // connection owns a live Unix socket descriptor.
                    let same_user = unsafe {
                        let mut credentials: libc::ucred = std::mem::zeroed();
                        let mut size = std::mem::size_of_val(&credentials) as libc::socklen_t;
                        libc::getsockopt(
                            connection.as_raw_fd(),
                            libc::SOL_SOCKET,
                            libc::SO_PEERCRED,
                            (&mut credentials as *mut libc::ucred).cast(),
                            &mut size,
                        ) == 0
                            && size as usize == std::mem::size_of_val(&credentials)
                            && credentials.uid == libc::getuid()
                    };
                    if same_user {
                        break connection;
                    }
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) => {}
                Err(error) => return Err(error),
            }
            thread::sleep(Duration::from_millis(10));
        };
        let _ = fs::remove_file(&self.socket);
        drop(listener);
        connection.write_all(&port.to_be_bytes())?;
        tcp_listener.set_nonblocking(true)?;
        let (stop, live) = (self.stop.clone(), self.live.clone());
        // Hold the handle's lock through spawning, so success always leaves a joinable thread.
        let mut accept = self
            .accept
            .lock()
            .map_err(|_| io::Error::other("callback lock failed"))?;
        *accept = Some(thread::Builder::new().spawn(move || {
            callback_connections(&tcp_listener, &connection, &stop, &live);
        })?);
        Ok(())
    }
}

impl Drop for Callback {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(accept) = self.accept.get_mut().unwrap().take() {
            let _ = accept.join();
        }
        self.live.close();
        let _ = fs::remove_file(&self.socket);
    }
}

fn ephemeral_ports() -> io::Result<(u16, u16)> {
    let text = fs::read_to_string("/proc/sys/net/ipv4/ip_local_port_range")?;
    parse_port_range(&text).ok_or_else(|| io::Error::other("invalid ephemeral port range"))
}

fn parse_port_range(text: &str) -> Option<(u16, u16)> {
    let mut words = text.split_whitespace();
    let mut port = || {
        let word = words.next()?;
        if !word.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        word.parse::<u16>().ok().filter(|port| *port >= 1024)
    };
    let (low, high) = (port()?, port()?);
    (words.next().is_none() && low <= high).then_some((low, high))
}

// Only Unix socketpair ends cross the channel. Every host TCP descriptor stays in Voice.
fn callback_connections(
    listener: &TcpListener,
    channel: &UnixStream,
    stop: &Arc<AtomicBool>,
    live: &Arc<Live>,
) {
    while !stop.load(Ordering::SeqCst) {
        let tcp = match listener.accept() {
            Ok((tcp, _)) => tcp,
            Err(_) => {
                thread::sleep(Duration::from_millis(10));
                continue;
            }
        };
        if tcp.set_nonblocking(false).is_err() {
            continue;
        }
        if live.count.fetch_add(1, Ordering::SeqCst) >= RELAYED {
            live.count.fetch_sub(1, Ordering::SeqCst);
            drop(tcp);
            thread::sleep(Duration::from_millis(10));
            continue;
        }
        let slot = Slot {
            live: live.clone(),
            id: live.next.fetch_add(1, Ordering::SeqCst),
        };
        let Ok((outside, inside)) = UnixStream::pair() else {
            continue;
        };
        if send_stream(channel, &inside).is_err() {
            return;
        }
        drop(inside);
        let (Ok(unix_twin), Ok(tcp_twin)) = (outside.try_clone(), tcp.try_clone()) else {
            continue;
        };
        live.sockets
            .lock()
            .unwrap()
            .insert(slot.id, (unix_twin, tcp_twin));
        // Dropping a failed spawn's closure closes both sockets and returns the slot.
        let _ = thread::Builder::new().spawn(move || {
            copy_both_ways(tcp, outside);
            drop(slot);
        });
    }
}

fn receive_port(mut channel: &UnixStream) -> io::Result<u16> {
    let mut bytes = [0; 2];
    channel.read_exact(&mut bytes)?;
    let port = u16::from_be_bytes(bytes);
    if port < 1024 {
        return Err(io::Error::other("a callback port must not be privileged"));
    }
    Ok(port)
}

fn send_stream(channel: &UnixStream, stream: &UnixStream) -> io::Result<()> {
    let mut bytes = [0u8];
    let mut iov = libc::iovec {
        iov_base: bytes.as_mut_ptr().cast(),
        iov_len: bytes.len(),
    };
    // u64 gives the control buffer the alignment cmsghdr needs on both supported Linux machines.
    let mut control = [0u64; 4];
    // SAFETY: every message pointer refers to a live buffer of the stated size. CMSG_SPACE fits
    // one descriptor in control, whose alignment is at least cmsghdr's alignment.
    let sent = unsafe {
        let mut message: libc::msghdr = std::mem::zeroed();
        message.msg_iov = &mut iov;
        message.msg_iovlen = 1;
        message.msg_control = control.as_mut_ptr().cast();
        message.msg_controllen =
            libc::CMSG_SPACE(std::mem::size_of::<libc::c_int>() as u32) as usize;
        let header = libc::CMSG_FIRSTHDR(&message);
        (*header).cmsg_level = libc::SOL_SOCKET;
        (*header).cmsg_type = libc::SCM_RIGHTS;
        (*header).cmsg_len = libc::CMSG_LEN(std::mem::size_of::<libc::c_int>() as u32) as usize;
        std::ptr::write(
            libc::CMSG_DATA(header).cast::<libc::c_int>(),
            stream.as_raw_fd(),
        );
        libc::sendmsg(channel.as_raw_fd(), &message, libc::MSG_NOSIGNAL)
    };
    if sent < 0 {
        Err(io::Error::last_os_error())
    } else if sent != 1 {
        Err(io::Error::other("short callback stream send"))
    } else {
        Ok(())
    }
}

fn receive_stream(channel: &UnixStream) -> io::Result<UnixStream> {
    // One spare byte lets this single recvmsg refuse an oversized payload too.
    let mut bytes = [0u8; 2];
    let mut iov = libc::iovec {
        iov_base: bytes.as_mut_ptr().cast(),
        iov_len: bytes.len(),
    };
    let mut control = [0u64; 32];
    let mut descriptors = Vec::new();
    // SAFETY: msghdr is initialized, the iovec and aligned control buffer are live and sized;
    // recvmsg initializes the returned control headers and installs new, owned descriptors.
    let (received, flags, messages, rights) = unsafe {
        let mut message: libc::msghdr = std::mem::zeroed();
        message.msg_iov = &mut iov;
        message.msg_iovlen = 1;
        message.msg_control = control.as_mut_ptr().cast();
        message.msg_controllen = std::mem::size_of_val(&control);
        let received = libc::recvmsg(channel.as_raw_fd(), &mut message, libc::MSG_CMSG_CLOEXEC);
        if received < 0 {
            return Err(io::Error::last_os_error());
        }
        let mut messages = 0;
        let mut rights = false;
        let mut header = libc::CMSG_FIRSTHDR(&message);
        while !header.is_null() {
            messages += 1;
            let is_rights =
                (*header).cmsg_level == libc::SOL_SOCKET && (*header).cmsg_type == libc::SCM_RIGHTS;
            let size = (*header)
                .cmsg_len
                .saturating_sub(libc::CMSG_LEN(0) as usize);
            if is_rights {
                for index in 0..size / std::mem::size_of::<libc::c_int>() {
                    let fd = std::ptr::read_unaligned(
                        libc::CMSG_DATA(header).cast::<libc::c_int>().add(index),
                    );
                    descriptors.push(OwnedFd::from_raw_fd(fd));
                }
            }
            rights = is_rights && size == std::mem::size_of::<libc::c_int>();
            header = libc::CMSG_NXTHDR(&message, header);
        }
        (received, message.msg_flags, messages, rights)
    };
    if received != 1
        || bytes[0] != 0
        || flags & libc::MSG_CTRUNC != 0
        || messages != 1
        || !rights
        || descriptors.len() != 1
    {
        // OwnedFd closes every received descriptor on all refusals, including a truncated message.
        return Err(io::Error::other("invalid callback stream message"));
    }
    let descriptor = descriptors.pop().unwrap();
    // SAFETY: descriptor is live; each getsockopt receives a writable, correctly sized integer.
    let unix_stream = unsafe {
        let mut domain: libc::c_int = 0;
        let mut kind: libc::c_int = 0;
        let mut size = std::mem::size_of_val(&domain) as libc::socklen_t;
        libc::getsockopt(
            descriptor.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_DOMAIN,
            (&mut domain as *mut libc::c_int).cast(),
            &mut size,
        ) == 0
            && size as usize == std::mem::size_of_val(&domain)
            && domain == libc::AF_UNIX
            && libc::getsockopt(
                descriptor.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_TYPE,
                (&mut kind as *mut libc::c_int).cast(),
                &mut size,
            ) == 0
            && size as usize == std::mem::size_of_val(&kind)
            && kind == libc::SOCK_STREAM
    };
    if !unix_stream {
        return Err(io::Error::other(
            "callback descriptor is not a Unix stream socket",
        ));
    }
    Ok(UnixStream::from(descriptor))
}

/// Voice's end of the egress bridge (VL1.4): a socket in the run folder, mode 0600, whose every
/// connection is copied to the egress proxy on the host's `127.0.0.1`, where the proxy's host
/// allow-list decides it. It copies bytes and judges nothing.
pub(crate) struct Relay {
    socket: PathBuf,
    stop: Arc<AtomicBool>,
    accept: Option<JoinHandle<()>>,
    live: Arc<Live>,
}

/// The connections being relayed: how many, and each one's two sockets, so dropping the relay
/// can close them even while the child holds its end open.
#[derive(Default)]
struct Live {
    count: AtomicUsize,
    next: AtomicU64,
    sockets: std::sync::Mutex<std::collections::BTreeMap<u64, (UnixStream, TcpStream)>>,
}

impl Live {
    fn close(&self) {
        for (client, proxy) in self.sockets.lock().unwrap().values() {
            let _ = client.shutdown(Shutdown::Both);
            let _ = proxy.shutdown(Shutdown::Both);
        }
    }
}

/// One relayed connection's place: given back, and its sockets forgotten, when it ends.
struct Slot {
    live: Arc<Live>,
    id: u64,
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.live.sockets.lock().unwrap().remove(&self.id);
        self.live.count.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Sets a socket's mode without following a link: the name is opened as itself (`O_PATH`,
/// `O_NOFOLLOW`), checked to be a socket, and changed through that descriptor, so a name swapped
/// for a link after `bind` never makes Voice change some other file.
fn private_socket(folder: &File, name: &OsStr) -> io::Result<()> {
    let name = CString::new(name.as_bytes()).map_err(io::Error::other)?;
    // SAFETY: folder is an open descriptor and name a live, null-terminated string.
    let fd = unsafe {
        libc::openat(
            folder.as_raw_fd(),
            name.as_ptr(),
            libc::O_PATH | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: openat returned a new descriptor that nothing else owns.
    let socket = File::from(unsafe { OwnedFd::from_raw_fd(fd) });
    if !std::os::unix::fs::FileTypeExt::is_socket(&socket.metadata()?.file_type()) {
        return Err(io::Error::other(
            "the egress socket's name is no longer a socket",
        ));
    }
    fs::set_permissions(
        format!("/proc/self/fd/{}", socket.as_raw_fd()),
        fs::Permissions::from_mode(0o600),
    )
}

// Bind through the held folder, so a long run path fits in a Unix socket's short address.
fn listen_private(socket: &Path) -> io::Result<UnixListener> {
    let (Some(folder), Some(name)) = (socket.parent(), socket.file_name()) else {
        return Err(io::Error::other("a socket needs a folder and a name"));
    };
    let folder = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_PATH | libc::O_DIRECTORY)
        .open(folder)?;
    let mut short = PathBuf::from(format!("/proc/self/fd/{}", folder.as_raw_fd()));
    short.push(name);
    let listener = UnixListener::bind(&short)?;
    if let Err(error) = private_socket(&folder, name).and_then(|()| listener.set_nonblocking(true))
    {
        let _ = fs::remove_file(&short);
        return Err(error);
    }
    Ok(listener)
}

impl Relay {
    /// Binds `socket` (which must not exist) and starts relaying to `127.0.0.1:<proxy_port>`.
    pub(crate) fn start(socket: &Path, proxy_port: u16) -> io::Result<Relay> {
        let listener = listen_private(socket)?;
        let started = (|| {
            let stop = Arc::new(AtomicBool::new(false));
            let live = Arc::new(Live::default());
            let (flag, shared) = (stop.clone(), live.clone());
            let accept = thread::Builder::new()
                .spawn(move || relay(&listener, proxy_port, &flag, &shared))?;
            Ok((stop, accept, live))
        })();
        match started {
            Ok((stop, accept, live)) => Ok(Relay {
                socket: socket.to_owned(),
                stop,
                accept: Some(accept),
                live,
            }),
            Err(error) => {
                let _ = fs::remove_file(socket);
                Err(error)
            }
        }
    }

    pub(crate) fn socket(&self) -> &Path {
        &self.socket
    }
}

fn relay(listener: &UnixListener, proxy_port: u16, stop: &Arc<AtomicBool>, live: &Arc<Live>) {
    while !stop.load(Ordering::SeqCst) {
        let client = match listener.accept() {
            Ok((client, _)) => client,
            Err(_) => {
                thread::sleep(Duration::from_millis(10));
                continue;
            }
        };
        if client.set_nonblocking(false).is_err() {
            continue;
        }
        if live.count.fetch_add(1, Ordering::SeqCst) >= RELAYED {
            live.count.fetch_sub(1, Ordering::SeqCst);
            drop(client);
            // A child that only reconnects must not keep this thread busy.
            thread::sleep(Duration::from_millis(10));
            continue;
        }
        let slot = Slot {
            live: live.clone(),
            id: live.next.fetch_add(1, Ordering::SeqCst),
        };
        let stop = stop.clone();
        // If spawning fails, dropping the closure closes the client and gives back the slot.
        let _ = thread::Builder::new().spawn(move || {
            let Ok(proxy) = TcpStream::connect((Ipv4Addr::LOCALHOST, proxy_port)) else {
                return;
            };
            let (Ok(client_twin), Ok(proxy_twin)) = (client.try_clone(), proxy.try_clone()) else {
                return;
            };
            slot.live
                .sockets
                .lock()
                .unwrap()
                .insert(slot.id, (client_twin, proxy_twin));
            // A relay dropped while this connected has closed the others already.
            if stop.load(Ordering::SeqCst) {
                slot.live.close();
            }
            copy_both_ways(client, proxy);
            drop(slot);
        });
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(accept) = self.accept.take() {
            let _ = accept.join();
        }
        self.live.close();
        let _ = fs::remove_file(&self.socket);
    }
}

const KEYCTL_JOIN_SESSION_KEYRING: libc::c_int = 1;
const CREATE_RULESET_VERSION: u32 = 1;
const ACCESS_FS_EXECUTE: u64 = 1;
const RULE_PATH_BENEATH: libc::c_int = 1;

#[repr(C)]
struct RulesetAttr {
    handled_access_fs: u64,
}

#[repr(C, packed)]
struct PathBeneathAttr {
    allowed_access: u64,
    parent_fd: i32,
}

/// The starter a launch may use: never one without Landlock, never none (VL1.3c).
pub(crate) fn starter_for(
    landlock: i64,
    starter: Option<PathBuf>,
) -> voice_core::error::Result<PathBuf> {
    let refuse = |message: &str| voice_core::error::Error::Invalid(message.into());
    if landlock < 1 {
        return Err(refuse(crate::text::LANDLOCK_MISSING));
    }
    starter.ok_or_else(|| refuse(crate::text::STARTER_MISSING))
}

/// The Landlock version this kernel offers, or 0 when it offers none (an old kernel, or Landlock
/// turned off at boot).
pub fn landlock_abi() -> i64 {
    // SAFETY: with a null attribute, size 0 and the version flag the call only reports the
    // version; it reads and writes no memory.
    let abi = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            std::ptr::null::<RulesetAttr>(),
            0usize,
            CREATE_RULESET_VERSION,
        )
    };
    abi.max(0)
}

/// From now on, this process and everything it starts may start only these files and the loader
/// each one names. Refuses, changing nothing, when Landlock is missing or a file can't be opened
/// or isn't a regular file (a rule on a folder would allow everything below it).
fn limit_execution(paths: &[&Path]) -> std::io::Result<()> {
    let mut files = Vec::new();
    for path in paths {
        if let Some(loader) = interpreter(path)? {
            files.push(loader);
        }
        files.push(path.to_path_buf());
    }
    let attr = RulesetAttr {
        handled_access_fs: ACCESS_FS_EXECUTE,
    };
    // SAFETY: attr is a live ruleset attribute of the size given.
    let ruleset = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            &attr as *const RulesetAttr,
            std::mem::size_of::<RulesetAttr>(),
            0u32,
        )
    };
    if ruleset < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: the call returned a new descriptor that nothing else owns.
    let ruleset = unsafe { OwnedFd::from_raw_fd(ruleset as libc::c_int) };
    for file in files {
        let opened = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_PATH)
            .open(&file)?;
        if !opened.metadata()?.is_file() {
            return Err(std::io::Error::other(
                "only a regular file may be allowed to start",
            ));
        }
        let rule = PathBeneathAttr {
            allowed_access: ACCESS_FS_EXECUTE,
            parent_fd: opened.as_raw_fd(),
        };
        // SAFETY: both descriptors are live and rule is a path-beneath attribute.
        if unsafe {
            libc::syscall(
                libc::SYS_landlock_add_rule,
                ruleset.as_raw_fd(),
                RULE_PATH_BENEATH,
                &rule as *const PathBeneathAttr,
                0u32,
            )
        } != 0
        {
            return Err(std::io::Error::last_os_error());
        }
    }
    // SAFETY: prctl with these integer arguments only sets this thread's no-new-privileges bit.
    let (on, unused) = (1 as libc::c_ulong, 0 as libc::c_ulong);
    if unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, on, unused, unused, unused) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: ruleset is a live Landlock ruleset descriptor.
    if unsafe { libc::syscall(libc::SYS_landlock_restrict_self, ruleset.as_raw_fd(), 0u32) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[repr(C)]
struct SockFilter {
    code: u16,
    jt: u8,
    jf: u8,
    k: u32,
}

#[repr(C)]
struct SockFprog {
    len: libc::c_ushort,
    filter: *const SockFilter,
}

#[cfg(target_arch = "x86_64")]
const AUDIT_ARCH: u32 = 0xC000_003E;
#[cfg(target_arch = "aarch64")]
const AUDIT_ARCH: u32 = 0xC000_00B7;

/// The seccomp filter the starter sets last (VL1.3c): `keyctl`, `add_key` and `request_key`
/// fail with `EPERM`, and so do a kernel crypto socket (`socket(AF_ALG, …)`, which takes a key by
/// serial number), io_uring (whose own socket operation makes one without `socket`) and every
/// call made through another system-call table (32-bit calls, x32), where these have other
/// numbers; everything else is allowed. Inside the sandbox the person's
/// own keyrings stay reachable by serial number (VL1.3c's Verifier measured listing, reading,
/// planting and unlinking through `keyctl`, and reading through `AF_ALG`), which Seatbelt never
/// allows.
pub fn keyring_filter() -> Vec<(u16, u8, u8, u32)> {
    const LOAD: u16 = 0x20; // BPF_LD | BPF_W | BPF_ABS
    const EQUAL: u16 = 0x15; // BPF_JMP | BPF_JEQ | BPF_K
    const AT_LEAST: u16 = 0x35; // BPF_JMP | BPF_JGE | BPF_K
    const RETURN: u16 = 0x06; // BPF_RET | BPF_K
    let call = |number: libc::c_long| number as u32;
    // A jump skips that many instructions; the last two are allow (13) and refuse (14).
    vec![
        (LOAD, 0, 0, 4), // seccomp_data.arch
        (EQUAL, 0, 12, AUDIT_ARCH),
        (LOAD, 0, 0, 0), // seccomp_data.nr
        (AT_LEAST, 10, 0, 0x4000_0000),
        (EQUAL, 9, 0, call(libc::SYS_keyctl)),
        (EQUAL, 8, 0, call(libc::SYS_add_key)),
        (EQUAL, 7, 0, call(libc::SYS_request_key)),
        // io_uring makes sockets (and runs other calls) where this filter never sees them.
        (EQUAL, 6, 0, call(libc::SYS_io_uring_setup)),
        (EQUAL, 5, 0, call(libc::SYS_io_uring_enter)),
        (EQUAL, 4, 0, call(libc::SYS_io_uring_register)),
        (EQUAL, 0, 2, call(libc::SYS_socket)),
        (LOAD, 0, 0, 16), // seccomp_data.args[0]'s low half: the socket's family
        (EQUAL, 1, 0, libc::AF_ALG as u32),
        (RETURN, 0, 0, libc::SECCOMP_RET_ALLOW),
        (RETURN, 0, 0, libc::SECCOMP_RET_ERRNO | libc::EPERM as u32),
    ]
}

/// Set `keyring_filter` on this process and everything it starts. Needs no-new-privileges,
/// which `limit_execution` set.
fn deny_keyrings() -> std::io::Result<()> {
    let filter: Vec<SockFilter> = keyring_filter()
        .into_iter()
        .map(|(code, jt, jf, k)| SockFilter { code, jt, jf, k })
        .collect();
    let program = SockFprog {
        len: filter.len() as libc::c_ushort,
        filter: filter.as_ptr(),
    };
    // SAFETY: program points at filter, which lives until the call returns; the kernel copies it.
    if unsafe {
        libc::prctl(
            libc::PR_SET_SECCOMP,
            libc::SECCOMP_MODE_FILTER as libc::c_ulong,
            &program as *const SockFprog,
        )
    } != 0
    {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// The loader a 64-bit little-endian ELF names (its `PT_INTERP`), which the kernel opens to start
/// it and Landlock checks like the program; `None` for a static program or anything not ELF (a
/// script's interpreter is allowed by name instead).
pub fn interpreter(path: &Path) -> std::io::Result<Option<PathBuf>> {
    let bad = || std::io::Error::other("not a program Voice can start");
    let mut file = File::open(path)?;
    let mut header = [0u8; 64];
    if file.read_exact(&mut header).is_err() || header[..4] != *b"\x7fELF" {
        return Ok(None);
    }
    if header[4] != 2 || header[5] != 1 {
        return Err(bad());
    }
    let u64_at =
        |bytes: &[u8], at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
    let table = u64_at(&header, 32);
    let size = u64::from(u16::from_le_bytes([header[54], header[55]]));
    let count = u64::from(u16::from_le_bytes([header[56], header[57]]));
    if size < 56 {
        return Err(bad());
    }
    for index in 0..count {
        let mut entry = [0u8; 56];
        file.seek(SeekFrom::Start(
            table.checked_add(index * size).ok_or_else(bad)?,
        ))?;
        file.read_exact(&mut entry)?;
        if u32::from_le_bytes(entry[..4].try_into().unwrap()) != 3 {
            continue;
        }
        let (at, length) = (u64_at(&entry, 8), u64_at(&entry, 32));
        if !(2..=4096).contains(&length) {
            return Err(bad());
        }
        let mut name = vec![0u8; length as usize];
        file.seek(SeekFrom::Start(at))?;
        file.read_exact(&mut name)?;
        if name.pop() != Some(0) || name.contains(&0) || name.first() != Some(&b'/') {
            return Err(bad());
        }
        return Ok(Some(PathBuf::from(OsString::from_vec(name))));
    }
    Ok(None)
}

/// Whether the path is a regular file someone may run (bubblewrap, the starter).
pub(crate) fn runnable(path: &Path) -> bool {
    fs::metadata(path)
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

/// A 64-bit little-endian ELF executable or shared object for this computer's machine.
pub(crate) fn native_elf(header: &[u8; 20]) -> bool {
    let machine = if cfg!(target_arch = "x86_64") {
        Some(62)
    } else if cfg!(target_arch = "aarch64") {
        Some(183)
    } else {
        None
    };
    header[..4] == *b"\x7fELF"
        && header[4] == 2
        && header[5] == 1
        && header[6] == 1
        && matches!(u16::from_le_bytes([header[16], header[17]]), 2 | 3)
        && machine == Some(u16::from_le_bytes([header[18], header[19]]))
}

/// Whether the path has an extended POSIX access list (or a default one, which a folder hands to
/// what is made in it), without following a final link. Linux keeps no attribute for a list that
/// only repeats the mode bits.
pub fn has_acl(path: &Path) -> std::io::Result<bool> {
    let path = CString::new(path.as_os_str().as_bytes())?;
    for name in [c"system.posix_acl_access", c"system.posix_acl_default"] {
        // SAFETY: path and name are live, null-terminated strings; a null buffer with size 0
        // asks only for the attribute's size and writes nothing.
        let size =
            unsafe { libc::lgetxattr(path.as_ptr(), name.as_ptr(), std::ptr::null_mut(), 0) };
        if size >= 0 {
            return Ok(true);
        }
        let error = std::io::Error::last_os_error();
        match error.raw_os_error() {
            Some(libc::ENODATA | libc::ENOTSUP) => (),
            Some(libc::ENOENT) => return Ok(false),
            _ => return Err(error),
        }
    }
    Ok(false)
}

/// Remove the path's POSIX access and default lists, without following a final link.
pub(crate) fn clear_acl(path: &Path) -> std::io::Result<()> {
    let path = CString::new(path.as_os_str().as_bytes())?;
    for name in [c"system.posix_acl_access", c"system.posix_acl_default"] {
        // SAFETY: path and name are live, null-terminated strings.
        if unsafe { libc::lremovexattr(path.as_ptr(), name.as_ptr()) } != 0 {
            let error = std::io::Error::last_os_error();
            if !matches!(error.raw_os_error(), Some(libc::ENODATA | libc::ENOTSUP)) {
                return Err(error);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callback_arguments_follow_the_bridge_and_precede_the_program() {
        for callback in [None, Some(Path::new("/r/c.sock"))] {
            let arguments = start_arguments(
                Path::new("/s"),
                Path::new("/p"),
                Path::new("/r"),
                false,
                Some((4321, Path::new("/r/e.sock"))),
                callback,
            );
            let mut expected = vec!["/s", "--bridge", "4321", "/r/e.sock"];
            if callback.is_some() {
                expected.extend(["--callback", "/r/c.sock"]);
            }
            expected.extend(["--", "/p"]);
            assert_eq!(
                arguments,
                expected.into_iter().map(OsString::from).collect::<Vec<_>>()
            );
            let parsed = parse_start(&arguments[1..]).unwrap();
            assert_eq!(parsed.callback, callback);
        }
        for bad in [
            &["--callback", "/s", "--callback", "/t", "--", "/p"][..],
            &["--callback", "relative", "--", "/p"],
            &["--callback"],
            &["--callback", "--", "/p"],
        ] {
            let words: Vec<_> = bad.iter().map(OsString::from).collect();
            assert!(parse_start(&words).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn console_profiles_are_not_password_or_key_masks() {
        let scratch = Scratch::new("anthropic");
        for name in [
            "configs/default.json",
            "credentials/default.json",
            "active_config",
        ] {
            scratch.file(&format!("profile/anthropic/{name}"));
        }
        assert_eq!(
            masks(
                &[&scratch.0.join("profile")],
                &scratch.0.join("profile/.credentials.json")
            )
            .unwrap(),
            vec![]
        );
    }

    // Malformed messages exercise descriptor cleanup as well as validation.
    fn send_descriptor_bytes(stream: &UnixStream, bytes: &[u8], descriptors: &[libc::c_int]) {
        let mut iov = libc::iovec {
            iov_base: bytes.as_ptr().cast_mut().cast(),
            iov_len: bytes.len(),
        };
        let mut control = [0u64; 64];
        // SAFETY: zero is a valid empty msghdr; every pointer below names a live, sized buffer.
        unsafe {
            let mut message: libc::msghdr = std::mem::zeroed();
            message.msg_iov = &mut iov;
            message.msg_iovlen = 1;
            if !descriptors.is_empty() {
                let size = std::mem::size_of_val(descriptors);
                message.msg_control = control.as_mut_ptr().cast();
                message.msg_controllen = libc::CMSG_SPACE(size as u32) as usize;
                assert!(message.msg_controllen <= std::mem::size_of_val(&control));
                let header = libc::CMSG_FIRSTHDR(&message);
                (*header).cmsg_level = libc::SOL_SOCKET;
                (*header).cmsg_type = libc::SCM_RIGHTS;
                (*header).cmsg_len = libc::CMSG_LEN(size as u32) as usize;
                std::ptr::copy_nonoverlapping(
                    descriptors.as_ptr().cast::<u8>(),
                    libc::CMSG_DATA(header),
                    size,
                );
            }
            assert_eq!(
                libc::sendmsg(stream.as_raw_fd(), &message, libc::MSG_NOSIGNAL),
                bytes.len() as isize
            );
        }
    }

    #[test]
    fn callback_ports_must_be_in_a_valid_kernel_ephemeral_range() {
        assert_eq!(parse_port_range("32768\t60999\n"), Some((32768, 60999)));
        assert_eq!(parse_port_range("1024 65535"), Some((1024, 65535)));
        assert_eq!(parse_port_range("40000 40000"), Some((40000, 40000)));
        for bad in [
            "",
            "1",
            "80 90",
            "60999 32768",
            "32768 70000",
            "a b",
            "32768 60999 61000",
        ] {
            assert_eq!(parse_port_range(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_passed_unix_stream_copies_bytes_both_ways() {
        let (send, receive) = UnixStream::pair().unwrap();
        let (passed, mut twin) = UnixStream::pair().unwrap();
        send_stream(&send, &passed).unwrap();
        let mut received = receive_stream(&receive).unwrap();
        drop(passed);
        // SAFETY: F_GETFD only reads flags on the live descriptor.
        assert_ne!(
            unsafe { libc::fcntl(received.as_raw_fd(), libc::F_GETFD) } & libc::FD_CLOEXEC,
            0
        );
        twin.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        received
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        twin.write_all(b"inward").unwrap();
        let mut bytes = [0; 6];
        received.read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes, b"inward");
        received.write_all(b"return").unwrap();
        twin.read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes, b"return");
    }

    #[test]
    fn received_streams_refuse_and_close_files_and_tcp_sockets() {
        let folder = Folder::new();
        let path = folder.0.join("plain");
        let file = File::create(&path).unwrap();
        let (send, receive) = UnixStream::pair().unwrap();
        send_descriptor_bytes(&send, &[0], &[file.as_raw_fd()]);
        assert!(receive_stream(&receive).is_err());
        drop(file);
        // A unique file lets us detect a leaked received copy without counting other tests' fds.
        assert!(
            !fs::read_dir("/proc/self/fd")
                .unwrap()
                .filter_map(Result::ok)
                .any(|entry| fs::read_link(entry.path()).ok().as_ref() == Some(&path))
        );

        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        send_descriptor_bytes(&send, &[0], &[listener.as_raw_fd()]);
        assert!(receive_stream(&receive).is_err());
        drop(listener);
        assert!(TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok());

        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let connected = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut peer, _) = listener.accept().unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        send_descriptor_bytes(&send, &[0], &[connected.as_raw_fd()]);
        assert!(receive_stream(&receive).is_err());
        drop(connected);
        assert_eq!(peer.read(&mut [0]).unwrap(), 0);
    }

    #[test]
    fn received_streams_refuse_and_close_unix_datagrams() {
        let (send, receive) = UnixStream::pair().unwrap();
        let (passed, twin) = std::os::unix::net::UnixDatagram::pair().unwrap();
        send_descriptor_bytes(&send, &[0], &[passed.as_raw_fd()]);
        assert!(receive_stream(&receive).is_err());
        drop(passed);
        assert_eq!(
            twin.send(b"x").unwrap_err().kind(),
            io::ErrorKind::ConnectionRefused
        );
    }

    #[test]
    fn received_streams_refuse_and_close_wrong_descriptor_counts_and_payloads() {
        for (count, bytes) in [(0, vec![0]), (2, vec![0]), (64, vec![0]), (1, vec![0, 0])] {
            let (send, receive) = UnixStream::pair().unwrap();
            let (passed, mut twin) = UnixStream::pair().unwrap();
            twin.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            send_descriptor_bytes(&send, &bytes, &vec![passed.as_raw_fd(); count]);
            assert!(
                receive_stream(&receive).is_err(),
                "{count} descriptors, {bytes:?}"
            );
            drop(passed);
            assert_eq!(
                twin.read(&mut [0]).unwrap(),
                0,
                "a received descriptor leaked"
            );
        }
    }

    #[test]
    fn received_ports_refuse_privileged_and_short_messages() {
        for bytes in [80u16.to_be_bytes().to_vec(), vec![1]] {
            let (mut send, receive) = UnixStream::pair().unwrap();
            send.write_all(&bytes).unwrap();
            drop(send);
            assert!(receive_port(&receive).is_err());
        }
    }

    fn unused_port() -> u16 {
        TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    }

    #[test]
    fn callback_forwards_two_browser_connections_and_removes_its_name() {
        let folder = Folder::new();
        let socket = folder.0.join(callback_socket_name());
        let callback = Callback::start(&socket).unwrap();
        assert_eq!(callback.socket(), socket);
        assert_eq!(
            fs::metadata(&socket).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let port = unused_port();
        let stand_in = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let inside_port = stand_in.local_addr().unwrap().port();
        let path = socket.clone();
        let fake = thread::spawn(move || {
            let channel = through_folder(&path, |short| UnixStream::connect(short)).unwrap();
            assert_eq!(receive_port(&channel).unwrap(), port);
            while let Ok(outside) = receive_stream(&channel) {
                let inside = TcpStream::connect((Ipv4Addr::LOCALHOST, inside_port)).unwrap();
                thread::spawn(move || copy_both_ways(outside, inside));
            }
        });
        callback.open(port, Duration::from_secs(2)).unwrap();
        assert!(!socket.exists());
        assert!(callback.open(unused_port(), Duration::ZERO).is_err());
        for payload in [b"first callback", b"other callback"] {
            let mut outside = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
            outside
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            outside.write_all(payload).unwrap();
            outside.shutdown(Shutdown::Write).unwrap();
            let (mut inside, _) = stand_in.accept().unwrap();
            inside
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut bytes = Vec::new();
            inside.read_to_end(&mut bytes).unwrap();
            assert_eq!(bytes, payload);
            inside.write_all(b"reply").unwrap();
            drop(inside);
            bytes.clear();
            outside.read_to_end(&mut bytes).unwrap();
            assert_eq!(bytes, b"reply");
        }
        drop(callback);
        fake.join().unwrap();
        assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err());
    }

    #[test]
    fn callbacks_refuse_ports_outside_the_ephemeral_range_before_binding() {
        let folder = Folder::new();
        let socket = folder.0.join(callback_socket_name());
        let callback = Callback::start(&socket).unwrap();
        assert_ne!(
            callback.open(80, Duration::ZERO).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        drop(callback);
        let (low, high) = ephemeral_ports().unwrap();
        // Hold an unused port outside the range until just before the attempted open.
        let free = (1024..=u16::MAX)
            .filter(|port| !(low..=high).contains(port))
            .find_map(|port| TcpListener::bind((Ipv4Addr::LOCALHOST, port)).ok())
            .expect("the test needs a free unprivileged port outside the ephemeral range");
        let port = free.local_addr().unwrap().port();
        drop(free);
        let callback = Callback::start(&socket).unwrap();
        // Without range validation, a successful bind would reach the bridge wait and time out.
        assert_eq!(
            callback.open(port, Duration::ZERO).unwrap_err().kind(),
            io::ErrorKind::Other
        );
        assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err());
        assert!(TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok());
        assert!(callback.open(unused_port(), Duration::ZERO).is_err());
    }

    #[test]
    fn callbacks_refuse_busy_ports_and_release_the_port_after_timeout() {
        let folder = Folder::new();
        let socket = folder.0.join(callback_socket_name());
        let callback = Callback::start(&socket).unwrap();
        let busy = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        assert!(
            callback
                .open(busy.local_addr().unwrap().port(), Duration::ZERO)
                .is_err()
        );
        drop(callback);
        let callback = Callback::start(&socket).unwrap();
        let port = unused_port();
        let start = Instant::now();
        let error = callback.open(port, Duration::from_millis(200)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert!(start.elapsed() >= Duration::from_millis(200));
        assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err());
        assert!(TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok());
        drop(callback);
        assert!(!socket.exists());
    }

    #[test]
    fn dropping_an_opened_callback_closes_a_held_browser_connection_and_the_port() {
        let folder = Folder::new();
        let socket = folder.0.join(callback_socket_name());
        let callback = Callback::start(&socket).unwrap();
        let port = unused_port();
        let path = socket.clone();
        let (held_send, held_receive) = std::sync::mpsc::channel();
        let (finish_send, finish_receive) = std::sync::mpsc::channel();
        let fake = thread::spawn(move || {
            let channel = through_folder(&path, |short| UnixStream::connect(short)).unwrap();
            assert_eq!(receive_port(&channel).unwrap(), port);
            let held = receive_stream(&channel).unwrap();
            held_send.send(()).unwrap();
            finish_receive.recv().unwrap();
            drop(held);
        });
        callback.open(port, Duration::from_secs(2)).unwrap();
        let mut outside = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        outside
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        held_receive.recv_timeout(Duration::from_secs(2)).unwrap();
        drop(callback);
        assert_eq!(outside.read(&mut [0]).unwrap(), 0);
        assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err());
        assert!(TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok());
        finish_send.send(()).unwrap();
        fake.join().unwrap();
    }

    #[test]
    fn dropping_an_unopened_callback_removes_the_socket() {
        let folder = Folder::new();
        let socket = folder.0.join(callback_socket_name());
        let callback = Callback::start(&socket).unwrap();
        assert!(socket.exists());
        drop(callback);
        assert!(!socket.exists());
    }

    fn header(class: u8, data: u8, kind: u16, machine: u16) -> [u8; 20] {
        let mut header = [0; 20];
        header[..4].copy_from_slice(b"\x7fELF");
        header[4] = class;
        header[5] = data;
        header[6] = 1;
        header[16..18].copy_from_slice(&kind.to_le_bytes());
        header[18..20].copy_from_slice(&machine.to_le_bytes());
        header
    }

    #[test]
    fn elf_must_be_64_bit_little_endian_runnable_and_this_machine() {
        let (own, other) = if cfg!(target_arch = "x86_64") {
            (62, 183)
        } else {
            (183, 62)
        };
        assert!(native_elf(&header(2, 1, 2, own)));
        assert!(native_elf(&header(2, 1, 3, own)));
        assert!(!native_elf(&header(2, 1, 2, other)));
        assert!(!native_elf(&header(1, 1, 2, own)));
        assert!(!native_elf(&header(2, 2, 2, own)));
        assert!(!native_elf(&header(2, 1, 1, own)));
        let mut version = header(2, 1, 2, own);
        version[6] = 0;
        assert!(!native_elf(&version));
        let mut magic = header(2, 1, 2, own);
        magic[0] = 0;
        assert!(!native_elf(&magic));
    }

    struct Scratch(PathBuf);
    impl Scratch {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "voice-masks-{name}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn file(&self, relative: &str) -> PathBuf {
            let path = self.0.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "invented decoy").unwrap();
            path
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ =
                fs::set_permissions(self.0.join("run/locked"), fs::Permissions::from_mode(0o700));
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn masks_cover_every_denied_name_and_sequence_but_the_profiles_own_login() {
        let scratch = Scratch::new("cover");
        let (profile, run) = (scratch.0.join("profile"), scratch.0.join("run"));
        let kept = scratch.file("profile/.credentials.json");
        scratch.file("profile/notes.md");
        scratch.file("profile/projects/x/.env.local");
        scratch.file("run/.ssh/id_decoy");
        scratch.file("run/.ssh/inner/.aws/config");
        scratch.file("run/server.PEM");
        scratch.file("run/.credentials.json");
        scratch.file("run/.config/gh/hosts.yml");
        scratch.file("run/.config/other/settings.json");
        scratch.file("run/Library/Keychains/login.keychain");
        scratch.file("run/plain.txt");
        let found = masks(&[&profile, &run], &kept).unwrap();
        // Each folder's own entries in name order, then the folders below it.
        assert_eq!(
            found,
            [
                Mask::File(profile.join("projects/x/.env.local")),
                Mask::File(run.join(".credentials.json")),
                Mask::Folder(run.join(".ssh")),
                Mask::File(run.join("server.PEM")),
                Mask::Folder(run.join(".config/gh")),
                Mask::Folder(run.join("Library/Keychains")),
            ]
        );
    }

    #[test]
    fn a_folder_named_like_the_login_is_masked_even_in_the_profile() {
        let scratch = Scratch::new("login-folder");
        let profile = scratch.0.join("profile");
        scratch.file("profile/.credentials.json/inside");
        let kept = profile.join(".credentials.json");
        assert_eq!(
            masks(&[&profile], &kept).unwrap(),
            [Mask::Folder(kept.clone())]
        );
    }

    #[test]
    fn a_sequence_may_begin_in_the_folders_own_path() {
        let scratch = Scratch::new("sequence");
        let run = scratch.0.join(".docker");
        scratch.file(".docker/config.json");
        assert_eq!(
            masks(&[&run], Path::new("/nowhere")).unwrap(),
            [Mask::File(run.join("config.json"))]
        );
    }

    #[test]
    fn masks_refuse_a_link_with_a_denied_name_and_never_follow_another() {
        let scratch = Scratch::new("links");
        let run = scratch.0.join("run");
        scratch.file("outside/.ssh/id_decoy");
        fs::create_dir(&run).unwrap();
        std::os::unix::fs::symlink(scratch.0.join("outside"), run.join("plain")).unwrap();
        assert_eq!(masks(&[&run], Path::new("/nowhere")).unwrap(), []);
        std::os::unix::fs::symlink(scratch.0.join("outside/.ssh"), run.join(".ssh")).unwrap();
        assert!(matches!(
            masks(&[&run], Path::new("/nowhere")),
            Err(MaskError::Link(link)) if link == run.join(".ssh")
        ));
    }

    #[test]
    fn an_entry_gone_since_the_folder_was_listed_is_not_a_failure() {
        let scratch = Scratch::new("churn");
        let run = scratch.0.join("run");
        scratch.file("run/server.pem");
        let stop = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let mut n = 0u64;
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    let file = run.join(format!("tmp.{}", n % 64));
                    let folder = run.join(format!("dir.{}", n % 64));
                    let _ = fs::write(&file, "x");
                    let _ = fs::create_dir(&folder);
                    let _ = fs::remove_file(&file);
                    let _ = fs::remove_dir(&folder);
                    n += 1;
                }
            });
            for _ in 0..300 {
                let found = masks(&[&run], Path::new("/nowhere"));
                let ok =
                    matches!(&found, Ok(found) if found == &[Mask::File(run.join("server.pem"))]);
                // Stop the churn before a failing assert, so the scope's join can't hang.
                stop.store(!ok, std::sync::atomic::Ordering::Relaxed);
                assert!(ok, "{found:?}");
            }
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        });
    }

    #[test]
    fn masks_refuse_when_a_folder_cant_be_read() {
        let scratch = Scratch::new("unreadable");
        let run = scratch.0.join("run");
        scratch.file("run/locked/a.txt");
        fs::set_permissions(run.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_dir(run.join("locked")).is_ok() {
            eprintln!("masks: skipped, this account reads a mode-000 folder (root)");
            return;
        }
        assert!(matches!(
            masks(&[&run], Path::new("/nowhere")),
            Err(MaskError::Scan)
        ));
        assert!(matches!(
            masks(&[&scratch.0.join("missing")], Path::new("/nowhere")),
            Err(MaskError::Scan)
        ));
    }

    #[test]
    fn masks_sit_over_the_writable_folders_and_under_the_program_and_root_remount() {
        let (program, profile, run) = (
            Path::new("/opt/claude"),
            Path::new("/p/profile"),
            Path::new("/p/run"),
        );
        let found = [
            Mask::Folder(run.join(".ssh")),
            Mask::File(run.join("server.pem")),
        ];
        let arguments = bwrap_arguments(
            program,
            Path::new("/opt/start"),
            profile,
            run,
            false,
            &found,
            |_| false,
        );
        let text: Vec<&str> = arguments.iter().map(|a| a.to_str().unwrap()).collect();
        let at = |window: &[&str]| {
            text.windows(window.len())
                .position(|w| w == window)
                .unwrap_or_else(|| panic!("{window:?} not in {text:?}"))
        };
        let run_bind = at(&["--bind", "/p/run", "/p/run"]);
        let folder = at(&["--tmpfs", "/p/run/.ssh", "--remount-ro", "/p/run/.ssh"]);
        let file = at(&["--ro-bind", "/dev/null", "/p/run/server.pem"]);
        let program_bind = at(&["--ro-bind", "/opt/claude", "/opt/claude"]);
        let root = at(&["--remount-ro", "/"]);
        assert!(run_bind < folder && folder < file && file < program_bind && program_bind < root);
        let none = bwrap_arguments(
            program,
            Path::new("/opt/start"),
            profile,
            run,
            false,
            &[],
            |_| false,
        );
        assert_eq!(none.len() + 7, arguments.len());
    }

    /// A 64-bit little-endian ELF with one program header of the given type and contents.
    fn elf_with(kind: u32, contents: &[u8]) -> Vec<u8> {
        let mut bytes = header(2, 1, 2, 62).to_vec();
        bytes.resize(64, 0);
        bytes[32..40].copy_from_slice(&64u64.to_le_bytes());
        bytes[54..56].copy_from_slice(&56u16.to_le_bytes());
        bytes[56..58].copy_from_slice(&1u16.to_le_bytes());
        let mut entry = [0u8; 56];
        entry[..4].copy_from_slice(&kind.to_le_bytes());
        entry[8..16].copy_from_slice(&120u64.to_le_bytes());
        entry[32..40].copy_from_slice(&(contents.len() as u64).to_le_bytes());
        bytes.extend(entry);
        bytes.extend(contents);
        bytes
    }

    #[test]
    fn the_loader_is_read_from_the_programs_interpreter_header() {
        let scratch = Scratch::new("loader");
        let path = scratch.0.join("program");
        let read = |bytes: &[u8]| {
            fs::write(&path, bytes).unwrap();
            interpreter(&path)
        };
        assert_eq!(
            read(&elf_with(3, b"/lib/ld-invented.so\0")).unwrap(),
            Some(PathBuf::from("/lib/ld-invented.so"))
        );
        // A static program, a script and a short file name no loader.
        assert_eq!(read(&elf_with(1, b"/lib/ld-invented.so\0")).unwrap(), None);
        assert_eq!(read(b"#!/bin/bash\necho invented\n").unwrap(), None);
        assert_eq!(read(b"\x7fELF").unwrap(), None);
        // A loader that isn't one absolute, null-ended name is refused, never guessed.
        for bad in [&b"/lib/ld\0x\0"[..], b"/lib/ld", b"lib/ld\0", b"\0"] {
            assert!(read(&elf_with(3, bad)).is_err(), "{bad:?}");
        }
        let mut big_endian = elf_with(3, b"/lib/ld-invented.so\0");
        big_endian[5] = 2;
        assert!(read(&big_endian).is_err());
        let mut short_entries = elf_with(3, b"/lib/ld-invented.so\0");
        short_entries[54] = 55;
        assert!(read(&short_entries).is_err());
        assert!(interpreter(&scratch.0.join("missing")).is_err());
        // The real thing: this test program names its loader, which exists.
        let own = interpreter(&std::env::current_exe().unwrap()).unwrap();
        assert!(own.is_none_or(|loader| loader.is_file()));
    }

    #[test]
    fn the_starter_takes_only_absolute_allows_then_the_program() {
        let words = |text: &[&str]| text.iter().map(OsString::from).collect::<Vec<_>>();
        let parsed = |text: &[&str]| {
            let arguments = words(text);
            parse_start(&arguments).map(|start| {
                assert_eq!(start.bridge, None);
                (
                    start
                        .allowed
                        .iter()
                        .map(|a| a.to_str().unwrap().to_owned())
                        .collect::<Vec<_>>(),
                    start
                        .program
                        .iter()
                        .map(|a| a.to_str().unwrap().to_owned())
                        .collect::<Vec<_>>(),
                )
            })
        };
        assert_eq!(
            parsed(&["--allow", "/a", "--allow", "/b", "--", "/p", "--allow", "x"]),
            Some((
                vec!["/a".into(), "/b".into()],
                vec!["/p".into(), "--allow".into(), "x".into()]
            ))
        );
        assert_eq!(parsed(&["--", "/p"]), Some((vec![], vec!["/p".into()])));
        for bad in [
            &[][..],
            &["/p"],
            &["--"],
            &["--", "p"],
            &["--allow", "a", "--", "/p"],
            &["--allow", "/a"],
            &["--other", "/a", "--", "/p"],
        ] {
            assert_eq!(parsed(bad), None, "{bad:?}");
        }
        assert!(
            start(&words(&["--", "relative"]))
                .to_string()
                .starts_with("usage")
        );
    }

    #[test]
    fn the_starter_takes_one_bridge_with_a_plain_port_and_an_absolute_socket() {
        let words = |text: &[&str]| text.iter().map(OsString::from).collect::<Vec<_>>();
        let bridge = |text: &[&str]| {
            let arguments = words(text);
            parse_start(&arguments).map(|start| {
                (
                    start.bridge.map(|(port, socket)| (port, socket.to_owned())),
                    start.allowed.len(),
                    start.program.len(),
                )
            })
        };
        assert_eq!(
            bridge(&[
                "--allow",
                "/a",
                "--bridge",
                "8080",
                "/r/e.sock",
                "--",
                "/p",
                "x"
            ]),
            Some((Some((8080, PathBuf::from("/r/e.sock"))), 1, 2))
        );
        assert_eq!(
            bridge(&["--bridge", "65535", "/s", "--", "/p"]),
            Some((Some((65535, PathBuf::from("/s"))), 0, 1))
        );
        assert_eq!(
            bridge(&["--bridge", "1", "/s", "--", "/p"])
                .unwrap()
                .0
                .unwrap()
                .0,
            1
        );
        for bad in [
            &["--bridge", "0", "/s", "--", "/p"][..],
            &["--bridge", "65536", "/s", "--", "/p"],
            &["--bridge", "080", "/s", "--", "/p"],
            &["--bridge", "+80", "/s", "--", "/p"],
            &["--bridge", "", "/s", "--", "/p"],
            &["--bridge", "80", "s", "--", "/p"],
            &["--bridge", "80", "--", "/p"],
            &["--bridge", "80", "/s", "--bridge", "81", "/t", "--", "/p"],
        ] {
            assert_eq!(bridge(bad), None, "{bad:?}");
        }
        let socket = Path::new("/home/someone/app/runs/1-2-3/egress-1-0.sock");
        assert_eq!(
            start_arguments(
                Path::new("/s"),
                Path::new("/p"),
                Path::new("/r"),
                false,
                Some((4321, socket)),
                None
            ),
            words(&[
                "/s",
                "--bridge",
                "4321",
                "/home/someone/app/runs/1-2-3/egress-1-0.sock",
                "--",
                "/p"
            ])
        );
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "voice-relay-test-{}-{}",
                std::process::id(),
                SOCKETS.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            Folder(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A stand-in proxy that echoes each connection and counts them.
    fn echo() -> (u16, Arc<AtomicUsize>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                seen.fetch_add(1, Ordering::SeqCst);
                thread::spawn(move || {
                    let mut reader = stream.try_clone().unwrap();
                    let _ = io::copy(&mut reader, &mut stream);
                });
            }
        });
        (port, count)
    }

    fn timed(socket: &Path) -> UnixStream {
        let client = UnixStream::connect(socket).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        client
    }

    #[test]
    fn the_relay_copies_to_the_proxy_through_a_private_socket_and_removes_it() {
        let folder = Folder::new();
        let (port, _) = echo();
        let socket = folder.0.join(egress_socket_name());
        let relay = Relay::start(&socket, port).unwrap();
        assert_eq!(relay.socket(), socket);
        let mode = fs::symlink_metadata(&socket).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let mut client = timed(&socket);
        client
            .write_all(b"CONNECT example.com:443 HTTP/1.1\r\n\r\n")
            .unwrap();
        client.shutdown(Shutdown::Write).unwrap();
        let mut back = Vec::new();
        client.read_to_end(&mut back).unwrap();
        assert_eq!(back, b"CONNECT example.com:443 HTTP/1.1\r\n\r\n");
        // A second relay can't take a name in use.
        assert!(Relay::start(&socket, port).is_err());
        assert!(socket.exists());
        drop(relay);
        assert!(!socket.exists());
        assert_ne!(egress_socket_name(), egress_socket_name());
    }

    #[test]
    fn the_relay_never_changes_the_mode_of_what_a_link_names() {
        let folder = Folder::new();
        let handle = File::open(&folder.0).unwrap();
        // A file, and another socket: a link to either must be refused and leave it as it was.
        let file = folder.0.join("outside");
        fs::write(&file, "invented").unwrap();
        let other = folder.0.join("other.sock");
        let _listener = UnixListener::bind(&other).unwrap();
        for (target, link) in [(&file, "to-file.sock"), (&other, "to-socket.sock")] {
            fs::set_permissions(target, fs::Permissions::from_mode(0o644)).unwrap();
            std::os::unix::fs::symlink(target, folder.0.join(link)).unwrap();
            assert!(private_socket(&handle, OsStr::new(link)).is_err(), "{link}");
            let mode = fs::metadata(target).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o644, "{link}");
        }
    }

    /// Fills every slot with a held connection, each checked to have reached the proxy.
    fn fill(socket: &Path) -> Vec<UnixStream> {
        (0..RELAYED)
            .map(|_| {
                let mut client = timed(socket);
                client.write_all(b"x").unwrap();
                let mut byte = [0];
                client.read_exact(&mut byte).unwrap();
                client
            })
            .collect()
    }

    #[test]
    fn the_relay_closes_a_connection_past_its_cap_and_gives_a_slot_back() {
        let folder = Folder::new();
        let (port, count) = echo();
        let socket = folder.0.join(egress_socket_name());
        let _relay = Relay::start(&socket, port).unwrap();
        let mut held = fill(&socket);
        assert_eq!(count.load(Ordering::SeqCst), RELAYED);
        let mut extra = timed(&socket);
        let mut rest = Vec::new();
        assert_eq!(extra.read_to_end(&mut rest).unwrap(), 0);
        assert_eq!(count.load(Ordering::SeqCst), RELAYED);
        // One ends, and its slot comes back.
        let ended = held.pop().unwrap();
        ended.shutdown(Shutdown::Both).unwrap();
        drop(ended);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            let mut again = timed(&socket);
            let mut byte = [0];
            if again.write_all(b"y").is_ok() && again.read_exact(&mut byte).is_ok() {
                assert_eq!(&byte, b"y");
                break;
            }
            assert!(std::time::Instant::now() < deadline, "no slot came back");
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(count.load(Ordering::SeqCst), RELAYED + 1);
    }

    #[test]
    fn dropping_the_relay_closes_held_connections_even_with_its_name_replaced() {
        let folder = Folder::new();
        let (port, _) = echo();
        let socket = folder.0.join(egress_socket_name());
        let relay = Relay::start(&socket, port).unwrap();
        let mut held = fill(&socket);
        // What a child could do to the name: a folder, so no connection can wake the relay.
        fs::remove_file(&socket).unwrap();
        fs::create_dir(&socket).unwrap();
        let started = std::time::Instant::now();
        drop(relay);
        assert!(started.elapsed() < Duration::from_secs(2));
        for client in &mut held {
            let mut rest = Vec::new();
            assert_eq!(client.read_to_end(&mut rest).unwrap(), 0);
        }
    }

    #[test]
    fn a_launch_needs_landlock_then_the_starter() {
        let refused = |result: voice_core::error::Result<PathBuf>, message: &str| {
            assert!(
                matches!(result, Err(voice_core::error::Error::Invalid(found)) if found == message)
            );
        };
        let starter = || Some(PathBuf::from("/opt/invented/voice-sandbox-start"));
        refused(starter_for(0, starter()), crate::text::LANDLOCK_MISSING);
        refused(starter_for(0, None), crate::text::LANDLOCK_MISSING);
        refused(starter_for(1, None), crate::text::STARTER_MISSING);
        assert_eq!(starter_for(1, starter()).unwrap(), starter().unwrap());
    }

    /// Runs the filter as the kernel would, for one call.
    fn verdict(filter: &[(u16, u8, u8, u32)], arch: u32, number: u32, first: u32) -> u32 {
        let (mut at, mut accumulator) = (0usize, 0u32);
        loop {
            let (code, jt, jf, k) = filter[at];
            at += 1;
            match code {
                0x20 => {
                    accumulator = match k {
                        0 => number,
                        4 => arch,
                        16 => first,
                        other => panic!("unexpected offset {other}"),
                    }
                }
                0x15 => at += usize::from(if accumulator == k { jt } else { jf }),
                0x35 => at += usize::from(if accumulator >= k { jt } else { jf }),
                0x06 => return k,
                other => panic!("unexpected instruction {other:#x}"),
            }
        }
    }

    #[test]
    fn the_keyring_filter_refuses_only_the_keyring_calls_crypto_sockets_and_other_tables() {
        let filter = keyring_filter();
        let refused = libc::SECCOMP_RET_ERRNO | libc::EPERM as u32;
        let alg = libc::AF_ALG as u32;
        for call in [
            libc::SYS_keyctl,
            libc::SYS_add_key,
            libc::SYS_request_key,
            libc::SYS_io_uring_setup,
            libc::SYS_io_uring_enter,
            libc::SYS_io_uring_register,
        ] {
            assert_eq!(verdict(&filter, AUDIT_ARCH, call as u32, 0), refused);
        }
        let socket = libc::SYS_socket as u32;
        assert_eq!(verdict(&filter, AUDIT_ARCH, socket, alg), refused);
        for family in [
            libc::AF_UNIX,
            libc::AF_INET,
            libc::AF_INET6,
            libc::AF_NETLINK,
        ] {
            assert_eq!(
                verdict(&filter, AUDIT_ARCH, socket, family as u32),
                libc::SECCOMP_RET_ALLOW
            );
        }
        // Only a socket's first argument counts: other calls pass whatever theirs is.
        for call in [
            libc::SYS_read,
            libc::SYS_execve,
            libc::SYS_openat,
            libc::SYS_close_range,
        ] {
            for first in [0, alg] {
                assert_eq!(
                    verdict(&filter, AUDIT_ARCH, call as u32, first),
                    libc::SECCOMP_RET_ALLOW
                );
            }
        }
        assert_eq!(verdict(&filter, AUDIT_ARCH, 0x4000_0000 | 250, 0), refused);
        assert_eq!(verdict(&filter, 0x4000_0003, 0, 0), refused);
    }

    #[test]
    fn runnable_must_be_a_file_someone_may_run() {
        let folder = std::env::temp_dir().join(format!("voice-bwrap-ready-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("bwrap");
        fs::write(&file, "x").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!runnable(&file));
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(runnable(&file));
        assert!(!runnable(&folder));
        assert!(!runnable(&folder.join("missing")));
        fs::remove_dir_all(folder).unwrap();
    }
}
