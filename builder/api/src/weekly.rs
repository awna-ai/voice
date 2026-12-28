//! Weekly learning while Voice runs, on the computer named in each assistant's settings.
use crate::{
    assistants::{failure, home},
    dto::{Failure, RefreshApplied, RefreshApplyRequest, SlugRequest},
    review,
    save::UnattendedSave,
};
use std::{
    cell::Cell,
    collections::HashMap,
    fs::{self, File, OpenOptions},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::fs::OpenOptionsExt,
    },
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex, Once},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use voice_agent::claude;
use voice_core::{assistants, error::Error, member::weekly_learning_computer};
use voice_grow::{
    practice,
    record::Status,
    refresh,
    schedule::{self, LocalWall, Outcome, Practice, ScheduleLine},
    store::{APPLY_RETRY_V1, ApplyRetry, Store, utc_stamp},
    text,
};
use voice_ingest::filters::Filters;

const PAUSE: &str =
    "Voice couldn't pause weekly learning. Its pause file must be a regular file in a real folder.";
const RESUME: &str =
    "Voice couldn't turn weekly learning back on. Check its pause file, then try again.";
const HOME: &str = "Voice couldn't find your home folder for weekly learning.";
const LOG: &str =
    "Voice couldn't read or save an assistant's weekly learning log, so it skipped that assistant.";

const UNSAVED_LOG: &str =
    "Voice couldn't save this assistant's weekly learning log, so it won't draft again this week.";
static UNSAVED: LazyLock<Mutex<HashMap<(PathBuf, String), SystemTime>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

const SETTLE: &str =
    "Voice couldn't read an answer to an assistant's waiting change, so it skipped that assistant.";
const APPLY_FAILED: &str =
    "Voice couldn't test an approved change, so it will try again in an hour.";
const APPLY_STOPPED: &str = "Voice couldn't test an approved change after three tries, so it stopped trying. Open the assistant's Review page to test it.";
const APPLY_UNCOUNTED: &str = "Voice couldn't keep count of a failed approved change, so it stopped trying. Open the assistant's Review page to test it.";
const APPLY_UNFINISHED: &str = "Voice tested an approved change but couldn't finish it. Open the assistant's Review page to check it.";
const SAVE_FAILED: &str =
    "Voice kept an approved change but couldn't save the assistant. Open its Save page to save it.";
const LEFT_FOR_SAVE_PAGE: &str =
    "Voice kept an approved change. Open the assistant's Save page to save it.";
type FailedApplyKey = (PathBuf, String, String);
struct FailedApply {
    at: SystemTime,
    failures: u8,
}
static FAILED_APPLY: LazyLock<Mutex<HashMap<FailedApplyKey, FailedApply>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

// Hold every parent descriptor so a replaced folder cannot redirect a pause or resume.
fn voice_folder(home: &Path, create: bool) -> std::io::Result<File> {
    let mut folder = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(home)?;
    for name in [c".claude", c"voice"] {
        // SAFETY: the parent descriptor and terminated name are live; mkdirat transfers no ownership.
        if create && unsafe { libc::mkdirat(folder.as_raw_fd(), name.as_ptr(), 0o700) } < 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() != std::io::ErrorKind::AlreadyExists {
                return Err(error);
            }
        }
        // SAFETY: the descriptor and C string remain live; flags refuse links and nonfolders.
        let fd = unsafe {
            libc::openat(
                folder.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: openat returned a new descriptor, owned exactly once by File.
        folder = unsafe { File::from_raw_fd(fd) };
    }
    Ok(folder)
}

/// The weekly run's lock on Voice's folder: one run at a time on this computer. Dropping it unlocks the folder
/// itself, because closing the descriptor alone leaves the lock with any child another thread is starting, until that
/// child execs, and the next check would find it held and do nothing.
struct RunLock(File);
impl RunLock {
    /// `None` when another run holds the folder.
    fn take(folder: File) -> Option<Self> {
        // SAFETY: the folder descriptor is live and flock does not transfer its ownership.
        let locked = unsafe { libc::flock(folder.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0;
        locked.then(|| Self(folder))
    }
}
impl Drop for RunLock {
    fn drop(&mut self) {
        // SAFETY: the descriptor stays live until this returns. A failed unlock still ends at the close.
        unsafe { libc::flock(self.0.as_raw_fd(), libc::LOCK_UN) };
    }
}

pub fn pause_in(home: &Path) -> Result<(), Failure> {
    let folder = voice_folder(home, true).map_err(|_| failure(PAUSE))?;
    // SAFETY: folder is live and the name is terminated. O_NONBLOCK avoids waiting on a stray pipe.
    let fd = unsafe {
        libc::openat(
            folder.as_raw_fd(),
            c"weekly-learning-paused".as_ptr(),
            libc::O_WRONLY | libc::O_CREAT | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
            0o600,
        )
    };
    if fd < 0 {
        return Err(failure(PAUSE));
    }
    // SAFETY: openat returned a new descriptor, now owned exactly once.
    let file = unsafe { File::from_raw_fd(fd) };
    if !file.metadata().map_err(|_| failure(PAUSE))?.is_file() {
        return Err(failure(PAUSE));
    }
    Ok(())
}
pub fn resume_in(home: &Path) -> Result<(), Failure> {
    let folder = match voice_folder(home, false) {
        Ok(folder) => folder,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err(failure(RESUME)),
    };
    // SAFETY: the directory descriptor and name remain live; unlinkat removes a final link itself.
    if unsafe { libc::unlinkat(folder.as_raw_fd(), c"weekly-learning-paused".as_ptr(), 0) } == 0 {
        return Ok(());
    }
    if std::io::Error::last_os_error().kind() == std::io::ErrorKind::NotFound {
        Ok(())
    } else {
        Err(failure(RESUME))
    }
}
pub fn paused_in(home: &Path) -> bool {
    !matches!(fs::symlink_metadata(home.join(".claude/voice/weekly-learning-paused")), Err(error) if error.kind() == std::io::ErrorKind::NotFound)
}
pub fn pause() -> Result<(), Failure> {
    pause_in(&home(HOME)?)
}
pub fn resume() -> Result<(), Failure> {
    resume_in(&home(HOME)?)
}

fn local_wall(now: SystemTime) -> Option<LocalWall> {
    let seconds = libc::time_t::try_from(now.duration_since(UNIX_EPOCH).ok()?.as_secs()).ok()?;
    // SAFETY: tm is plain data; all-zero is valid and localtime_r fills it.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: tzset reads the time zone setting; localtime_r gets valid pointers to live values.
    let filled = unsafe {
        tzset();
        !libc::localtime_r(&seconds, &mut tm).is_null()
    };
    filled.then_some(LocalWall {
        weekday: tm.tm_wday as u8,
        hour: tm.tm_hour as u8,
        minute: tm.tm_min as u8,
        second: tm.tm_sec as u8,
    })
}
unsafe extern "C" {
    fn tzset();
}

pub struct Ran {
    pub slug: String,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterApply {
    Saved,
    NoSave,
    LeftForSavePage,
    SaveFailed,
    Reverted,
    Failed,
}

pub struct Applied {
    pub slug: String,
    pub change: String,
    pub after: AfterApply,
}

pub fn apply_approved_in(
    home: &Path,
    now: SystemTime,
    this_computer: Option<&str>,
    apply: &mut dyn FnMut(&str, &str) -> Result<RefreshApplied, Failure>,
    save: &mut dyn FnMut(&str) -> Result<UnattendedSave, Failure>,
) -> Vec<Applied> {
    if paused_in(home) {
        return vec![];
    }
    let listed = match assistants::list(home) {
        Ok(listed) => listed,
        Err(_) => {
            eprintln!("Voice couldn't look for assistants for weekly learning.");
            return vec![];
        }
    };
    if !listed
        .iter()
        .any(|entry| weekly_learning_computer(&entry.member).is_some())
    {
        return vec![];
    }
    let folder = match voice_folder(home, true) {
        Ok(folder) => folder,
        Err(_) => {
            eprintln!("{LOG}");
            return vec![];
        }
    };
    let Some(_run_lock) = RunLock::take(folder) else {
        return vec![];
    };
    let mut ran = vec![];
    for listed in listed {
        if paused_in(home) {
            break;
        }
        let Some(computer) = weekly_learning_computer(&listed.member) else {
            continue;
        };
        if !voice_save::computer::valid_computer_name(computer) || this_computer != Some(computer) {
            continue;
        }
        let Ok(store) = Store::open(home, &listed.member) else {
            eprintln!("{LOG}");
            continue;
        };
        if voice_grow::waiting::settle(&store, &listed.dir, &utc_stamp(now)).is_err() {
            eprintln!("{SETTLE}");
            continue;
        }
        let proposal = match refresh::waiting(&store, &listed.dir) {
            Ok(Some((proposal, true))) => proposal,
            Ok(None) | Ok(Some((_, false))) => continue,
            Err(Error::Invalid(message)) if message == text::NOT_BUILT => continue,
            Err(_) => {
                eprintln!("{LOG}");
                continue;
            }
        };
        let approval = match store.approvals() {
            Ok(approvals) => match approvals.into_iter().find(|a| a.proposal == proposal.id) {
                Some(approval) => approval,
                None => {
                    eprintln!("{LOG}");
                    continue;
                }
            },
            Err(_) => {
                eprintln!("{LOG}");
                continue;
            }
        };
        let retry = match store.apply_retry() {
            Ok(retry) => retry.filter(|r| r.proposal == proposal.id && r.approval == approval.id),
            Err(_) => {
                eprintln!("{LOG}");
                continue;
            }
        };
        let seconds = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        if retry
            .as_ref()
            .is_some_and(|r| r.failures >= 3 || seconds.saturating_sub(r.at) < 3600)
        {
            continue;
        }
        let key = (
            home.to_path_buf(),
            listed.member.slug.clone(),
            proposal.id.clone(),
        );
        let blocked = FAILED_APPLY.lock().map_or(true, |failed| {
            failed.get(&key).is_some_and(|failure| {
                failure.failures >= 3
                    || now.duration_since(failure.at).unwrap_or_default()
                        < Duration::from_secs(3600)
            })
        });
        if blocked {
            continue;
        }
        let after = match catch_unwind(AssertUnwindSafe(|| {
            apply(&listed.member.slug, &proposal.id)
        })) {
            Err(_) | Ok(Err(_)) => {
                let count_failure = match refresh::waiting(&store, &listed.dir) {
                    Ok(Some((waiting, true))) => waiting.id == proposal.id,
                    Err(_) => true,
                    Ok(_) => false,
                };
                if count_failure {
                    let failures = if let Ok(mut failed) = FAILED_APPLY.lock() {
                        let failure = failed.entry(key.clone()).or_insert(FailedApply {
                            at: now,
                            failures: 0,
                        });
                        failure.at = now;
                        failure.failures = failure
                            .failures
                            .max(retry.as_ref().map_or(0, |r| r.failures))
                            .saturating_add(1)
                            .min(3);
                        failure.failures
                    } else {
                        3
                    };
                    let record = ApplyRetry {
                        schema: APPLY_RETRY_V1.into(),
                        proposal: proposal.id.clone(),
                        approval: approval.id,
                        failures,
                        at: seconds,
                    };
                    if store.save_apply_retry(&record).is_err() {
                        if let Ok(mut failed) = FAILED_APPLY.lock() {
                            failed.insert(
                                key,
                                FailedApply {
                                    at: now,
                                    failures: 3,
                                },
                            );
                        }
                        eprintln!("{APPLY_UNCOUNTED}");
                    } else {
                        eprintln!(
                            "{}",
                            if failures >= 3 {
                                APPLY_STOPPED
                            } else {
                                APPLY_FAILED
                            }
                        );
                    }
                } else {
                    if let Ok(mut failed) = FAILED_APPLY.lock() {
                        failed.remove(&key);
                    }
                    eprintln!("{APPLY_UNFINISHED}");
                }
                AfterApply::Failed
            }
            Ok(Ok(applied)) if !applied.kept => AfterApply::Reverted,
            Ok(Ok(_)) => match save(&listed.member.slug) {
                Ok(UnattendedSave::Saved(_)) => AfterApply::Saved,
                Ok(UnattendedSave::NotSetUp) => AfterApply::NoSave,
                Ok(UnattendedSave::LeftForSavePage) => {
                    eprintln!("{LEFT_FOR_SAVE_PAGE}");
                    AfterApply::LeftForSavePage
                }
                Err(_) => {
                    eprintln!("{SAVE_FAILED}");
                    AfterApply::SaveFailed
                }
            },
        };
        ran.push(Applied {
            slug: listed.member.slug,
            change: proposal.id,
            after,
        });
    }
    ran
}

pub fn run_due_in(
    home: &Path,
    now: SystemTime,
    wall: LocalWall,
    this_computer: Option<&str>,
    draft: &mut dyn FnMut(&str) -> Result<Option<String>, Failure>,
    backtest: &mut dyn FnMut(&str) -> Result<Option<String>, Failure>,
    practice: &mut dyn FnMut(&str) -> Result<Option<String>, Failure>,
) -> Vec<Ran> {
    if paused_in(home) {
        return vec![];
    }
    let listed = match assistants::list(home) {
        Ok(listed) => listed,
        Err(_) => {
            eprintln!("Voice couldn't look for assistants for weekly learning.");
            return vec![];
        }
    };
    if !listed
        .iter()
        .any(|entry| weekly_learning_computer(&entry.member).is_some())
    {
        return vec![];
    }
    let folder = match voice_folder(home, true) {
        Ok(folder) => folder,
        Err(_) => {
            eprintln!("{LOG}");
            return vec![];
        }
    };
    // A separate directory lock spans drafting without holding the drafter's state lock.
    let Some(_run_lock) = RunLock::take(folder) else {
        return vec![];
    };
    let slot = schedule::week_start(now, wall);
    let mut ran = vec![];
    for listed in listed {
        if paused_in(home) {
            break;
        }
        let Some(computer) = weekly_learning_computer(&listed.member) else {
            continue;
        };
        let Ok(store) = Store::open(home, &listed.member) else {
            eprintln!("{LOG}");
            continue;
        };
        if voice_save::computer::valid_computer_name(computer) && this_computer == Some(computer) {
            let kept = (|| {
                if let Some(round) = practice::read(&store)?
                    && round.answer.is_some()
                    && round.closed.is_none()
                {
                    let filters = Filters::compile(&listed.member.filters)?;
                    practice::keep_answers(&store, &listed.member, &filters, &utc_stamp(now))?;
                }
                Ok::<(), Error>(())
            })();
            if kept.is_err() {
                eprintln!(
                    "Voice couldn't read or keep an assistant's practice round. It tries again at the next check."
                );
            }
        }
        let lines = match store.schedule_lines() {
            Ok(lines) => lines,
            Err(_) => {
                eprintln!("{LOG}");
                continue;
            }
        };
        if !schedule::due(&lines, slot, now) {
            continue;
        }
        let mut line = ScheduleLine {
            schema: schedule::SCHEMA.into(),
            at: utc_stamp(now),
            week: utc_stamp(slot),
            outcome: Outcome::Failed,
            change: None,
            new_cases: None,
            computer: None,
            detail: None,
            practice: None,
            practice_round: None,
            practice_detail: None,
        };
        let key = (home.to_path_buf(), listed.member.slug.clone());
        let called_drafter = Cell::new(false);
        if !voice_save::computer::valid_computer_name(computer) {
            line.detail = Some("The computer named for weekly learning isn't a valid computer name. Check the assistant's settings.".into());
        } else if this_computer != Some(computer) {
            line.outcome = Outcome::OtherComputer;
            line.computer = Some(computer.into());
            if this_computer.is_none() {
                line.detail = Some("Voice couldn't read this computer's name.".into());
            }
        } else {
            decide(
                &store,
                &listed.dir,
                &listed.member.slug,
                &mut line,
                &mut |slug| {
                    let blocked = UNSAVED.lock().map_or(true, |unsaved| {
                        unsaved
                            .get(&key)
                            .is_some_and(|stored_slot| schedule::same_week(*stored_slot, slot))
                    });
                    if blocked {
                        return Err(failure(UNSAVED_LOG));
                    }
                    called_drafter.set(true);
                    draft(slug)
                },
                &mut |slug| {
                    let blocked = UNSAVED.lock().map_or(true, |unsaved| {
                        unsaved
                            .get(&key)
                            .is_some_and(|stored_slot| schedule::same_week(*stored_slot, slot))
                    });
                    if blocked {
                        return Err(failure(UNSAVED_LOG));
                    }
                    called_drafter.set(true);
                    backtest(slug)
                },
            );
            if !paused_in(home) {
                practise(&store, slot, &lines, &mut line, &mut |slug| {
                    let blocked = UNSAVED.lock().map_or(true, |unsaved| {
                        unsaved
                            .get(&key)
                            .is_some_and(|stored_slot| schedule::same_week(*stored_slot, slot))
                    });
                    if blocked {
                        return Err(failure(UNSAVED_LOG));
                    }
                    called_drafter.set(true);
                    practice(slug)
                });
            }
        }
        match store.append_schedule_line(&line) {
            Ok(()) => ran.push(Ran {
                slug: listed.member.slug,
                outcome: line.outcome,
            }),
            Err(_) => {
                if called_drafter.get()
                    && let Ok(mut unsaved) = UNSAVED.lock()
                {
                    unsaved.insert(key, slot);
                }
                eprintln!("{LOG}");
            }
        }
    }
    ran
}

fn practise(
    store: &Store,
    slot: SystemTime,
    lines: &[ScheduleLine],
    line: &mut ScheduleLine,
    practice: &mut dyn FnMut(&str) -> Result<Option<String>, Failure>,
) {
    match practice::read(store) {
        Err(_) => {
            line.practice = Some(Practice::Failed);
            line.practice_detail = Some(
                "Voice couldn't read the assistant's practice round, so it didn't draft a new one."
                    .into(),
            );
            return;
        }
        Ok(Some(round)) if round.closed.is_none() => {
            line.practice = Some(Practice::Waiting);
            line.practice_round = Some(round.round);
            return;
        }
        Ok(Some(round))
            if schedule::parse_stamp(&round.drafted).is_some_and(|drafted| {
                drafted
                    .duration_since(slot)
                    .is_ok_and(|d| d < Duration::from_secs(336 * 3600))
            }) =>
        {
            return;
        }
        Ok(_) => {}
    }
    if lines.iter().any(|line| {
        line.practice == Some(Practice::Drafted)
            && schedule::parse_stamp(&line.week).is_some_and(|week| schedule::same_week(week, slot))
    }) {
        return;
    }
    match practice(store.slug()) {
        Ok(Some(id)) => {
            line.practice = Some(Practice::Drafted);
            line.practice_round = Some(id);
        }
        Ok(None) => line.practice = Some(Practice::NothingToPractise),
        Err(error) => {
            line.practice = Some(Practice::Failed);
            line.practice_detail = Some(error.message);
        }
    }
}

fn decide(
    store: &Store,
    member_dir: &Path,
    slug: &str,
    line: &mut ScheduleLine,
    draft: &mut dyn FnMut(&str) -> Result<Option<String>, Failure>,
    backtest: &mut dyn FnMut(&str) -> Result<Option<String>, Failure>,
) {
    match refresh::waiting(store, member_dir) {
        Ok(Some((proposal, _))) => {
            line.outcome = Outcome::Waiting;
            line.change = Some(proposal.id);
            return;
        }
        Ok(None) => {}
        Err(_) => {
            line.detail = Some("Voice couldn't read the assistant's waiting change.".into());
            return;
        }
    }
    let month = &line.at[..7];
    let recorded = match schedule::backtested_month(store) {
        Ok(recorded) => recorded,
        Err(_) => {
            line.detail = Some("Voice couldn't read the assistant's monthly backtest record, so it didn't backtest or draft this time.".into());
            return;
        }
    };
    if recorded.as_deref() != Some(month) {
        if schedule::record_backtested_month(store, month).is_err() {
            line.detail = Some("Voice couldn't save the assistant's monthly backtest record, so it didn't backtest.".into());
            return;
        }
        match backtest(slug) {
            Ok(Some(id)) => match store.cases() {
                Ok(cases) => {
                    line.outcome = Outcome::Backtested;
                    line.change = Some(id);
                    line.new_cases = Some(
                        cases
                            .iter()
                            .filter(|case| case.status == Status::New)
                            .count(),
                    );
                }
                Err(_) => {
                    line.detail = Some("Voice couldn't read the assistant's kept cases.".into())
                }
            },
            Ok(None) => line.outcome = Outcome::BacktestedNothing,
            Err(error) => line.detail = Some(error.message),
        }
        return;
    }
    let count = match store.cases() {
        Ok(cases) => cases
            .iter()
            .filter(|case| case.status == Status::New)
            .count(),
        Err(_) => {
            line.detail = Some("Voice couldn't read the assistant's kept cases.".into());
            return;
        }
    };
    if count < schedule::MIN_NEW_CASES {
        line.outcome = Outcome::TooFew;
        line.new_cases = Some(count);
        return;
    }
    match draft(slug) {
        Ok(Some(id)) => {
            line.outcome = Outcome::Drafted;
            line.change = Some(id);
            line.new_cases = Some(count);
        }
        Ok(None) => line.outcome = Outcome::NothingNew,
        Err(error) => line.detail = Some(error.message),
    }
}

pub fn run_due() -> Vec<Ran> {
    let home = match home(HOME) {
        Ok(home) => home,
        Err(error) => {
            eprintln!("{}", error.message);
            return vec![];
        }
    };
    if paused_in(&home) {
        return vec![];
    }
    let now = SystemTime::now();
    let Some(wall) = local_wall(now) else {
        return vec![];
    };
    let computer = voice_save::computer::name();
    apply_approved_in(
        &home,
        now,
        computer.as_deref(),
        &mut |slug, id| {
            review::apply_refresh_in(
                &home,
                std::env::var_os("PATH").as_deref(),
                &claude::fallbacks(&home),
                RefreshApplyRequest {
                    slug: slug.into(),
                    id: id.into(),
                },
                &mut |_| {},
            )
        },
        &mut |slug| crate::save::save_unattended(SlugRequest { slug: slug.into() }),
    );
    run_due_in(
        &home,
        now,
        wall,
        computer.as_deref(),
        &mut |slug| {
            review::draft_refresh_in(
                &home,
                std::env::var_os("PATH").as_deref(),
                &claude::fallbacks(&home),
                SlugRequest { slug: slug.into() },
            )
            .map(|drafted| drafted.change.map(|change| change.id))
        },
        &mut |slug| {
            review::backtest_refresh_in(
                &home,
                std::env::var_os("PATH").as_deref(),
                &claude::fallbacks(&home),
                SlugRequest { slug: slug.into() },
            )
            .map(|drafted| drafted.change.map(|change| change.id))
        },
        &mut |slug| {
            review::practice_draft_in(
                &home,
                std::env::var_os("PATH").as_deref(),
                &claude::fallbacks(&home),
                SlugRequest { slug: slug.into() },
            )
        },
    )
}

pub fn start_on_launch() {
    static START: Once = Once::new();
    START.call_once(|| {
        if std::thread::Builder::new()
            .name("weekly-learning".into())
            .spawn(|| {
                loop {
                    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(run_due)).is_err() {
                        eprintln!("Voice's weekly learning stopped on an error; it tries again in five minutes.");
                    }
                    std::thread::sleep(Duration::from_secs(300));
                }
            })
            .is_err()
        {
            eprintln!("Voice couldn't start weekly learning. Close it and open it again.");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_wall_advances_one_weekday_in_twenty_four_hours() {
        let first = UNIX_EPOCH + Duration::from_secs(1_772_443_800);
        let a = local_wall(first).unwrap();
        let b = local_wall(first + Duration::from_secs(86400)).unwrap();
        for wall in [a, b] {
            assert!(wall.weekday <= 6);
            assert!(wall.hour < 24);
            assert!(wall.minute < 60);
            assert!(wall.second < 60);
        }
        assert_eq!(b.weekday, (a.weekday + 1) % 7);
    }
    #[test]
    fn monthly_record_write_failure_sets_failed_detail() {
        use std::os::unix::fs::PermissionsExt;
        let home = std::env::temp_dir().join(format!("voice-month-write-{}", std::process::id()));
        fs::create_dir(&home).unwrap();
        let home = home.canonicalize().unwrap();
        crate::new_assistant_in(
            &home,
            &home.join(".claude"),
            crate::dto::NewAssistantRequest {
                name: "Wren".into(),
                pronouns: "she/her".into(),
                principal: "Robin".into(),
                principal_pronouns: "they/them".into(),
            },
        )
        .unwrap();
        let dir = home.join(".claude/crew/wren");
        let member = voice_core::member::read_member(&dir.join("member.json")).unwrap();
        let store = Store::open(&home, &member).unwrap();
        let folder = voice_ingest::private::private_folder(&home, "wren", "growth").unwrap();
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
        let mut line = ScheduleLine {
            schema: schedule::SCHEMA.into(),
            at: "2026-03-02T09:30:00Z".into(),
            week: "2026-03-02T09:30:00Z".into(),
            outcome: Outcome::Failed,
            change: None,
            new_cases: None,
            computer: None,
            detail: None,
            practice: None,
            practice_round: None,
            practice_detail: None,
        };
        decide(
            &store,
            &dir,
            "wren",
            &mut line,
            &mut |_| panic!("unexpected draft"),
            &mut |_| panic!("unexpected backtest"),
        );
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
        fs::remove_dir_all(home).unwrap();
        assert_eq!(line.outcome, Outcome::Failed);
        assert_eq!(
            line.detail.as_deref(),
            Some(
                "Voice couldn't save the assistant's monthly backtest record, so it didn't backtest."
            )
        );
    }
}
