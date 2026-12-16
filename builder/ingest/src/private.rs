//! Descriptor-relative private reads and writes: directory links are never followed.
use std::{
    ffi::{CStr, CString},
    fs::{self, File, OpenOptions, Permissions},
    io::{Read, Seek, SeekFrom, Write},
    os::{
        fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd},
        unix::{
            ffi::OsStrExt,
            fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
        },
    },
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use voice_core::error::{Error, Result};

pub const BUSY: &str = "Voice is already working on this assistant in another window. Wait for it to finish, then try again";

/// How long a refused lock is tried again: a child another thread is starting shares the lock until
/// it execs, and under heavy load that window has passed 500 ms (VF70).
const INHERITED_LOCK_GRACE: Duration = Duration::from_secs(2);

static NEXT: AtomicU64 = AtomicU64::new(0);
const DIRECTORY_FLAGS: libc::c_int =
    libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;

/// Folders above the state folder are only passed through: Voice's reader may search them but
/// not list them.
#[cfg(target_os = "macos")]
const SEARCH_FLAGS: libc::c_int = libc::O_SEARCH | libc::O_NOFOLLOW | libc::O_CLOEXEC;
#[cfg(not(target_os = "macos"))]
const SEARCH_FLAGS: libc::c_int = DIRECTORY_FLAGS;

fn io(path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        path: path.to_owned(),
        source,
    }
}

fn directory_error(path: &Path, source: std::io::Error) -> Error {
    if matches!(source.raw_os_error(), Some(libc::ELOOP | libc::ENOTDIR)) {
        Error::Invalid(format!(
            "{} is a link or not a folder: Voice writes your history only into a real folder. Move it away and try again",
            path.display()
        ))
    } else {
        io(path, source)
    }
}

fn open_directory(
    parent: &OwnedFd,
    part: &CStr,
    path: &Path,
    create: bool,
    flags: libc::c_int,
) -> Result<OwnedFd> {
    // SAFETY: parent is live and part is a terminated C string; no ownership is transferred.
    let mut fd = unsafe { libc::openat(parent.as_raw_fd(), part.as_ptr(), flags) };
    if fd < 0 {
        let source = std::io::Error::last_os_error();
        if !create || source.kind() != std::io::ErrorKind::NotFound {
            return Err(directory_error(path, source));
        }
        // SAFETY: the directory descriptor and C string remain live for this call.
        if unsafe { libc::mkdirat(parent.as_raw_fd(), part.as_ptr(), 0o700) } < 0 {
            let source = std::io::Error::last_os_error();
            if source.kind() != std::io::ErrorKind::AlreadyExists {
                return Err(directory_error(path, source));
            }
        }
        // SAFETY: parent and part remain live; flags refuse links even after mkdir races.
        fd = unsafe { libc::openat(parent.as_raw_fd(), part.as_ptr(), flags) };
        if fd < 0 {
            return Err(directory_error(path, std::io::Error::last_os_error()));
        }
    }
    // SAFETY: openat returned a fresh valid descriptor, now owned exactly once.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

struct Temporary<'a> {
    directory: &'a OwnedFd,
    name: CString,
    armed: bool,
}

impl Temporary<'_> {
    fn rename(&mut self, target: &CStr) -> std::io::Result<()> {
        // SAFETY: both names are valid C strings relative to the same live directory descriptor.
        if unsafe {
            libc::renameat(
                self.directory.as_raw_fd(),
                self.name.as_ptr(),
                self.directory.as_raw_fd(),
                target.as_ptr(),
            )
        } < 0
        {
            return Err(std::io::Error::last_os_error());
        }
        self.armed = false;
        Ok(())
    }
}

impl Drop for Temporary<'_> {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        // SAFETY: directory is borrowed for this guard's lifetime and name is a C string.
        unsafe { libc::unlinkat(self.directory.as_raw_fd(), self.name.as_ptr(), 0) };
    }
}

fn plain(name: &str, endings: &[&str]) -> bool {
    !name.contains(['/', '\0'])
        && !name.starts_with('.')
        && endings.iter().any(|ending| name.ends_with(ending))
}
pub fn validate_name(name: &str) -> Result<()> {
    if !plain(name, &[".jsonl"]) {
        return Err(Error::Invalid(
            "the file name must be a plain name ending .jsonl".into(),
        ));
    }
    Ok(())
}
pub fn validate_review_name(name: &str) -> Result<()> {
    if !plain(name, &[".tsv"]) {
        return Err(Error::Invalid(
            "the review file name must be a plain name ending .tsv".into(),
        ));
    }
    Ok(())
}
pub fn validate_json_name(name: &str) -> Result<()> {
    if !plain(name, &[".json"]) {
        return Err(Error::Invalid(
            "the file name must be a plain name ending .json".into(),
        ));
    }
    Ok(())
}
fn validate_private_name(name: &str) -> Result<()> {
    if !plain(name, &[".jsonl", ".tsv", ".json"]) {
        return Err(Error::Invalid(
            "the file name must be a plain name ending .jsonl, .json or .tsv".into(),
        ));
    }
    Ok(())
}
fn validate_folder_name(name: &str) -> Result<()> {
    if !plain(name, &[""]) || name.is_empty() {
        return Err(Error::Invalid(
            "the folder name must be a plain name".into(),
        ));
    }
    Ok(())
}
/// Split a file argument into its folder, if any, and its name: `NAME` or `FOLDER/NAME` inside the
/// member's state folder, never deeper and never a path of its own.
pub fn place(argument: &str) -> Result<(Option<&str>, &str)> {
    let wrong = || {
        Error::Invalid(format!(
            "{argument}: a file here is NAME or FOLDER/NAME inside the assistant's private folder"
        ))
    };
    match argument.split_once('/') {
        None => Ok((None, argument)),
        Some((folder, name)) => {
            validate_folder_name(folder).map_err(|_| wrong())?;
            if name.contains('/') {
                return Err(wrong());
            }
            Ok((Some(folder), name))
        }
    }
}

fn state_directory(home: &Path, slug: &str, create: bool) -> Result<(OwnedFd, PathBuf)> {
    if slug.is_empty() || slug.contains(['/', '\0']) || matches!(slug, "." | "..") {
        return Err(Error::Invalid(
            "the assistant slug must be a plain folder name".into(),
        ));
    }
    let home = fs::canonicalize(home).map_err(|e| io(home, e))?;
    let root = Path::new("/");
    let mut directory: OwnedFd = OpenOptions::new()
        .read(true)
        .custom_flags(SEARCH_FLAGS)
        .open(root)
        .map_err(|e| io(root, e))?
        .into();
    let mut path = PathBuf::from(root);
    for component in home.components() {
        if let Component::Normal(part) = component {
            path.push(part);
            let part = CString::new(part.as_bytes())
                .map_err(|_| Error::Invalid("invalid home folder".into()))?;
            directory = open_directory(&directory, &part, &path, false, SEARCH_FLAGS)?;
        }
    }
    for (part, flags) in [
        (".claude", SEARCH_FLAGS),
        ("state", SEARCH_FLAGS),
        (slug, DIRECTORY_FLAGS),
    ] {
        path.push(part);
        let part = CString::new(part).expect("validated folder name");
        directory = open_directory(&directory, &part, &path, create, flags)?;
    }
    Ok((directory, path))
}

/// The member's state folder, or a plain folder inside it: made 0700 when `create`, never through a
/// link. The state folder is refused when others can change it, a folder inside it when others can
/// open it.
fn place_directory(
    home: &Path,
    slug: &str,
    folder: Option<&str>,
    create: bool,
) -> Result<(OwnedFd, PathBuf)> {
    let (directory, state) = state_directory(home, slug, create)?;
    // The assistant's folder may be readable by others (an older build left 0750), never writable.
    let parent = File::from(directory.try_clone().map_err(|e| io(&state, e))?);
    only_mine(&parent, &state, 0o022, "changed")?;
    let Some(folder) = folder else {
        return Ok((directory, state));
    };
    validate_folder_name(folder)?;
    let path = state.join(folder);
    let part = CString::new(folder).expect("validated folder name");
    let inner = File::from(open_directory(
        &directory,
        &part,
        &path,
        create,
        DIRECTORY_FLAGS,
    )?);
    only_mine(&inner, &path, 0o077, "opened")?;
    Ok((OwnedFd::from(inner), path))
}

/// Atomically replace a JSONL or review file in the member's private state folder.
pub fn write_private(home: &Path, slug: &str, name: &str, bytes: &[u8]) -> Result<PathBuf> {
    write_private_at(home, slug, None, name, bytes)
}

/// Append one line to an existing private state folder.
pub fn append_private(home: &Path, slug: &str, name: &str, line: &[u8]) -> Result<PathBuf> {
    let (directory, path) = place_directory(home, slug, None, false)?;
    validate_private_name(name)?;
    let path = path.join(name);
    let name = CString::new(name).expect("validated file name");
    // SAFETY: directory is live and name is terminated; links are never followed.
    let mut fd = unsafe {
        libc::openat(
            directory.as_raw_fd(),
            name.as_ptr(),
            libc::O_WRONLY | libc::O_APPEND | libc::O_CREAT | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            0o600,
        )
    };
    if fd < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::NotFound {
        // macOS can return ENOENT when another writer just created the file with O_CREAT.
        // Open that existing file once, without creating anything if it has since gone away.
        // SAFETY: the same directory descriptor and terminated name remain live; links stay refused.
        fd = unsafe {
            libc::openat(
                directory.as_raw_fd(),
                name.as_ptr(),
                libc::O_WRONLY | libc::O_APPEND | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            )
        };
    }
    if fd < 0 {
        return Err(io(&path, std::io::Error::last_os_error()));
    }
    // SAFETY: openat returned a fresh descriptor, owned exactly once from here.
    let owned = unsafe { OwnedFd::from_raw_fd(fd) };
    let mut file = File::from(owned);
    if !file.metadata().map_err(|e| io(&path, e))?.is_file() {
        return Err(Error::Invalid(format!("{} is not a file", path.display())));
    }
    only_mine(&file, &path, 0o077, "opened")?;
    // SAFETY: file owns a live descriptor. Blocking on this file leaves the build lock alone.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } < 0 {
        return Err(io(&path, std::io::Error::last_os_error()));
    }
    file.write_all(line).map_err(|e| io(&path, e))?;
    file.sync_all().map_err(|e| io(&path, e))?;
    Ok(path)
}

/// [`write_private`], into `folder` inside the state folder when one is given.
pub fn write_private_at(
    home: &Path,
    slug: &str,
    folder: Option<&str>,
    name: &str,
    bytes: &[u8],
) -> Result<PathBuf> {
    validate_private_name(name)?;
    let (directory, path) = place_directory(home, slug, folder, true)?;
    let destination = path.join(name);
    let target = CString::new(name).expect("validated file name");
    let (mut temporary, mut file) = loop {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let count = NEXT.fetch_add(1, Ordering::Relaxed);
        let temporary = CString::new(format!(
            ".{name}.{}-{nanos}-{count}.tmp",
            std::process::id()
        ))
        .expect("validated file name");
        // SAFETY: directory is owned and live; the temporary C string is valid and O_EXCL creates a fresh file.
        let fd = unsafe {
            libc::openat(
                directory.as_raw_fd(),
                temporary.as_ptr(),
                libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
                0o600,
            )
        };
        if fd >= 0 {
            // SAFETY: openat returned a fresh descriptor; OwnedFd takes sole ownership.
            let owned = unsafe { OwnedFd::from_raw_fd(fd) };
            break (
                Temporary {
                    directory: &directory,
                    name: temporary,
                    armed: true,
                },
                File::from(owned),
            );
        }
        let source = std::io::Error::last_os_error();
        if source.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(io(&destination, source));
        }
    };
    file.set_permissions(Permissions::from_mode(0o600))
        .map_err(|e| io(&destination, e))?;
    file.write_all(bytes).map_err(|e| io(&destination, e))?;
    file.sync_all().map_err(|e| io(&destination, e))?;
    temporary.rename(&target).map_err(|e| io(&destination, e))?;
    Ok(destination)
}

/// Remove a private file relative to its state folder, without following directory links.
pub fn remove_private(home: &Path, slug: &str, name: &str) -> Result<bool> {
    validate_private_name(name)?;
    let (directory, path) = match place_directory(home, slug, None, false) {
        Ok(value) => value,
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            return Ok(false);
        }
        Err(other) => return Err(other),
    };
    let target = CString::new(name).expect("validated file name");
    // SAFETY: directory is live and target is a valid C string relative to that descriptor.
    if unsafe { libc::unlinkat(directory.as_raw_fd(), target.as_ptr(), 0) } == 0 {
        return Ok(true);
    }
    let source = std::io::Error::last_os_error();
    if source.kind() == std::io::ErrorKind::NotFound {
        Ok(false)
    } else {
        Err(io(&path.join(name), source))
    }
}

/// Remove one plain entry in a private subfolder without following links; directories are left untouched.
pub fn remove_private_entry_at(home: &Path, slug: &str, folder: &str, name: &str) -> Result<bool> {
    validate_folder_name(name)?;
    if name.is_empty() {
        return Err(Error::Invalid("not a file name".into()));
    }
    let (directory, path) = match place_directory(home, slug, Some(folder), false) {
        Ok(found) => found,
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            return Ok(false);
        }
        Err(error) => return Err(error),
    };
    let target = CString::new(name).expect("validated entry name");
    remove_entry(&directory, &target, &path.join(name))
}

fn remove_entry(directory: &OwnedFd, target: &CStr, path: &Path) -> Result<bool> {
    // SAFETY: the descriptor is live, target is one terminated component; unlink follows no link.
    if unsafe { libc::unlinkat(directory.as_raw_fd(), target.as_ptr(), 0) } == 0 {
        return Ok(true);
    }
    let source = std::io::Error::last_os_error();
    if source.kind() == std::io::ErrorKind::NotFound {
        return Ok(false);
    }
    if !matches!(source.raw_os_error(), Some(libc::EISDIR | libc::EPERM)) {
        return Err(io(path, source));
    }
    Ok(false)
}

/// Read a corpus or review file from the private state folder.
pub fn read_private(home: &Path, slug: &str, name: &str) -> Result<Vec<u8>> {
    read_private_at(home, slug, None, name)
}

/// [`read_private`], from `folder` inside the state folder when one is given; creates nothing.
pub fn read_private_at(
    home: &Path,
    slug: &str,
    folder: Option<&str>,
    name: &str,
) -> Result<Vec<u8>> {
    read_private_at_limit(home, slug, folder, name, None)
}

/// Read a private file, refusing an opened file larger than `max` before reading its bytes.
pub fn read_private_at_max(
    home: &Path,
    slug: &str,
    folder: Option<&str>,
    name: &str,
    max: u64,
) -> Result<Vec<u8>> {
    read_private_at_limit(home, slug, folder, name, Some(max))
}

fn read_private_at_limit(
    home: &Path,
    slug: &str,
    folder: Option<&str>,
    name: &str,
    max: Option<u64>,
) -> Result<Vec<u8>> {
    let (mut file, path) =
        open_private_read(home, slug, folder, name).map_err(|error| match error {
            Error::Io { path, source } if source.kind() == std::io::ErrorKind::NotFound => {
                Error::Invalid(format!("{} doesn't exist", path.display()))
            }
            other => other,
        })?;
    if let Some(max) = max
        && file.metadata().map_err(|e| io(&path, e))?.len() > max
    {
        return Err(Error::Invalid(format!(
            "{name} is too big to read (over {} KiB)",
            max / 1024
        )));
    }
    read_private_bytes(&mut file, &path, name, max)
}

fn open_private_read(
    home: &Path,
    slug: &str,
    folder: Option<&str>,
    name: &str,
) -> Result<(File, PathBuf)> {
    let (file, path) = open_private_read_raw(home, slug, folder, name).map_err(|error| match error {
        Error::Io { path, source } if source.raw_os_error() == Some(libc::ELOOP) => {
            Error::Invalid(format!(
                "{} is a link: Voice reads only real files, never links. Move it away and try again",
                path.display()
            ))
        }
        Error::Io { path, source } => directory_error(&path, source),
        other => other,
    })?;
    if !file.metadata().map_err(|e| io(&path, e))?.is_file() {
        return Err(Error::Invalid(format!("{} is not a file", path.display())));
    }
    Ok((file, path))
}

fn open_private_read_raw(
    home: &Path,
    slug: &str,
    folder: Option<&str>,
    name: &str,
) -> Result<(File, PathBuf)> {
    validate_private_name(name)?;
    let (directory, path) = place_directory(home, slug, folder, false)?;
    let path = path.join(name);
    let name = CString::new(name).expect("validated file name");
    // SAFETY: directory is live and name is terminated; flags refuse links and avoid blocking on pipes.
    let fd = unsafe {
        libc::openat(
            directory.as_raw_fd(),
            name.as_ptr(),
            libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        let source = std::io::Error::last_os_error();
        return Err(io(&path, source));
    }
    // SAFETY: openat returned a fresh valid descriptor, owned exactly once from here.
    let owned = unsafe { OwnedFd::from_raw_fd(fd) };
    let file = File::from(owned);
    Ok((file, path))
}

/// Read at most the last `max` bytes without creating state or following links.
pub fn read_private_tail_optional(
    home: &Path,
    slug: &str,
    name: &str,
    max: u64,
) -> Result<Option<(Vec<u8>, bool)>> {
    let (mut file, path) = match open_private_read(home, slug, None, name) {
        Ok(found) => found,
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    only_mine(&file, &path, 0o077, "opened")?;
    let length = file.metadata().map_err(|e| io(&path, e))?.len();
    let start = length.saturating_sub(max);
    file.seek(SeekFrom::Start(start))
        .map_err(|e| io(&path, e))?;
    let mut bytes = Vec::new();
    file.take(length - start)
        .read_to_end(&mut bytes)
        .map_err(|e| io(&path, e))?;
    Ok(Some((bytes, start > 0)))
}

fn read_private_bytes(
    file: &mut impl Read,
    path: &Path,
    name: &str,
    max: Option<u64>,
) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    if let Some(max) = max {
        file.take(max.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|e| io(path, e))?;
        if bytes.len() as u64 > max {
            return Err(Error::Invalid(format!(
                "{name} is too big to read (over {} KiB)",
                max / 1024
            )));
        }
    } else {
        file.read_to_end(&mut bytes).map_err(|e| io(path, e))?;
    }
    Ok(bytes)
}

/// An exclusive `flock` on the member's state folder, held until dropped: one build per assistant.
#[derive(Debug)]
pub struct StateLock(#[allow(dead_code)] OwnedFd);

/// Lock the member's state folder (created 0700 when missing), or refuse when another build holds it.
/// `flock` locks belong to the open file description, so a second lock in the same process conflicts too.
/// A refused lock is tried again for a moment, so a child another thread is starting doesn't make it look held.
pub fn lock_state(home: &Path, slug: &str) -> Result<StateLock> {
    lock_state_folder(home, slug, true)
}

/// Lock the member's state folder only if it already exists, or refuse when another build holds it.
pub fn lock_existing_state(home: &Path, slug: &str) -> Result<StateLock> {
    lock_state_folder(home, slug, false)
}

fn lock_state_folder(home: &Path, slug: &str, create: bool) -> Result<StateLock> {
    lock_state_folder_after(home, slug, create, &mut || {})
}

fn lock_state_folder_after(
    home: &Path,
    slug: &str,
    create: bool,
    between: &mut dyn FnMut(),
) -> Result<StateLock> {
    let (directory, path) = state_directory(home, slug, create)?;
    between();
    let started = Instant::now();
    loop {
        // SAFETY: directory is a live descriptor owned by this function.
        if unsafe { libc::flock(directory.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            break;
        }
        let source = std::io::Error::last_os_error();
        if source.raw_os_error() != Some(libc::EWOULDBLOCK) {
            return Err(io(&path, source));
        }
        if started.elapsed() >= INHERITED_LOCK_GRACE {
            return Err(Error::Invalid(BUSY.into()));
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    // The lock must hold the folder at the path, not one a forget removed between the open and the lock.
    let same_folder = match state_directory(home, slug, false) {
        Ok((current, _)) => {
            let locked = File::from(directory.try_clone().map_err(|e| io(&path, e))?)
                .metadata()
                .map_err(|e| io(&path, e))?;
            let at_path = File::from(current.try_clone().map_err(|e| io(&path, e))?)
                .metadata()
                .map_err(|e| io(&path, e))?;
            drop(current);
            locked.dev() == at_path.dev() && locked.ino() == at_path.ino()
        }
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => false,
        Err(other) => return Err(other),
    };
    if !same_folder {
        return Err(if create {
            Error::Invalid(BUSY.into())
        } else {
            io(&path, std::io::Error::from(std::io::ErrorKind::NotFound))
        });
    }
    Ok(StateLock(directory))
}

/// A plain-named folder inside the member's state folder, created 0700, never through a link, and
/// refused unless only this user can open it.
pub fn private_folder(home: &Path, slug: &str, name: &str) -> Result<PathBuf> {
    validate_folder_name(name)?;
    place_directory(home, slug, Some(name), true).map(|(_, path)| path)
}

/// Whether a private subfolder exists; creates nothing and refuses links.
pub fn private_folder_exists(home: &Path, slug: &str, folder: &str) -> Result<bool> {
    validate_folder_name(folder)?;
    match place_directory(home, slug, Some(folder), false) {
        Ok(_) => Ok(true),
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(other) => Err(other),
    }
}

/// Refuse a folder another user owns, or whose mode has any bit of `others` set; `how` says what
/// others could do with it ("opened", "changed").
fn only_mine(folder: &File, path: &Path, others: u32, how: &str) -> Result<()> {
    let metadata = folder.metadata().map_err(|e| io(path, e))?;
    // SAFETY: geteuid has no preconditions.
    let me = unsafe { libc::geteuid() };
    if metadata.permissions().mode() & others != 0
        || std::os::unix::fs::MetadataExt::uid(&metadata) != me
    {
        return Err(Error::Invalid(format!(
            "{} can be {how} by others on this computer, so Voice stopped. Make it a folder only you can {}, then try again",
            path.display(),
            if how == "changed" { "change" } else { "open" }
        )));
    }
    Ok(())
}

/// [`read_private`], or `None` when the state folder or the file does not exist.
pub fn read_private_optional(home: &Path, slug: &str, name: &str) -> Result<Option<Vec<u8>>> {
    read_private_optional_at(home, slug, None, name)
}

/// [`read_private_optional`], from `folder` inside the state folder when one is given.
pub fn read_private_optional_at(
    home: &Path,
    slug: &str,
    folder: Option<&str>,
    name: &str,
) -> Result<Option<Vec<u8>>> {
    read_private_optional_at_limit(home, slug, folder, name, None)
}

/// An optional private read with the same opened-file limit as [`read_private_at_max`].
pub fn read_private_optional_at_max(
    home: &Path,
    slug: &str,
    folder: Option<&str>,
    name: &str,
    max: u64,
) -> Result<Option<Vec<u8>>> {
    read_private_optional_at_limit(home, slug, folder, name, Some(max))
}

/// An optional bounded read that also refuses files accessible by other accounts.
pub fn read_private_owned_optional_at_max(
    home: &Path,
    slug: &str,
    name: &str,
    max: u64,
) -> Result<Option<Vec<u8>>> {
    let (mut file, path) = match open_private_read(home, slug, None, name) {
        Ok(found) => found,
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    only_mine(&file, &path, 0o077, "opened")?;
    if file.metadata().map_err(|e| io(&path, e))?.len() > max {
        return Err(Error::Invalid(format!(
            "{name} is too big to read (over {} KiB)",
            max / 1024
        )));
    }
    read_private_bytes(&mut file, &path, name, Some(max)).map(Some)
}

/// Metadata for one entry, inspected relative to the checked folder without following links.
pub struct PrivateEntry {
    pub regular: bool,
    pub size: u64,
}

pub fn private_entry_at(
    home: &Path,
    slug: &str,
    folder: Option<&str>,
    name: &str,
) -> Result<Option<PrivateEntry>> {
    validate_private_name(name)?;
    let (directory, path) = place_directory(home, slug, folder, false)?;
    let target = CString::new(name).expect("validated file name");
    // SAFETY: stat is plain data, overwritten by fstatat before inspection.
    let mut status: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: directory is live, target terminated, and status is a valid output pointer.
    if unsafe {
        libc::fstatat(
            directory.as_raw_fd(),
            target.as_ptr(),
            &mut status,
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } < 0
    {
        let source = std::io::Error::last_os_error();
        if source.kind() == std::io::ErrorKind::NotFound {
            return Ok(None);
        }
        return Err(io(&path.join(name), source));
    }
    Ok(Some(PrivateEntry {
        regular: status.st_mode & libc::S_IFMT == libc::S_IFREG,
        size: status.st_size as u64,
    }))
}

fn read_private_optional_at_limit(
    home: &Path,
    slug: &str,
    folder: Option<&str>,
    name: &str,
    max: Option<u64>,
) -> Result<Option<Vec<u8>>> {
    validate_private_name(name)?;
    let (directory, path) = match place_directory(home, slug, folder, false) {
        Ok(found) => found,
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            return Ok(None);
        }
        Err(other) => return Err(other),
    };
    let target = CString::new(name).expect("validated file name");
    // SAFETY: stat is plain data; an all-zero value is valid and is overwritten by fstatat.
    let mut status: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: directory is live, target is terminated and status is a valid out pointer.
    let found = unsafe {
        libc::fstatat(
            directory.as_raw_fd(),
            target.as_ptr(),
            &mut status,
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if found < 0 {
        let source = std::io::Error::last_os_error();
        if source.kind() == std::io::ErrorKind::NotFound {
            return Ok(None);
        }
        return Err(io(&path.join(name), source));
    }
    read_private_at_limit(home, slug, folder, name, max).map(Some)
}

/// List regular UTF-8 file names without reopening the checked private state folder by path.
pub fn list_private(home: &Path, slug: &str) -> Result<Vec<String>> {
    let (directory, path) = match place_directory(home, slug, None, false) {
        Ok(found) => found,
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            return Ok(vec![]);
        }
        Err(other) => return Err(other),
    };
    list_regular_files(directory, &path)
}

/// Remove matching regular UTF-8 files from a private folder, without following links.
pub fn remove_private_files_matching_at(
    home: &Path,
    slug: &str,
    folder: &str,
    matches: impl Fn(&str) -> bool,
) -> Result<usize> {
    let (directory, path) = match place_directory(home, slug, Some(folder), false) {
        Ok(found) => found,
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            return Ok(0);
        }
        Err(other) => return Err(other),
    };
    let names = list_regular_files(directory.try_clone().map_err(|e| io(&path, e))?, &path)?;
    let mut removed = 0;
    for name in names {
        if !matches(&name) {
            continue;
        }
        let target = CString::new(name.as_str()).expect("directory entry has no NUL");
        // SAFETY: directory stays live and target is terminated; unlinkat never follows links.
        if unsafe { libc::unlinkat(directory.as_raw_fd(), target.as_ptr(), 0) } < 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::NotFound {
                continue;
            }
            return Err(io(&path.join(name), error));
        }
        removed += 1;
    }
    Ok(removed)
}

fn list_regular_files(directory: OwnedFd, path: &Path) -> Result<Vec<String>> {
    // SAFETY: directory owns a live descriptor. On success fdopendir takes ownership.
    let stream = unsafe { libc::fdopendir(directory.as_raw_fd()) };
    if stream.is_null() {
        return Err(io(path, std::io::Error::last_os_error()));
    }
    let descriptor = directory.into_raw_fd();
    let stream = DirectoryStream(stream);
    let mut names = vec![];
    loop {
        // SAFETY: errno is thread-local and the returned pointer is valid on this thread.
        unsafe { *directory_errno() = 0 };
        // SAFETY: stream owns a live directory stream, used only on this thread.
        let entry = unsafe { libc::readdir(stream.0) };
        if entry.is_null() {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() != Some(0) {
                return Err(io(path, error));
            }
            break;
        }
        // SAFETY: readdir returned a live entry with a terminated name, valid until next readdir.
        let name = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) };
        let Ok(text) = name.to_str() else {
            continue;
        };
        // SAFETY: stat is plain data, overwritten by fstatat before inspection.
        let mut status: libc::stat = unsafe { std::mem::zeroed() };
        // SAFETY: descriptor stays live through stream; name is terminated; status is writable.
        if unsafe {
            libc::fstatat(
                descriptor,
                name.as_ptr(),
                &mut status,
                libc::AT_SYMLINK_NOFOLLOW,
            )
        } < 0
        {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::NotFound {
                continue;
            }
            return Err(io(&path.join(text), error));
        }
        if status.st_mode & libc::S_IFMT == libc::S_IFREG {
            names.push(text.to_owned());
        }
    }
    names.sort();
    Ok(names)
}

struct DirectoryStream(*mut libc::DIR);

impl Drop for DirectoryStream {
    fn drop(&mut self) {
        // SAFETY: this guard is the sole owner of the stream and its directory descriptor.
        unsafe { libc::closedir(self.0) };
    }
}

#[cfg(target_os = "macos")]
fn directory_errno() -> *mut libc::c_int {
    // SAFETY: __error returns this thread's errno pointer.
    unsafe { libc::__error() }
}

#[cfg(not(target_os = "macos"))]
fn directory_errno() -> *mut libc::c_int {
    // SAFETY: __errno_location returns this thread's errno pointer.
    unsafe { libc::__errno_location() }
}

/// The checks on an opened private file.
#[derive(Debug, PartialEq, Eq)]
pub enum Strict {
    Missing,
    Link,
    NotRegular,
    Mode(u32),
    Owner,
    TooBig,
    Bytes(Vec<u8>),
}
/// Classify metadata from the opened descriptor; `None` means it passes.
pub fn classify(
    regular: bool,
    mode: u32,
    uid: u32,
    me: u32,
    size: u64,
    max: u64,
) -> Option<Strict> {
    if !regular {
        Some(Strict::NotRegular)
    } else if mode & 0o7777 != 0o600 {
        Some(Strict::Mode(mode & 0o7777))
    } else if uid != me {
        Some(Strict::Owner)
    } else if size > max {
        Some(Strict::TooBig)
    } else {
        None
    }
}

/// Read a bounded, regular 0600 file owned by this user, without following links.
pub fn read_private_strict_at_max(
    home: &Path,
    slug: &str,
    folder: Option<&str>,
    name: &str,
    max: u64,
) -> Result<Strict> {
    let (mut file, path) = match open_private_read_raw(home, slug, folder, name) {
        Ok(opened) => opened,
        Err(Error::Io { source, .. }) if source.raw_os_error() == Some(libc::ELOOP) => {
            return Ok(Strict::Link);
        }
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Strict::Missing);
        }
        Err(error) => return Err(error),
    };
    let meta = file.metadata().map_err(|e| io(&path, e))?;
    // SAFETY: geteuid takes no arguments and only reads this process's effective uid.
    let me = unsafe { libc::geteuid() };
    if let Some(refused) = classify(meta.is_file(), meta.mode(), meta.uid(), me, meta.len(), max) {
        return Ok(refused);
    }
    match read_private_bytes(&mut file, &path, name, Some(max)) {
        Ok(bytes) => Ok(Strict::Bytes(bytes)),
        // The bounded reader also catches a file growing after fstat.
        Err(Error::Invalid(_)) => Ok(Strict::TooBig),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Home(
        PathBuf,
        #[allow(dead_code)] std::sync::MutexGuard<'static, ()>,
    );

    impl Home {
        fn new() -> Self {
            let guard = crate::serial_test();
            let path = std::env::temp_dir().join(format!(
                "pb-state-lock-{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let home = Self(path, guard);
            fs::create_dir(&home.0).unwrap();
            drop(lock_state(&home.0, "wren").unwrap());
            home
        }

        fn state(&self) -> PathBuf {
            self.0.join(".claude/state/wren")
        }

        fn replace_state(&self) {
            fs::remove_dir_all(self.state()).unwrap();
            fs::create_dir(self.state()).unwrap();
            fs::set_permissions(self.state(), Permissions::from_mode(0o700)).unwrap();
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn search_descriptor_can_open_a_listable_state_folder() {
        let home = Home::new();
        let parent = OpenOptions::new()
            .read(true)
            .custom_flags(SEARCH_FLAGS)
            .open(home.0.join(".claude/state"))
            .unwrap();
        // SAFETY: parent owns a live descriptor; F_GETFL only reads its flags.
        let flags = unsafe { libc::fcntl(parent.as_raw_fd(), libc::F_GETFL) };
        assert!(flags >= 0);
        assert_eq!(flags & libc::O_EXEC, libc::O_EXEC);
        let part = CString::new("wren").unwrap();
        let directory =
            open_directory(&parent.into(), &part, &home.state(), false, DIRECTORY_FLAGS).unwrap();
        let file = File::from(directory);
        assert!(file.metadata().unwrap().is_dir());
        // SAFETY: file owns a live descriptor; F_GETFL only reads its flags.
        let flags = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFL) };
        assert_eq!(flags & libc::O_EXEC, 0);
    }

    #[test]
    fn remove_private_files_matching_only_removes_regular_matches() {
        let home = Home::new();
        let folder = private_folder(&home.0, "wren", "chunks").unwrap();
        for name in ["train-01.jsonl", "heldout-03.jsonl", "notes.jsonl"] {
            fs::write(folder.join(name), b"keep").unwrap();
        }
        let target = home.0.join("outside.jsonl");
        fs::write(&target, b"outside stays unchanged").unwrap();
        std::os::unix::fs::symlink(&target, folder.join("train-07.jsonl")).unwrap();
        fs::create_dir(folder.join("train-09.jsonl")).unwrap();
        fs::write(folder.join("train-09.jsonl/nested.jsonl"), b"nested").unwrap();
        assert_eq!(
            remove_private_files_matching_at(&home.0, "wren", "chunks", |name| name
                != "notes.jsonl")
            .unwrap(),
            2
        );
        assert!(!folder.join("train-01.jsonl").exists());
        assert!(!folder.join("heldout-03.jsonl").exists());
        assert_eq!(fs::read(folder.join("notes.jsonl")).unwrap(), b"keep");
        assert!(folder.join("train-07.jsonl").is_symlink());
        assert_eq!(fs::read(&target).unwrap(), b"outside stays unchanged");
        assert_eq!(
            fs::read(folder.join("train-09.jsonl/nested.jsonl")).unwrap(),
            b"nested"
        );
    }

    #[test]
    fn remove_private_files_matching_missing_folder_is_empty() {
        let home = Home::new();
        assert_eq!(
            remove_private_files_matching_at(&home.0, "wren", "missing", |_| true).unwrap(),
            0
        );
        assert!(!home.state().join("missing").exists());
    }

    #[test]
    fn append_private_preserves_lines_and_uses_owner_only_mode() {
        let home = Home::new();
        let path = append_private(&home.0, "wren", "live.jsonl", b"first\n").unwrap();
        append_private(&home.0, "wren", "live.jsonl", b"second\n").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"first\nsecond\n");
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn append_private_refuses_missing_state_and_unsafe_targets() {
        let home = Home::new();
        assert!(append_private(&home.0, "absent", "live.jsonl", b"line\n").is_err());
        assert!(!home.0.join(".claude/state/absent").exists());
        for name in ["../escape.jsonl", "bad.txt"] {
            assert!(append_private(&home.0, "wren", name, b"line\n").is_err());
        }
        let path = home.state().join("live.jsonl");
        fs::write(&path, b"original").unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();
        assert!(append_private(&home.0, "wren", "live.jsonl", b"line\n").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"original");
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(append_private(&home.0, "wren", "live.jsonl", b"line\n").is_err());
        assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
        fs::remove_dir(&path).unwrap();
        let target = home.0.join("target.jsonl");
        fs::write(&target, b"untouched").unwrap();
        fs::set_permissions(&target, Permissions::from_mode(0o600)).unwrap();
        std::os::unix::fs::symlink(&target, &path).unwrap();
        assert!(append_private(&home.0, "wren", "live.jsonl", b"line\n").is_err());
        assert_eq!(fs::read(target).unwrap(), b"untouched");
    }

    #[test]
    fn append_private_waits_for_the_live_file_lock() {
        let home = Home::new();
        let path = write_private(&home.0, "wren", "live.jsonl", b"existing\n").unwrap();
        let file = File::open(&path).unwrap();
        // SAFETY: file owns a live descriptor for the regular log file.
        assert_eq!(unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) }, 0);
        let (sender, receiver) = std::sync::mpsc::channel();
        let task_home = home.0.clone();
        let writer = std::thread::spawn(move || {
            sender
                .send(append_private(&task_home, "wren", "live.jsonl", b"next\n"))
                .unwrap();
        });
        let while_locked = receiver.recv_timeout(std::time::Duration::from_millis(200));
        drop(file);
        writer.join().unwrap();
        assert!(
            matches!(
                while_locked,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout)
            ),
            "append did not wait for the live file lock: {while_locked:?}"
        );
        receiver
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap()
            .unwrap();
        assert_eq!(fs::read(path).unwrap(), b"existing\nnext\n");
    }

    #[test]
    fn append_private_serializes_concurrent_writers_without_the_build_lock() {
        let home = Home::new();
        let _build = lock_state(&home.0, "wren").unwrap();
        let start = std::sync::Barrier::new(4);
        std::thread::scope(|scope| {
            for writer in 0..4 {
                let home = &home.0;
                let start = &start;
                scope.spawn(move || {
                    start.wait();
                    let line = format!("{writer}:{}\n", "x".repeat(32 * 1024));
                    for _ in 0..8 {
                        append_private(home, "wren", "live.jsonl", line.as_bytes()).unwrap();
                    }
                });
            }
        });
        let log = fs::read_to_string(home.state().join("live.jsonl")).unwrap();
        assert_eq!(log.lines().count(), 32);
        for writer in 0..4 {
            let expected = format!("{writer}:{}", "x".repeat(32 * 1024));
            assert_eq!(log.lines().filter(|line| *line == expected).count(), 8);
        }
    }

    #[test]
    fn existing_lock_refuses_a_folder_forgotten_before_the_lock() {
        let home = Home::new();
        let result = lock_state_folder_after(&home.0, "wren", false, &mut || {
            fs::remove_dir_all(home.state()).unwrap();
        });
        assert!(matches!(
            result,
            Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound
        ));
        assert!(!home.state().exists());
    }

    #[test]
    fn existing_lock_refuses_a_folder_replaced_before_the_lock() {
        let home = Home::new();
        let result = lock_state_folder_after(&home.0, "wren", false, &mut || {
            home.replace_state();
        });
        assert!(matches!(
            result,
            Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound
        ));
        assert!(home.state().is_dir());
        assert_eq!(fs::read_dir(home.state()).unwrap().count(), 0);
    }

    #[test]
    fn creating_lock_refuses_a_folder_forgotten_before_the_lock() {
        let home = Home::new();
        let result = lock_state_folder_after(&home.0, "wren", true, &mut || {
            fs::remove_dir_all(home.state()).unwrap();
        });
        assert!(matches!(result, Err(Error::Invalid(text)) if text == BUSY));
        assert!(!home.state().exists());
    }

    #[test]
    fn creating_lock_refuses_a_folder_replaced_before_the_lock() {
        let home = Home::new();
        let result = lock_state_folder_after(&home.0, "wren", true, &mut || {
            home.replace_state();
        });
        assert!(matches!(result, Err(Error::Invalid(text)) if text == BUSY));
    }

    #[test]
    fn lock_with_nothing_between_still_locks() {
        let home = Home::new();
        for create in [false, true] {
            let lock = lock_state_folder_after(&home.0, "wren", create, &mut || {}).unwrap();
            assert!(matches!(
                lock_existing_state(&home.0, "wren"),
                Err(Error::Invalid(text)) if text == BUSY
            ));
            drop(lock);
        }
    }

    #[test]
    fn a_lock_dropped_beside_a_starting_child_never_reads_busy() {
        let home = Home::new();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let child_stop = stop.clone();
        let children = std::thread::spawn(move || {
            while !child_stop.load(Ordering::Relaxed) {
                std::process::Command::new("true").status().unwrap();
            }
        });
        let mut failures = 0;
        for _ in 0..2_000 {
            match lock_state(&home.0, "wren") {
                Ok(lock) => drop(lock),
                Err(_) => failures += 1,
            }
        }
        stop.store(true, Ordering::Relaxed);
        children.join().unwrap();
        // Failure means child fork-to-exec outlasted INHERITED_LOCK_GRACE; raise the bound, keep the test.
        assert_eq!(failures, 0, "{failures} of the 2,000 locks read busy");
    }

    #[test]
    fn a_lock_dropped_during_a_slow_child_start_still_locks() {
        use std::io::Read;
        use std::os::unix::{io::AsRawFd, net::UnixStream, process::CommandExt};

        // A child that takes 600 ms between fork and exec, as a loaded machine can.
        const SLOW_START: Duration = Duration::from_millis(600);
        let home = Home::new();
        let lock = lock_state(&home.0, "wren").unwrap();
        let (mut forked, signal) = UnixStream::pair().unwrap();
        let signal_fd = signal.as_raw_fd();
        let child = std::thread::spawn(move || {
            let mut command = std::process::Command::new("true");
            // SAFETY: the closure only calls write(2) and poll(2), both async-signal-safe.
            unsafe {
                command.pre_exec(move || {
                    libc::write(signal_fd, b"f".as_ptr().cast(), 1);
                    libc::poll(
                        std::ptr::null_mut(),
                        0,
                        SLOW_START.as_millis() as libc::c_int,
                    );
                    Ok(())
                });
            }
            let status = command.status().unwrap();
            drop(signal);
            status
        });
        // The child has forked, so it holds a copy of the lock's descriptor until it execs.
        let mut byte = [0u8; 1];
        forked.read_exact(&mut byte).unwrap();
        drop(lock);
        let again = lock_existing_state(&home.0, "wren");
        assert!(child.join().unwrap().success());
        assert!(
            again.is_ok(),
            "a lock dropped while a child took {SLOW_START:?} to start read busy: {again:?}"
        );
    }

    #[test]
    fn a_held_lock_still_reads_busy_after_the_grace() {
        let home = Home::new();
        let _lock = lock_state(&home.0, "wren").unwrap();
        let started = Instant::now();
        let result = lock_existing_state(&home.0, "wren");
        let elapsed = started.elapsed();
        assert!(matches!(result, Err(Error::Invalid(text)) if text == BUSY));
        assert!(elapsed >= INHERITED_LOCK_GRACE, "refused after {elapsed:?}");
        assert!(
            elapsed < Duration::from_secs(5),
            "refused after {elapsed:?}"
        );
    }

    #[test]
    fn a_started_child_keeps_no_lock_once_it_runs() {
        let home = Home::new();
        let lock = lock_state(&home.0, "wren").unwrap();
        let mut child = std::process::Command::new("sleep")
            .arg("2")
            .spawn()
            .unwrap();
        // Give the child time to exec, which closes every descriptor opened with O_CLOEXEC.
        std::thread::sleep(std::time::Duration::from_millis(200));
        drop(lock);
        let again = lock_existing_state(&home.0, "wren");
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(
            again.is_ok(),
            "a started child kept the state lock: {again:?}"
        );
    }

    #[test]
    fn private_read_caps_bytes_after_the_metadata_check() {
        let path = Path::new("growing.jsonl");
        // The byte stream can outgrow the size checked before the first read.
        let mut file = std::io::Cursor::new(vec![b'x'; 4096]);
        let result = read_private_bytes(&mut file, path, "growing.jsonl", Some(1024));
        assert!(result.is_err(), "bytes beyond the limit must be refused");
        assert_eq!(
            result.unwrap_err().to_string(),
            "growing.jsonl is too big to read (over 1 KiB)",
        );
        assert_eq!(file.position(), 1025, "read at most max + 1 bytes");
        for (length, max) in [(0, Some(1024)), (1024, Some(1024)), (4096, None)] {
            let bytes = vec![b'x'; length];
            assert_eq!(
                read_private_bytes(
                    &mut std::io::Cursor::new(&bytes),
                    path,
                    "growing.jsonl",
                    max,
                )
                .unwrap(),
                bytes,
            );
        }
    }

    #[test]
    fn renamed_temporary_does_not_unlink_a_reused_name() {
        let path = std::env::temp_dir().join(format!("voice-guard-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let directory: OwnedFd = File::open(&path).unwrap().into();
        let source = path.join("source.tmp");
        let target = path.join("target.jsonl");
        fs::write(&source, b"original").unwrap();
        let mut temporary = Temporary {
            directory: &directory,
            name: CString::new("source.tmp").unwrap(),
            armed: true,
        };
        temporary
            .rename(&CString::new("target.jsonl").unwrap())
            .unwrap();
        fs::write(&source, b"new owner").unwrap();
        drop(temporary);
        let reused = fs::read(&source);
        let renamed = fs::read(&target).unwrap();
        fs::remove_dir_all(&path).unwrap();
        assert_eq!(reused.unwrap(), b"new owner");
        assert_eq!(renamed, b"original");
    }
}
