use super::*;
use std::{
    cell::RefCell,
    collections::VecDeque,
    ffi::OsString,
    fs, io,
    os::unix::{
        ffi::OsStringExt,
        fs::{PermissionsExt, symlink},
    },
    sync::atomic::{AtomicUsize, Ordering},
};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "voice-services-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path.canonicalize().unwrap())
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
const VOICE: &str = "/tmp/x/Voice.app/Contents/MacOS/voice";

#[test]
fn manifest_is_exact() {
    assert_eq!(
        manifest_text(Path::new(VOICE)).unwrap(),
        "# Written by Voice's installer. To remove it: voice services uninstall\nproduct = \"Voice\"\n\n[provider]\nargv = [\"/tmp/x/Voice.app/Contents/MacOS/voice\", \"services\", \"--json\"]\n"
    );
}
#[test]
fn manifest_escapes_quotes_and_backslashes() {
    assert_eq!(
        manifest_text(Path::new("/tmp/a\"b\\c/voice")).unwrap(),
        "# Written by Voice's installer. To remove it: voice services uninstall\nproduct = \"Voice\"\n\n[provider]\nargv = [\"/tmp/a\\\"b\\\\c/voice\", \"services\", \"--json\"]\n"
    );
}
#[test]
fn manifest_refuses_relative_control_and_non_utf8_paths() {
    let invalid = PathBuf::from(OsString::from_vec(b"/tmp/\xff/voice".to_vec()));
    for path in [
        Path::new("voice"),
        Path::new("/tmp/a\nb/voice"),
        Path::new("/tmp/a\u{7f}/voice"),
        &invalid,
    ] {
        let error = manifest_text(path).unwrap_err();
        assert!(
            error
                .message
                .starts_with("Voice couldn't write its services file")
        );
    }
}
#[test]
fn install_creates_safe_folder_and_file_and_replaces_file() {
    let s = Scratch::new();
    let path = install_in(&s.0, Path::new(VOICE)).unwrap();
    assert_eq!(path, services_dir(&s.0).join(FILE));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        manifest_text(Path::new(VOICE)).unwrap()
    );
    for p in [&path, &services_dir(&s.0)] {
        assert_eq!(fs::metadata(p).unwrap().permissions().mode() & 0o022, 0);
    }
    fs::write(&path, "old").unwrap();
    install_in(&s.0, Path::new("/tmp/replacement/voice")).unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        manifest_text(Path::new("/tmp/replacement/voice")).unwrap()
    );
    assert_eq!(fs::read_dir(services_dir(&s.0)).unwrap().count(), 1);
}
#[test]
fn install_replaces_symlink_without_touching_target() {
    let s = Scratch::new();
    fs::create_dir_all(services_dir(&s.0)).unwrap();
    let target = s.0.join("keep");
    fs::write(&target, "keep").unwrap();
    let path = services_dir(&s.0).join(FILE);
    symlink(&target, &path).unwrap();
    install_in(&s.0, Path::new(VOICE)).unwrap();
    assert!(fs::symlink_metadata(&path).unwrap().is_file());
    assert_eq!(fs::read_to_string(target).unwrap(), "keep");
    assert_eq!(
        fs::read_to_string(path).unwrap(),
        manifest_text(Path::new(VOICE)).unwrap()
    );
}
#[test]
fn install_refuses_writable_folder() {
    let s = Scratch::new();
    let dir = services_dir(&s.0);
    fs::create_dir_all(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o777)).unwrap();
    let error = install_in(&s.0, Path::new(VOICE)).unwrap_err();
    assert!(
        error.message.contains("writable by other people"),
        "{}",
        error.message
    );
    assert!(error.message.contains("~/.config/awna/services.d"));
    assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
}
#[test]
fn install_refuses_group_writable_folder() {
    let s = Scratch::new();
    let dir = services_dir(&s.0);
    fs::create_dir_all(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o775)).unwrap();
    let error = install_in(&s.0, Path::new(VOICE)).unwrap_err();
    assert!(error.message.contains("writable by other people"));
    assert!(error.message.contains("~/.config/awna/services.d"));
    assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
}
#[test]
fn install_invalid_path_creates_nothing() {
    let s = Scratch::new();
    assert!(install_in(&s.0, Path::new("relative/voice")).is_err());
    assert!(!s.0.join(".config").exists());
}
#[test]
fn install_follows_a_safe_folder_link() {
    let s = Scratch::new();
    let target = s.0.join("manifests");
    fs::create_dir(&target).unwrap();
    fs::create_dir_all(s.0.join(".config/awna")).unwrap();
    symlink(&target, services_dir(&s.0)).unwrap();
    install_in(&s.0, Path::new(VOICE)).unwrap();
    assert!(target.join(FILE).is_file());
}
#[test]
fn install_cleans_temp_after_rename_failure_and_keeps_existing_temp() {
    let s = Scratch::new();
    let dir = services_dir(&s.0);
    fs::create_dir_all(dir.join(FILE)).unwrap();
    assert!(install_in(&s.0, Path::new(VOICE)).is_err());
    let temp = dir.join(format!(".voice.toml.{}.tmp", std::process::id()));
    assert!(!temp.exists());
    fs::remove_dir(dir.join(FILE)).unwrap();
    fs::write(&temp, "keep").unwrap();
    assert!(install_in(&s.0, Path::new(VOICE)).is_err());
    assert_eq!(fs::read_to_string(temp).unwrap(), "keep");
    assert!(!dir.join(FILE).exists());
}
#[test]
fn uninstall_removes_only_voices_file() {
    let s = Scratch::new();
    let path = install_in(&s.0, Path::new(VOICE)).unwrap();
    let other = path.with_file_name("other.toml");
    fs::write(&other, "keep").unwrap();
    assert!(uninstall_in(&s.0).unwrap());
    assert!(!path.exists());
    assert!(!uninstall_in(&s.0).unwrap());
    assert_eq!(fs::read_to_string(other).unwrap(), "keep");
}
#[test]
fn rows_have_exact_json_for_all_four_state_pairs() {
    for (running, paused, expected) in [
        (
            false,
            false,
            r#"{"services":[{"id":"voice.host","name":"Assistant host","group":"Voice","state":"off","logs":[],"on":["/tmp/voice","service","start"],"off":["/tmp/voice","service","stop"]},{"id":"voice.weekly-learning","name":"Weekly learning","group":"Voice","state":"on","logs":[],"on":["/tmp/voice","growth","resume"],"off":["/tmp/voice","growth","pause"]}]}"#,
        ),
        (
            true,
            false,
            r#"{"services":[{"id":"voice.host","name":"Assistant host","group":"Voice","state":"running","logs":[],"on":["/tmp/voice","service","start"],"off":["/tmp/voice","service","stop"]},{"id":"voice.weekly-learning","name":"Weekly learning","group":"Voice","state":"on","logs":[],"on":["/tmp/voice","growth","resume"],"off":["/tmp/voice","growth","pause"]}]}"#,
        ),
        (
            false,
            true,
            r#"{"services":[{"id":"voice.host","name":"Assistant host","group":"Voice","state":"off","logs":[],"on":["/tmp/voice","service","start"],"off":["/tmp/voice","service","stop"]},{"id":"voice.weekly-learning","name":"Weekly learning","group":"Voice","state":"paused","logs":[],"on":["/tmp/voice","growth","resume"],"off":["/tmp/voice","growth","pause"]}]}"#,
        ),
        (
            true,
            true,
            r#"{"services":[{"id":"voice.host","name":"Assistant host","group":"Voice","state":"running","logs":[],"on":["/tmp/voice","service","start"],"off":["/tmp/voice","service","stop"]},{"id":"voice.weekly-learning","name":"Weekly learning","group":"Voice","state":"paused","logs":[],"on":["/tmp/voice","growth","resume"],"off":["/tmp/voice","growth","pause"]}]}"#,
        ),
    ] {
        assert_eq!(
            serde_json::to_string(&rows(Path::new("/tmp/voice"), running, paused)).unwrap(),
            expected
        );
    }
}

#[cfg(target_os = "macos")]
fn app_fixture(s: &Scratch, executable: &str) -> PathBuf {
    let bundle = s.0.join("Voice.app");
    fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
    fs::write(bundle.join("Contents/Info.plist"), format!(r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleExecutable</key><string>{executable}</string></dict></plist>"#)).unwrap();
    fs::write(bundle.join("Contents/MacOS/voice"), "").unwrap();
    fs::write(bundle.join("Contents/MacOS/voice-app"), "").unwrap();
    bundle
}
#[cfg(target_os = "macos")]
#[test]
fn app_reads_bundle_executable() {
    let s = Scratch::new();
    let bundle = app_fixture(&s, "voice-app");
    let app = app_of(&bundle.join("Contents/MacOS/voice")).unwrap();
    assert_eq!(app.executable, bundle.join("Contents/MacOS/voice-app"));
    assert_eq!(app.bundle, bundle);
}
#[test]
fn app_refuses_binary_outside_bundle() {
    assert!(app_of(Path::new(VOICE).with_file_name("../../voice").as_path()).is_none());
    assert!(app_of(Path::new("/tmp/voice")).is_none());
}
#[cfg(target_os = "macos")]
#[test]
fn app_refuses_missing_plist_and_executable_with_slash() {
    let s = Scratch::new();
    let bundle = app_fixture(&s, "bad/name");
    let voice = bundle.join("Contents/MacOS/voice");
    assert!(app_of(&voice).is_none());
    fs::remove_file(bundle.join("Contents/Info.plist")).unwrap();
    assert!(app_of(&voice).is_none());
}

#[derive(Default)]
struct Fake {
    finds: RefCell<VecDeque<Vec<i32>>>,
    calls: RefCell<Vec<String>>,
    sleeps: RefCell<Vec<Duration>>,
    fail_find: bool,
    fail_open: bool,
    terminate_error: Option<i32>,
    fail_terminate_pid: Option<i32>,
}
impl Fake {
    fn with_finds(finds: &[&[i32]]) -> Self {
        Self {
            finds: RefCell::new(finds.iter().map(|p| p.to_vec()).collect()),
            ..Self::default()
        }
    }
}
impl Processes for Fake {
    fn find(&self, executable: &Path) -> io::Result<Vec<i32>> {
        self.calls
            .borrow_mut()
            .push(format!("find {}", executable.display()));
        if self.fail_find {
            return Err(io::Error::other("unreadable"));
        }
        let mut finds = self.finds.borrow_mut();
        Ok(if finds.len() > 1 {
            finds.pop_front().unwrap()
        } else {
            finds.front().cloned().unwrap_or_default()
        })
    }
    fn terminate(&self, pid: i32) -> io::Result<()> {
        self.calls.borrow_mut().push(format!("terminate {pid}"));
        if self.fail_terminate_pid == Some(pid) {
            return Err(io::Error::from_raw_os_error(libc::EPERM));
        }
        match self.terminate_error {
            Some(errno) => Err(io::Error::from_raw_os_error(errno)),
            None => Ok(()),
        }
    }
    fn open_hidden(&self, bundle: &Path) -> io::Result<()> {
        self.calls
            .borrow_mut()
            .push(format!("open {}", bundle.display()));
        if self.fail_open {
            Err(io::Error::other("unavailable"))
        } else {
            Ok(())
        }
    }
    fn sleep(&self, duration: Duration) {
        self.sleeps.borrow_mut().push(duration);
    }
}
fn app() -> App {
    App {
        bundle: "/tmp/Voice.app".into(),
        executable: "/tmp/Voice.app/Contents/MacOS/voice-app".into(),
    }
}
#[test]
fn start_does_not_open_a_running_app() {
    let p = Fake::with_finds(&[&[11]]);
    assert!(matches!(
        start_with(&p, &app()).unwrap(),
        Started::AlreadyRunning
    ));
    assert_eq!(
        *p.calls.borrow(),
        ["find /tmp/Voice.app/Contents/MacOS/voice-app"]
    );
}
#[test]
fn start_opens_hidden_once() {
    let p = Fake::default();
    assert!(matches!(start_with(&p, &app()).unwrap(), Started::Started));
    assert_eq!(
        *p.calls.borrow(),
        [
            "find /tmp/Voice.app/Contents/MacOS/voice-app",
            "open /tmp/Voice.app"
        ]
    );
}
#[test]
fn start_reports_find_and_open_errors() {
    for p in [
        Fake {
            fail_find: true,
            ..Fake::default()
        },
        Fake {
            fail_open: true,
            ..Fake::default()
        },
    ] {
        assert_eq!(
            start_with(&p, &app()).err().unwrap().message,
            "Voice couldn't start. Open it from your Applications folder instead."
        );
    }
}
#[test]
fn stop_does_nothing_when_not_running() {
    let p = Fake::default();
    assert!(matches!(
        stop_with(
            &p,
            &app(),
            Duration::from_secs(10),
            Duration::from_millis(100)
        )
        .unwrap(),
        Stopped::NotRunning
    ));
    assert_eq!(
        *p.calls.borrow(),
        ["find /tmp/Voice.app/Contents/MacOS/voice-app"]
    );
    assert!(p.sleeps.borrow().is_empty());
}
#[test]
fn stop_terminates_each_pid_and_polls_until_gone() {
    let p = Fake::with_finds(&[&[11, 12], &[11], &[]]);
    assert!(matches!(
        stop_with(
            &p,
            &app(),
            Duration::from_secs(10),
            Duration::from_millis(100)
        )
        .unwrap(),
        Stopped::Stopped
    ));
    assert_eq!(
        *p.calls.borrow(),
        [
            "find /tmp/Voice.app/Contents/MacOS/voice-app",
            "terminate 11",
            "terminate 12",
            "find /tmp/Voice.app/Contents/MacOS/voice-app",
            "find /tmp/Voice.app/Contents/MacOS/voice-app"
        ]
    );
    assert_eq!(*p.sleeps.borrow(), [Duration::from_millis(100); 2]);
}
#[test]
fn stop_times_out_after_exact_wait() {
    for (seconds, expected) in [
        (
            10,
            "Voice didn't quit within 10 seconds. Quit it from its menu instead.",
        ),
        (
            3,
            "Voice didn't quit within 3 seconds. Quit it from its menu instead.",
        ),
    ] {
        let p = Fake::with_finds(&[&[11]]);
        assert_eq!(
            stop_with(
                &p,
                &app(),
                Duration::from_secs(seconds),
                Duration::from_millis(100)
            )
            .err()
            .unwrap()
            .message,
            expected
        );
        assert_eq!(
            *p.sleeps.borrow(),
            vec![Duration::from_millis(100); seconds as usize * 10]
        );
    }
}
#[test]
fn stop_signals_every_pid_even_when_one_fails() {
    let p = Fake {
        fail_terminate_pid: Some(11),
        ..Fake::with_finds(&[&[11, 12]])
    };
    assert_eq!(
        stop_with(
            &p,
            &app(),
            Duration::from_secs(10),
            Duration::from_millis(100)
        )
        .err()
        .unwrap()
        .message,
        "Voice couldn't quit. Quit it from its menu instead."
    );
    assert_eq!(
        *p.calls.borrow(),
        [
            "find /tmp/Voice.app/Contents/MacOS/voice-app",
            "terminate 11",
            "terminate 12",
        ]
    );
    assert!(p.sleeps.borrow().is_empty());
}
#[test]
fn stop_reports_terminate_errors_but_accepts_esrch() {
    let p = Fake {
        terminate_error: Some(libc::EPERM),
        ..Fake::with_finds(&[&[11]])
    };
    assert_eq!(
        stop_with(
            &p,
            &app(),
            Duration::from_secs(10),
            Duration::from_millis(100)
        )
        .err()
        .unwrap()
        .message,
        "Voice couldn't quit. Quit it from its menu instead."
    );
    let p = Fake {
        terminate_error: Some(libc::ESRCH),
        ..Fake::with_finds(&[&[11], &[]])
    };
    assert!(matches!(
        stop_with(
            &p,
            &app(),
            Duration::from_secs(10),
            Duration::from_millis(100)
        )
        .unwrap(),
        Stopped::Stopped
    ));
}
#[test]
fn host_state_handles_missing_app_and_find_errors() {
    let p = Fake {
        fail_find: true,
        ..Fake::default()
    };
    assert!(!host_running(&p, None));
    assert!(p.calls.borrow().is_empty());
    assert!(!host_running(&p, Some(&app())));
    assert!(host_running(&Fake::with_finds(&[&[11]]), Some(&app())));
}
#[cfg(target_os = "macos")]
#[test]
fn system_refuses_nonpositive_pids() {
    // Check the guard before exercising it: a regression must never signal a process group.
    let source = include_str!("../services.rs");
    let guard = source.find("if pid <= 0").expect("missing PID guard");
    assert!(guard < source.find("libc::kill(").unwrap());
    for pid in [0, -1] {
        assert_eq!(
            System.terminate(pid).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
}
#[cfg(target_os = "macos")]
#[test]
fn system_finds_own_executable_only() {
    let executable = std::env::current_exe().unwrap().canonicalize().unwrap();
    assert!(
        System
            .find(&executable)
            .unwrap()
            .contains(&(std::process::id() as i32))
    );
    assert!(
        System
            .find(Path::new("/nonexistent/voice-services-test"))
            .unwrap()
            .is_empty()
    );
}
