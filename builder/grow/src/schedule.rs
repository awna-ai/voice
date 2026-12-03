//! The weekly learning slot and its private decision log.
use crate::{
    record::Record,
    store::{Store, utc_stamp},
};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    sync::LazyLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use voice_core::error::{Error, Result};

pub const MIN_NEW_CASES: usize = 20;
pub const SCHEMA: &str = "voice.weekly-learning/v1";

const MONTH_FILE: &str = "backtest-month.json";
const MONTH_SCHEMA: &str = "voice.weekly-backtest/v1";
const MONTH_DAMAGED: &str =
    "The assistant's monthly backtest record is damaged. Voice left it unchanged.";
static MONTH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9]{4}-(0[1-9]|1[0-2])$").expect("month pattern"));

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BacktestMonth {
    schema: String,
    month: String,
}

pub fn backtested_month(store: &Store) -> std::result::Result<Option<String>, String> {
    use voice_ingest::private::{Strict, read_private_strict_at_max};
    let bytes = match read_private_strict_at_max(
        store.home(),
        store.slug(),
        Some("growth"),
        MONTH_FILE,
        4096,
    )
    .map_err(|_| MONTH_DAMAGED.to_owned())?
    {
        Strict::Missing => return Ok(None),
        Strict::Bytes(bytes) => bytes,
        _ => return Err(MONTH_DAMAGED.into()),
    };
    let record: BacktestMonth =
        serde_json::from_slice(&bytes).map_err(|_| MONTH_DAMAGED.to_owned())?;
    if record.schema != MONTH_SCHEMA || !MONTH.is_match(&record.month) {
        return Err(MONTH_DAMAGED.into());
    }
    Ok(Some(record.month))
}

pub fn record_backtested_month(store: &Store, month: &str) -> Result<()> {
    if !MONTH.is_match(month) {
        return Err(Error::Invalid(MONTH_DAMAGED.into()));
    }
    let record = BacktestMonth {
        schema: MONTH_SCHEMA.into(),
        month: month.into(),
    };
    voice_ingest::private::write_private_at(
        store.home(),
        store.slug(),
        Some("growth"),
        MONTH_FILE,
        &serde_json::to_vec(&record).map_err(|_| Error::Invalid(MONTH_DAMAGED.into()))?,
    )?;
    Ok(())
}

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
    Backtested,
    BacktestedNothing,
    NothingNew,
    TooFew,
    Waiting,
    OtherComputer,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Practice {
    Drafted,
    NothingToPractise,
    Waiting,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduleLine {
    pub schema: String,
    pub at: String,
    pub week: String,
    pub outcome: Outcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_cases: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub computer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub practice: Option<Practice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub practice_round: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub practice_detail: Option<String>,
}

static UTC_STAMP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])T([01][0-9]|2[0-3]):[0-5][0-9]:[0-5][0-9]Z$"
).expect("UTC stamp pattern")
});
impl Record for ScheduleLine {
    const KIND: &'static str = "weekly learning log";
    fn check(&self) -> Result<()> {
        if self.schema != SCHEMA
            || parse_stamp(&self.at).is_none()
            || parse_stamp(&self.week).is_none()
        {
            return Err(Error::Invalid(
                "The weekly learning log is damaged. Voice left it unchanged.".into(),
            ));
        }
        Ok(())
    }
}

/// This is a wall-clock offset, so a week where clocks change can be off by up to an hour.
/// Matching recorded weeks with `same_week` keeps that harmless.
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

/// A line counts for the current week when its week is up to three and a half days
/// before the current slot or up to two weeks after it (the time zone moved west
/// or the clock was set back). The next week's slot is always at least 141 hours
/// after it, so the next week is never blocked.
pub fn same_week(week: SystemTime, slot: SystemTime) -> bool {
    match week.duration_since(slot) {
        Ok(after) => after < Duration::from_secs(336 * 3600),
        Err(before) => before.duration() < Duration::from_secs(84 * 3600),
    }
}

pub fn due(lines: &[ScheduleLine], week_start: SystemTime, now: SystemTime) -> bool {
    let mut failures = 0;
    let mut newest_failure: Option<&str> = None;
    for line in lines
        .iter()
        .filter(|line| parse_stamp(&line.week).is_some_and(|week| same_week(week, week_start)))
    {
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

// Gregorian civil days since the Unix epoch, inverse of store::utc_from_seconds.
pub fn parse_stamp(stamp: &str) -> Option<SystemTime> {
    if !UTC_STAMP.is_match(stamp) {
        return None;
    }
    let number = |range: std::ops::Range<usize>| stamp[range].parse::<i64>().ok();
    let mut year = number(0..4)?;
    let month = number(5..7)?;
    let day = number(8..10)?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let month_days = match month {
        2 => {
            if leap {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if day > month_days {
        return None;
    }
    year -= i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let march_month = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * march_month + 2) / 5 + day - 1;
    let days = era * 146097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year
        - 719468;
    let seconds = days * 86400 + number(11..13)? * 3600 + number(14..16)? * 60 + number(17..19)?;
    let duration = Duration::from_secs(seconds.unsigned_abs());
    if seconds < 0 {
        UNIX_EPOCH.checked_sub(duration)
    } else {
        UNIX_EPOCH.checked_add(duration)
    }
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
            week: utc_stamp(if at < slot() {
                slot() - Duration::from_secs(604800)
            } else {
                slot()
            }),
            outcome,
            change: None,
            new_cases: None,
            computer: None,
            detail: None,
            practice: None,
            practice_round: None,
            practice_detail: None,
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
            Outcome::Backtested,
            Outcome::BacktestedNothing,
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
    fn line_in_week(week: SystemTime, at: SystemTime, outcome: Outcome) -> ScheduleLine {
        let mut value = serde_json::to_value(line(at, outcome)).unwrap();
        value["week"] = json!(utc_stamp(week));
        let decoded = serde_json::from_value(value);
        assert!(
            decoded.is_ok(),
            "a schedule line must record its week: {decoded:?}"
        );
        decoded.unwrap()
    }
    #[test]
    fn autumn_clock_change_does_not_repeat_a_finished_week() {
        // Monday 2026-10-26 09:30 EDT, then Sunday 12:00 EST.
        let real_slot = UNIX_EPOCH + Duration::from_secs(1_793_021_400);
        let now = real_slot + Duration::from_secs(6 * 86400 + 3 * 3600 + 1800);
        let shifted = week_start(now, wall(0, 12, 0, 0));
        assert_eq!(shifted, real_slot + Duration::from_secs(3600));
        assert!(!due(
            &[line_in_week(
                real_slot,
                real_slot + Duration::from_secs(5),
                Outcome::Drafted
            )],
            shifted,
            now
        ));
    }
    #[test]
    fn trip_west_does_not_repeat_a_finished_week() {
        let now = slot() + Duration::from_secs(86400 + 5 * 3600);
        let shifted = week_start(now, wall(2, 9, 30, 0));
        assert_eq!(shifted, slot() + Duration::from_secs(5 * 3600));
        assert!(!due(
            &[line_in_week(
                slot(),
                slot() + Duration::from_secs(5),
                Outcome::Drafted
            )],
            shifted,
            now
        ));
    }
    #[test]
    fn trip_west_across_monday_slot_does_not_repeat_a_finished_week() {
        let now = slot() + Duration::from_secs(2 * 3600);
        let shifted = week_start(now, wall(1, 3, 30, 0));
        assert_eq!(shifted, slot() - Duration::from_secs(160 * 3600));
        assert!(!due(
            &[line_in_week(
                slot(),
                slot() + Duration::from_secs(5 * 60),
                Outcome::Drafted
            )],
            shifted,
            now
        ));
    }
    #[test]
    fn clock_set_back_across_monday_slot_does_not_repeat_a_finished_week() {
        let now = slot() - Duration::from_secs(60);
        let shifted = week_start(now, wall(1, 9, 29, 0));
        assert_eq!(shifted, slot() - Duration::from_secs(168 * 3600));
        assert!(!due(
            &[line_in_week(
                slot(),
                slot() + Duration::from_secs(5 * 60),
                Outcome::Drafted
            )],
            shifted,
            now
        ));
    }
    #[test]
    fn recorded_week_matching_has_strict_asymmetric_boundaries() {
        for (week, matches) in [
            (slot() - Duration::from_secs(84 * 3600 - 1), true),
            (slot() - Duration::from_secs(84 * 3600), false),
            (slot() + Duration::from_secs(336 * 3600 - 1), true),
            (slot() + Duration::from_secs(336 * 3600), false),
        ] {
            assert_eq!(same_week(week, slot()), matches);
            assert_eq!(
                !due(
                    &[line_in_week(week, slot(), Outcome::Drafted)],
                    slot(),
                    slot()
                ),
                matches,
                "recorded week {}",
                utc_stamp(week)
            );
        }
    }
    #[test]
    fn check_refuses_an_impossible_week_date() {
        let mut saved = line(slot(), Outcome::Drafted);
        saved.week = "2026-02-30T09:30:00Z".into();
        assert_eq!(
            saved.check().unwrap_err().to_string(),
            "The weekly learning log is damaged. Voice left it unchanged."
        );
    }
    #[test]
    fn check_refuses_an_impossible_at_date() {
        let mut saved = line(slot(), Outcome::Drafted);
        saved.at = "2026-02-30T09:30:00Z".into();
        assert_eq!(
            saved.check().unwrap_err().to_string(),
            "The weekly learning log is damaged. Voice left it unchanged."
        );
    }
    #[test]
    fn next_week_is_due_after_a_finished_week() {
        let next = slot() + Duration::from_secs(604800);
        assert!(due(
            &[line_in_week(
                slot(),
                slot() + Duration::from_secs(5),
                Outcome::Drafted
            )],
            next,
            next
        ));
    }
    #[test]
    fn late_catch_up_belongs_to_its_recorded_week() {
        let next = slot() + Duration::from_secs(604800);
        assert!(due(
            &[line_in_week(
                slot(),
                next - Duration::from_secs(10 * 3600),
                Outcome::Drafted
            )],
            next,
            next
        ));
    }
    #[test]
    fn failure_limit_counts_only_the_recorded_week() {
        let now = slot() + Duration::from_secs(7200);
        for (week, expected) in [
            (slot(), false),
            (slot() - Duration::from_secs(604800), true),
        ] {
            let lines = vec![line_in_week(week, slot(), Outcome::Failed); 3];
            assert_eq!(due(&lines, slot(), now), expected);
        }
    }
    #[test]
    fn week_stamp_is_required_checked_and_round_trips() {
        let saved = line_in_week(slot(), slot() + Duration::from_secs(5), Outcome::Drafted);
        saved.check().unwrap();
        assert_eq!(
            serde_json::to_value(&saved).unwrap()["week"],
            utc_stamp(slot())
        );
        let home = Home::new();
        home.store().append_schedule_line(&saved).unwrap();
        assert_eq!(home.store().schedule_lines().unwrap(), vec![saved.clone()]);
        for stamp in [
            "garbage",
            "2026-03-02T09:30:00+00:00",
            "2026-03-02T09:30:00.1Z",
        ] {
            let mut value = serde_json::to_value(&saved).unwrap();
            value["week"] = json!(stamp);
            let bad: ScheduleLine = serde_json::from_value(value).unwrap();
            assert!(bad.check().is_err());
        }
        let mut value = serde_json::to_value(saved).unwrap();
        value.as_object_mut().unwrap().remove("week");
        assert!(serde_json::from_value::<ScheduleLine>(value).is_err());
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
    #[test]
    fn monthly_record_round_trip_is_private() {
        let home = Home::new();
        let store = home.store();
        assert_eq!(backtested_month(&store).unwrap(), None);
        record_backtested_month(&store, "2026-03").unwrap();
        assert_eq!(
            backtested_month(&store).unwrap().as_deref(),
            Some("2026-03")
        );
        let path = home.log().with_file_name("backtest-month.json");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let value: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(
            value,
            json!({"schema":"voice.weekly-backtest/v1","month":"2026-03"})
        );
    }
    #[test]
    fn monthly_record_refuses_wrong_schema_bad_month_and_unknown_fields() {
        let home = Home::new();
        let store = home.store();
        for value in [
            json!({"schema":"voice.weekly-backtest/v2","month":"2026-03"}),
            json!({"schema":"voice.weekly-backtest/v1","month":"2026-00"}),
            json!({"schema":"voice.weekly-backtest/v1","month":"2026-13"}),
            json!({"schema":"voice.weekly-backtest/v1","month":"2026-3"}),
            json!({"schema":"voice.weekly-backtest/v1","month":"2026-03\n"}),
            json!({"schema":"voice.weekly-backtest/v1","month":"2026-03","extra":true}),
        ] {
            write_private_at(
                &home.0,
                store.slug(),
                Some("growth"),
                "backtest-month.json",
                &serde_json::to_vec(&value).unwrap(),
            )
            .unwrap();
            assert!(backtested_month(&store).is_err(), "accepted {value}");
        }
        for month in ["2026-00", "2026-13", "2026-3", "x026-03", "2026-03\n"] {
            assert!(record_backtested_month(&store, month).is_err());
        }
    }
}
