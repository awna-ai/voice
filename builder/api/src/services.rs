//! Voice's background services, their discovery file, and app process controls.
use crate::dto::Failure;
use serde::Serialize;
use std::{
    fs::{self, DirBuilder, OpenOptions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::Duration,
};

pub const FILE: &str = "voice.toml";
// Must equal the app's lifecycle::BACKGROUND_ARG.
pub const BACKGROUND_ARG: &str = "--background";

pub fn services_dir(home: &Path) -> PathBuf {
    home.join(".config/awna/services.d")
}

fn failure(message: impl Into<String>) -> Failure {
    Failure {
        message: message.into(),
    }
}

fn toml_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

pub fn manifest_text(voice: &Path) -> Result<String, Failure> {
    let text = voice
        .to_str()
        .filter(|text| !text.chars().any(char::is_control));
    let Some(text) = text.filter(|_| voice.is_absolute()) else {
        return Err(failure(
            "Voice couldn't write its services file: check that the voice command has an absolute path in plain text with no control characters, then try again.",
        ));
    };
    Ok(format!(
        "# Written by Voice's installer. To remove it: voice services uninstall\nproduct = \"Voice\"\n\n[provider]\nargv = [{}, \"services\", \"--json\"]\n",
        toml_string(text)
    ))
}

pub fn install_in(home: &Path, voice: &Path) -> Result<PathBuf, Failure> {
    let text = manifest_text(voice)?;
    let dir = services_dir(home);
    let check_folder = || {
        failure(
            "Voice couldn't write its services file: check that ~/.config/awna/services.d is a folder you own and can write to, then try again.",
        )
    };
    DirBuilder::new()
        .recursive(true)
        .mode(0o755)
        .create(&dir)
        .map_err(|_| check_folder())?;
    let meta = fs::metadata(&dir).map_err(|_| check_folder())?;
    // SAFETY: getuid takes no arguments and cannot fail.
    let uid = unsafe { libc::getuid() };
    if !meta.is_dir() || meta.uid() != uid {
        return Err(check_folder());
    }
    if meta.mode() & 0o022 != 0 {
        return Err(failure(
            "Voice couldn't write its services file: ~/.config/awna/services.d is writable by other people. Remove their write access, then try again.",
        ));
    }
    let path = dir.join(FILE);
    let temp = dir.join(format!(".voice.toml.{}.tmp", std::process::id()));
    let check_file = || {
        failure(
            "Voice couldn't write its services file: check that ~/.config/awna/services.d/voice.toml can be replaced and that the folder has room, then try again.",
        )
    };
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o644)
        .open(&temp)
        .map_err(|_| check_file())?;
    let written = (|| -> io::Result<()> {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temp, &path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temp);
        return Err(check_file());
    }
    let meta = fs::symlink_metadata(&path).map_err(|_| check_file())?;
    if !meta.is_file() || meta.mode() & 0o022 != 0 {
        return Err(failure(
            "Voice couldn't write its services file: check that ~/.config/awna/services.d/voice.toml is a regular file without other people's write access, then try again.",
        ));
    }
    Ok(path)
}

pub fn uninstall_in(home: &Path) -> Result<bool, Failure> {
    match fs::remove_file(services_dir(home).join(FILE)) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(failure(
            "Voice couldn't remove its services file: check that you can remove ~/.config/awna/services.d/voice.toml, then try again.",
        )),
    }
}

#[derive(Serialize)]
pub struct Services {
    pub services: Vec<Row>,
}
#[derive(Serialize)]
pub struct Row {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub state: &'static str,
    pub logs: Vec<String>,
    pub on: Vec<String>,
    pub off: Vec<String>,
}
pub fn rows(voice: &Path, host_running: bool, learning_paused: bool) -> Services {
    let voice = voice.to_string_lossy().into_owned();
    Services {
        services: vec![
            Row {
                id: "voice.host",
                name: "Assistant host",
                group: "Voice",
                state: if host_running { "running" } else { "off" },
                logs: vec![],
                on: vec![voice.clone(), "service".into(), "start".into()],
                off: vec![voice.clone(), "service".into(), "stop".into()],
            },
            Row {
                id: "voice.weekly-learning",
                name: "Weekly learning",
                group: "Voice",
                state: if learning_paused { "paused" } else { "on" },
                logs: vec![],
                on: vec![voice.clone(), "growth".into(), "resume".into()],
                off: vec![voice, "growth".into(), "pause".into()],
            },
        ],
    }
}

pub struct App {
    pub bundle: PathBuf,
    pub executable: PathBuf,
}
#[cfg(target_os = "macos")]
pub fn app_of(voice: &Path) -> Option<App> {
    use std::process::{Command, Stdio};
    let macos = voice
        .parent()
        .filter(|p| p.file_name() == Some("MacOS".as_ref()))?;
    let contents = macos
        .parent()
        .filter(|p| p.file_name() == Some("Contents".as_ref()))?;
    let bundle = contents.parent().filter(|p| {
        p.file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.ends_with(".app"))
    })?;
    let plist = contents.join("Info.plist");
    if !fs::metadata(&plist).ok()?.is_file() {
        return None;
    }
    let output = awna_run::spawn(
        Command::new("/usr/libexec/PlistBuddy")
            .args(["-c", "Print :CFBundleExecutable"])
            .arg(plist)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
    )
    .ok()?
    .wait_with_output()
    .ok()?;
    if !output.status.success() {
        return None;
    }
    let name = std::str::from_utf8(&output.stdout).ok()?.trim();
    if name.is_empty() || name.contains('/') {
        return None;
    }
    Some(App {
        bundle: bundle.to_owned(),
        executable: macos.join(name),
    })
}
#[cfg(not(target_os = "macos"))]
pub fn app_of(_voice: &Path) -> Option<App> {
    None
}

pub trait Processes {
    /// Process ids of this user's processes whose kernel executable path is exactly `executable`.
    fn find(&self, executable: &Path) -> io::Result<Vec<i32>>;
    fn terminate(&self, pid: i32) -> io::Result<()>;
    fn open_hidden(&self, bundle: &Path) -> io::Result<()>;
    fn sleep(&self, how_long: Duration);
}
pub struct System;
#[cfg(target_os = "macos")]
impl Processes for System {
    fn find(&self, executable: &Path) -> io::Result<Vec<i32>> {
        use std::os::unix::ffi::OsStrExt;
        // SAFETY: a null buffer with size zero requests only the process count.
        let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
        if count < 0 {
            return Err(io::Error::last_os_error());
        }
        let mut pids = vec![0i32; count as usize + 64];
        // SAFETY: pids is writable for the supplied size in bytes.
        let count = unsafe {
            libc::proc_listallpids(
                pids.as_mut_ptr().cast(),
                std::mem::size_of_val(pids.as_slice()) as i32,
            )
        };
        if count < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: getuid takes no arguments and cannot fail.
        let uid = unsafe { libc::getuid() };
        let mut found = vec![];
        for pid in pids.into_iter().take(count as usize).filter(|pid| *pid > 0) {
            let mut path = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
            // SAFETY: path is writable for path.len() bytes; proc_pidpath transfers no ownership.
            let size =
                unsafe { libc::proc_pidpath(pid, path.as_mut_ptr().cast(), path.len() as u32) };
            if size <= 0 {
                continue;
            }
            let end = path
                .iter()
                .position(|byte| *byte == 0)
                .unwrap_or(path.len());
            if &path[..end] != executable.as_os_str().as_bytes() {
                continue;
            }
            // SAFETY: proc_bsdinfo is plain data and all-zero is valid before proc_pidinfo fills it.
            let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
            let info_size = std::mem::size_of_val(&info) as i32;
            // SAFETY: info is writable for info_size bytes and the flavor expects proc_bsdinfo.
            let read = unsafe {
                libc::proc_pidinfo(
                    pid,
                    libc::PROC_PIDTBSDINFO,
                    0,
                    (&mut info as *mut libc::proc_bsdinfo).cast(),
                    info_size,
                )
            };
            if read == info_size && info.pbi_uid == uid {
                found.push(pid);
            }
        }
        Ok(found)
    }
    fn terminate(&self, pid: i32) -> io::Result<()> {
        if pid <= 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // SAFETY: kill takes a process id and signal, with no pointers or ownership transfer.
        if unsafe { libc::kill(pid, libc::SIGTERM) } == 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::ESRCH) {
            Ok(())
        } else {
            Err(error)
        }
    }
    fn open_hidden(&self, bundle: &Path) -> io::Result<()> {
        use std::process::{Command, Stdio};
        let status = awna_run::spawn(
            Command::new("/usr/bin/open")
                .args(["-g", "-j"])
                .arg(bundle)
                .args(["--args", BACKGROUND_ARG])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null()),
        )?
        .wait()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other("Voice could not open."))
        }
    }
    fn sleep(&self, how_long: Duration) {
        std::thread::sleep(how_long);
    }
}
#[cfg(not(target_os = "macos"))]
impl Processes for System {
    fn find(&self, _executable: &Path) -> io::Result<Vec<i32>> {
        Ok(vec![])
    }
    fn terminate(&self, _pid: i32) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn open_hidden(&self, _bundle: &Path) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn sleep(&self, _how_long: Duration) {}
}

pub enum Started {
    AlreadyRunning,
    Started,
}
pub fn start_with(p: &dyn Processes, app: &App) -> Result<Started, Failure> {
    let failed = || failure("Voice couldn't start. Open it from your Applications folder instead.");
    if !p.find(&app.executable).map_err(|_| failed())?.is_empty() {
        return Ok(Started::AlreadyRunning);
    }
    p.open_hidden(&app.bundle).map_err(|_| failed())?;
    Ok(Started::Started)
}
pub enum Stopped {
    NotRunning,
    Stopped,
}
pub fn stop_with(
    p: &dyn Processes,
    app: &App,
    wait: Duration,
    poll: Duration,
) -> Result<Stopped, Failure> {
    let failed = || failure("Voice couldn't quit. Quit it from its menu instead.");
    let pids = p.find(&app.executable).map_err(|_| failed())?;
    if pids.is_empty() {
        return Ok(Stopped::NotRunning);
    }
    let mut terminate_failed = false;
    for pid in pids {
        if let Err(error) = p.terminate(pid)
            && error.raw_os_error() != Some(libc::ESRCH)
        {
            terminate_failed = true;
        }
    }
    if terminate_failed {
        return Err(failed());
    }
    let mut elapsed = Duration::ZERO;
    while elapsed < wait && !poll.is_zero() {
        let sleep = poll.min(wait - elapsed);
        p.sleep(sleep);
        elapsed += sleep;
        if p.find(&app.executable).map_err(|_| failed())?.is_empty() {
            return Ok(Stopped::Stopped);
        }
    }
    Err(failure(format!(
        "Voice didn't quit within {} seconds. Quit it from its menu instead.",
        wait.as_secs()
    )))
}
pub fn host_running(p: &dyn Processes, app: Option<&App>) -> bool {
    app.is_some_and(|app| p.find(&app.executable).is_ok_and(|pids| !pids.is_empty()))
}
#[cfg(test)]
mod tests;
