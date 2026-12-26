//! Unit tests of [`super::retention::expired`]: hour, day and month edges in
//! local time, gaps, and the dumps before a migration or a restore.

use time::{Date, Duration, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};

use super::{
    Kind,
    retention::{Candidate, expired},
    stem_of,
};

/// `y-m-d h:00` at `offset_hours` from UTC.
fn at(year: i32, month: Month, day: u8, hour: u8, offset_hours: i8) -> OffsetDateTime {
    let date = Date::from_calendar_date(year, month, day).unwrap_or(Date::MIN);
    let clock = Time::from_hms(hour, 0, 0).unwrap_or(Time::MIDNIGHT);
    let offset = UtcOffset::from_hms(offset_hours, 0, 0).unwrap_or(UtcOffset::UTC);
    PrimitiveDateTime::new(date, clock).assume_offset(offset)
}

/// A dump of `kind` started at `local`.
fn dump(kind: Kind, local: OffsetDateTime) -> Candidate {
    Candidate {
        stem: stem_of(local.to_offset(UtcOffset::UTC), kind),
        kind,
        local,
    }
}

/// Hourly dumps every `step` from `first`, `count` of them.
fn series(first: OffsetDateTime, step: Duration, count: i32) -> Vec<Candidate> {
    (0..count)
        .map(|index| dump(Kind::Hourly, first + step * index))
        .collect()
}

/// The local times of the dumps that are not expired, oldest first.
fn kept(dumps: &[Candidate]) -> Vec<OffsetDateTime> {
    let gone = expired(dumps);
    let mut left: Vec<OffsetDateTime> = dumps
        .iter()
        .filter(|dump| !gone.contains(&dump.stem))
        .map(|dump| dump.local)
        .collect();
    left.sort();
    left
}

#[test]
fn nothing_to_prune_in_nothing_and_a_single_dump_stays() {
    assert_eq!(expired(&[]), Vec::<String>::new());
    let only = [dump(Kind::BeforeRestore, at(2026, Month::March, 1, 9, 0))];
    assert_eq!(expired(&only), Vec::<String>::new());
}

#[test]
fn the_last_24_hours_keep_every_hour_and_older_days_their_newest() {
    let dumps = series(at(2026, Month::March, 1, 0, 0), Duration::HOUR, 48);
    let left = kept(&dumps);
    // 24 hours of March 2, and 23:00 of March 1 as that day's newest.
    assert_eq!(left.len(), 25);
    assert_eq!(left.first(), Some(&at(2026, Month::March, 1, 23, 0)));
    assert_eq!(left.get(1), Some(&at(2026, Month::March, 2, 0, 0)));
}

#[test]
fn two_dumps_in_one_hour_keep_the_newer() {
    let older = dump(
        Kind::Hourly,
        at(2026, Month::March, 1, 9, 0) + Duration::minutes(5),
    );
    let newer = dump(
        Kind::Manual,
        at(2026, Month::March, 1, 9, 0) + Duration::minutes(50),
    );
    let earlier_hour = dump(Kind::Hourly, at(2026, Month::March, 1, 8, 0));
    let gone = expired(&[older.clone(), newer, earlier_hour]);
    assert_eq!(gone, vec![older.stem]);
}

#[test]
fn days_end_at_local_midnight_not_utc() {
    // Every hour for 40 days at UTC+2: each local day's newest is 23:00
    // local (21:00 UTC); with UTC days it would be 01:00 local.
    let dumps = series(at(2026, Month::March, 1, 0, 2), Duration::HOUR, 40 * 24);
    let left = kept(&dumps);
    let older_than_a_day: Vec<_> = left.iter().take(left.len() - 24).collect();
    // 13 more days; March's newest (the 31st) is one of them.
    assert_eq!(older_than_a_day.len(), 13);
    assert!(older_than_a_day.iter().all(|time| time.hour() == 23));
}

#[test]
fn a_gap_does_not_count_as_days() {
    // Two days every hour, ten days off, two days every hour: the daily
    // rule keeps the newest of each day that has dumps, the gap aside.
    let mut dumps = series(at(2026, Month::March, 1, 0, 0), Duration::HOUR, 48);
    dumps.extend(series(at(2026, Month::March, 13, 0, 0), Duration::HOUR, 48));
    let before_the_last_day: Vec<OffsetDateTime> = kept(&dumps)
        .into_iter()
        .filter(|time| time.day() != 14)
        .collect();
    assert_eq!(
        before_the_last_day,
        vec![
            at(2026, Month::March, 1, 23, 0),
            at(2026, Month::March, 2, 23, 0),
            at(2026, Month::March, 13, 23, 0),
        ]
    );
}

#[test]
fn months_keep_their_newest_dump_for_twelve_months() {
    // One dump a day at noon for 400 days from 2026-01-01.
    let dumps = series(at(2026, Month::January, 1, 12, 0), Duration::DAY, 400);
    let left = kept(&dumps);
    // Every dump is an hour of its own: the 24 newest days by the hourly
    // rule (back to 2027-01-12), then the newest of each month back to
    // March 2026: 12 months, two of them among those days.
    assert_eq!(left.len(), 24 + 10);
    let oldest = left.first().copied();
    assert_eq!(oldest, Some(at(2026, Month::March, 31, 12, 0)));
}

#[test]
fn dumps_before_a_migration_and_a_restore_keep_their_newest() {
    let mut dumps = series(at(2026, Month::March, 1, 0, 0), Duration::HOUR, 3);
    for day in 2..=9 {
        dumps.push(dump(
            Kind::BeforeMigration(i64::from(day)),
            at(2026, Month::March, day, 1, 0),
        ));
        dumps.push(dump(Kind::BeforeRestore, at(2026, Month::March, day, 2, 0)));
    }
    let left = kept(&dumps);
    let migrations = dumps
        .iter()
        .filter(|dump| matches!(dump.kind, Kind::BeforeMigration(_)) && left.contains(&dump.local))
        .count();
    let restores = dumps
        .iter()
        .filter(|dump| dump.kind == Kind::BeforeRestore && left.contains(&dump.local))
        .count();
    assert_eq!((migrations, restores), (5, 3));
    // The regular dumps are kept by their own rules.
    assert!(left.contains(&at(2026, Month::March, 1, 2, 0)));
}

#[test]
fn a_file_name_round_trips() {
    let created = at(2026, Month::December, 26, 10, 0) + Duration::seconds(3);
    for kind in [
        Kind::Hourly,
        Kind::Manual,
        Kind::BeforeMigration(29),
        Kind::BeforeRestore,
    ] {
        let stem = stem_of(created, kind);
        assert_eq!(super::parse_stem(&stem), Some((created, kind)), "{stem}");
    }
    assert_eq!(
        stem_of(created, Kind::BeforeMigration(29)),
        "english_school-20261226T100003Z-before-migration-0029"
    );
    assert_eq!(super::parse_stem("db-20261226-0915"), None);
    assert_eq!(
        super::parse_stem("english_school-20261326T100003Z-hourly"),
        None
    );
    assert_eq!(
        super::parse_stem("english_school-20261226T100003Z-weekly"),
        None
    );
}
