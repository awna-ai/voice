//! The weekly learning slot and its private decision log.
use crate::{record::Record, store::utc_stamp};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    sync::LazyLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use voice_core::error::{Error, Result};

pub const MIN_NEW_CASES: usize = 20;
pub const SCHEMA: &str = "voice.weekly-learning/v1";

#[derive(Clone, Copy, Debug)]
pub struct LocalWall {
    pub weekday: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Drafted,
    NothingNew,
    TooFew,
    Waiting,
    OtherComputer,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduleLine {
    pub schema: String,
    pub at: String,
    pub outcome: Outcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_cases: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub computer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

static UTC_STAMP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])T([01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9]Z$"
).expect("UTC stamp pattern")
});
impl Record for ScheduleLine {
    const KIND: &'static str = "weekly learning log";
    fn check(&self) -> Result<()> {
        if self.schema != SCHEMA || !UTC_STAMP.is_match(&self.at) {
            return Err(Error::Invalid(
                "The weekly learning log is damaged. Voice left it unchanged.".into(),
            ));
        }
        Ok(())
    }
}

/// This is a wall-clock offset, so a week where clocks change can be off by up to an hour.
/// Comparing decision instants against the slot keeps that harmless (rule 9).
pub fn week_start(now: SystemTime, wall: LocalWall) -> SystemTime {
    let days = (i64::from(wall.weekday) + 6) % 7;
    let mut offset = days * 86400
        + i64::from(wall.hour) * 3600
        + i64::from(wall.minute) * 60
        + i64::from(wall.second)
        - 34200;
    if offset < 0 {
        offset += 604800;
    }
    let subseconds = now
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    now - Duration::from_nanos(u64::from(subseconds)) - Duration::from_secs(offset as u64)
}

pub fn due(lines: &[ScheduleLine], week_start: SystemTime, now: SystemTime) -> bool {
    let slot = utc_stamp(week_start);
    let mut failures = 0;
    let mut newest_failure: Option<&str> = None;
    for line in lines.iter().filter(|line| line.at >= slot) {
        if line.outcome != Outcome::Failed {
            return false;
        }
        failures += 1;
        newest_failure =
            Some(newest_failure.map_or(line.at.as_str(), |at| at.max(line.at.as_str())));
    }
    if failures >= 3 {
        return false;
    }
    let retry_before = utc_stamp(now - Duration::from_secs(3600));
    newest_failure.is_none_or(|at| at <= retry_before.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Store, utc_stamp};
    use serde_json::json;
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
        time::Duration,
    };
    use voice_core::member::Member;
    use voice_ingest::private::write_private_at;
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    // Monday, 2026-03-02, 09:30 UTC; wall times below use UTC as their local zone.
    fn slot() -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_772_443_800)
    }
    fn wall(weekday: u8, hour: u8, minute: u8, second: u8) -> LocalWall {
        LocalWall {
            weekday,
            hour,
            minute,
            second,
        }
    }
    fn line(at: SystemTime, outcome: Outcome) -> ScheduleLine {
        ScheduleLine {
            schema: SCHEMA.into(),
            at: utc_stamp(at),
            outcome,
            change: None,
            new_cases: None,
            computer: None,
            detail: None,
        }
    }
    #[test]
    fn monday_before_slot_uses_previous_monday() {
        assert_eq!(
            week_start(slot() - Duration::from_secs(1), wall(1, 9, 29, 59)),
            slot() - Duration::from_secs(604800)
        );
    }
    #[test]
    fn monday_at_slot_uses_that_instant_and_truncates_seconds() {
        assert_eq!(
            week_start(slot() + Duration::from_millis(999), wall(1, 9, 30, 0)),
            slot()
        );
    }
    #[test]
    fn wednesday_afternoon_uses_monday() {
        assert_eq!(
            week_start(slot() + Duration::from_secs(189000), wall(3, 14, 0, 0)),
            slot()
        );
    }
    #[test]
    fn sunday_night_uses_monday() {
        assert_eq!(
            week_start(slot() + Duration::from_secs(570540), wall(0, 23, 59, 0)),
            slot()
        );
    }
    #[test]
    fn due_uses_instants_finishes_outcomes_and_limits_retries() {
        let now = slot() + Duration::from_secs(7200);
        assert!(due(&[], slot(), now));
        assert!(due(
            &[line(slot() - Duration::from_secs(1), Outcome::TooFew)],
            slot(),
            now
        ));
        for outcome in [
            Outcome::Drafted,
            Outcome::NothingNew,
            Outcome::TooFew,
            Outcome::Waiting,
            Outcome::OtherComputer,
        ] {
            assert!(!due(&[line(slot(), outcome)], slot(), now));
        }
        assert!(!due(
            &[line(now - Duration::from_secs(1800), Outcome::Failed)],
            slot(),
            now
        ));
        assert!(due(
            &[line(now - Duration::from_secs(3660), Outcome::Failed)],
            slot(),
            now
        ));
        assert!(due(
            &[line(now - Duration::from_secs(3600), Outcome::Failed)],
            slot(),
            now
        ));
        let lines = vec![
            line(slot(), Outcome::Failed),
            line(slot() + Duration::from_secs(3600), Outcome::Failed),
            line(now, Outcome::Failed),
        ];
        assert!(!due(&lines, slot(), now + Duration::from_secs(7200)));
        // The newest failure controls the delay even when the file is out of order.
        assert!(!due(
            &[
                line(now - Duration::from_secs(1800), Outcome::Failed),
                line(slot(), Outcome::Failed)
            ],
            slot(),
            now
        ));
        assert!(!due(
            &[line(now + Duration::from_secs(3600), Outcome::TooFew)],
            slot(),
            now
        ));
    }
    struct Home(PathBuf);
    impl Home {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "voice-schedule-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn store(&self) -> Store {
            let mut value: serde_json::Value =
                serde_json::from_str(include_str!("../../../crew/_template/member.json")).unwrap();
            value["slug"] = json!("wren");
            let member: Member = serde_json::from_value(value).unwrap();
            Store::open(&self.0, &member).unwrap()
        }
        fn log(&self) -> PathBuf {
            self.0
                .join(".claude/state")
                .join(self.store().slug())
                .join("growth/schedule.jsonl")
        }
        fn write(&self, bytes: &[u8]) {
            write_private_at(
                &self.0,
                self.store().slug(),
                Some("growth"),
                "schedule.jsonl",
                bytes,
            )
            .unwrap();
        }
    }
    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn log_round_trip_is_private_and_omits_absent_fields() {
        let home = Home::new();
        let store = home.store();
        let mut saved = line(slot(), Outcome::Drafted);
        saved.change = Some("prop-2026-03-02-001".into());
        saved.new_cases = Some(24);
        store.append_schedule_line(&saved).unwrap();
        assert_eq!(store.schedule_lines().unwrap(), vec![saved]);
        assert_eq!(
            fs::metadata(home.log()).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(home.log().parent().unwrap())
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        let value: serde_json::Value =
            serde_json::from_slice(&fs::read(home.log()).unwrap()).unwrap();
        assert_eq!(value["at"], "2026-03-02T09:30:00Z");
        assert!(value.get("computer").is_none());
        assert!(value.get("detail").is_none());
    }
    #[test]
    fn log_refuses_unknown_fields_and_damaged_lines_without_appending() {
        let home = Home::new();
        let mut damaged = serde_json::to_value(line(slot(), Outcome::NothingNew)).unwrap();
        damaged["extra"] = json!(true);
        for bytes in [
            serde_json::to_vec(&damaged).unwrap(),
            b"not json\n".to_vec(),
        ] {
            home.write(&bytes);
            assert!(home.store().schedule_lines().is_err());
            assert!(
                home.store()
                    .append_schedule_line(&line(slot(), Outcome::NothingNew))
                    .is_err()
            );
            assert_eq!(fs::read(home.log()).unwrap(), bytes);
        }
    }
    #[test]
    fn log_refuses_wrong_schema_or_non_fixed_utc_stamp() {
        let home = Home::new();
        for (field, value) in [
            ("schema", "voice.weekly-learning/v2"),
            ("at", "2026-03-02T09:30:00+00:00"),
            ("at", "2026-03-02T09:30:00.1Z"),
            ("at", "garbage"),
        ] {
            let mut damaged = serde_json::to_value(line(slot(), Outcome::NothingNew)).unwrap();
            damaged[field] = json!(value);
            home.write(&serde_json::to_vec(&damaged).unwrap());
            assert!(
                home.store().schedule_lines().is_err(),
                "accepted {field}={value}"
            );
        }
    }
    #[test]
    fn log_never_follows_a_link() {
        let home = Home::new();
        home.write(b"");
        fs::remove_file(home.log()).unwrap();
        let target = home.0.join("outside");
        fs::write(&target, b"unchanged").unwrap();
        symlink(&target, home.log()).unwrap();
        assert!(home.store().schedule_lines().is_err());
        assert!(
            home.store()
                .append_schedule_line(&line(slot(), Outcome::NothingNew))
                .is_err()
        );
        assert_eq!(fs::read(target).unwrap(), b"unchanged");
    }
}
