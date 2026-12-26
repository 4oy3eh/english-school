//! Which dumps to keep: a pure function of the dumps there are, so the
//! hour, day and month edges are unit-tested (`retention_tests.rs`).
//!
//! The regular dumps (hourly and manual) keep the newest dump of each of
//! the latest [`HOURLY`] hours, [`DAILY`] days and [`MONTHLY`] months that
//! have a dump, as restic's `forget --keep-hourly/--keep-daily/
//! --keep-monthly` does: hours, days and months without a dump (the PC was
//! off) do not count, so a gap never empties the history. Buckets are in
//! the PC's local time. Besides: the newest [`BEFORE_MIGRATION`] dumps
//! before a migration, the newest [`BEFORE_RESTORE`] dumps before a
//! restore, and always the newest dump of all.

use std::collections::BTreeSet;

use time::OffsetDateTime;

use super::Kind;

/// Hours with a regular dump that keep their newest one.
pub const HOURLY: usize = 24;

/// Days with a regular dump that keep their newest one.
pub const DAILY: usize = 14;

/// Months with a regular dump that keep their newest one.
pub const MONTHLY: usize = 12;

/// Newest dumps before a migration that are kept.
pub const BEFORE_MIGRATION: usize = 5;

/// Newest dumps before a restore that are kept.
pub const BEFORE_RESTORE: usize = 3;

/// A good dump as retention sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Its name without the ending.
    pub stem: String,
    /// Why it was made.
    pub kind: Kind,
    /// When it started, in the PC's local time.
    pub local: OffsetDateTime,
}

/// The stems of the dumps to delete, newest first.
#[must_use]
pub fn expired(candidates: &[Candidate]) -> Vec<String> {
    let mut newest_first: Vec<&Candidate> = candidates.iter().collect();
    newest_first.sort_by(|a, b| b.local.cmp(&a.local).then_with(|| b.stem.cmp(&a.stem)));

    let mut kept: BTreeSet<&str> = BTreeSet::new();
    if let Some(newest) = newest_first.first() {
        kept.insert(&newest.stem);
    }
    let regular: Vec<&Candidate> = newest_first
        .iter()
        .copied()
        .filter(|dump| matches!(dump.kind, Kind::Hourly | Kind::Manual))
        .collect();
    keep_per_bucket(&regular, HOURLY, &mut kept, |at| {
        (at.date(), Some(at.hour()))
    });
    keep_per_bucket(&regular, DAILY, &mut kept, |at| (at.date(), None));
    keep_per_bucket(&regular, MONTHLY, &mut kept, |at| {
        (at.date().replace_day(1).unwrap_or(at.date()), None)
    });
    keep_newest(&newest_first, BEFORE_MIGRATION, &mut kept, |kind| {
        matches!(kind, Kind::BeforeMigration(_))
    });
    keep_newest(&newest_first, BEFORE_RESTORE, &mut kept, |kind| {
        kind == Kind::BeforeRestore
    });

    newest_first
        .iter()
        .filter(|dump| !kept.contains(dump.stem.as_str()))
        .map(|dump| dump.stem.clone())
        .collect()
}

/// A bucket of time: a day, and the hour for hourly buckets.
type Bucket = (time::Date, Option<u8>);

/// Keeps the newest dump of each of the latest `count` buckets that have
/// one; `dumps` come newest first.
fn keep_per_bucket<'a>(
    dumps: &[&'a Candidate],
    count: usize,
    kept: &mut BTreeSet<&'a str>,
    bucket_of: impl Fn(OffsetDateTime) -> Bucket,
) {
    let mut last: Option<Bucket> = None;
    let mut buckets = 0;
    for dump in dumps {
        let bucket = bucket_of(dump.local);
        if last == Some(bucket) {
            continue;
        }
        if buckets == count {
            break;
        }
        last = Some(bucket);
        buckets += 1;
        kept.insert(&dump.stem);
    }
}

/// Keeps the newest `count` dumps whose kind passes `wanted`; `dumps` come
/// newest first.
fn keep_newest<'a>(
    dumps: &[&'a Candidate],
    count: usize,
    kept: &mut BTreeSet<&'a str>,
    wanted: impl Fn(Kind) -> bool,
) {
    for dump in dumps.iter().filter(|dump| wanted(dump.kind)).take(count) {
        kept.insert(&dump.stem);
    }
}
