//! Tests of an attempt's time (`time.rs`): the rules the owner set for the
//! timer, each on its own ledger. Times are in minutes after the start for
//! reading; `min` turns them into milliseconds.

use super::time::{AttemptTime, Ending, Event, Plan, SAVE_GRACE_MS, Time, rfc3339, time_at};

/// The start of every plan: 2026-12-21T09:05:00Z.
const START_MS: i64 = 1_797_843_900_000;

/// `minutes` after the start, in milliseconds since the epoch.
fn min(minutes: i64) -> i64 {
    START_MS + minutes * 60_000
}

/// A test of `test_minutes` with `extra_minutes`, closing `closes_after`
/// minutes after the start.
fn plan(test_minutes: u16, extra_minutes: u16, closes_after: i64) -> Plan {
    Plan {
        started_ms: START_MS,
        test_minutes,
        extra_minutes,
        closes_ms: min(closes_after),
    }
}

/// Stopped by the time at minute `at`, with `waiting_minutes` given since.
fn time_up(at: i64, waiting_minutes: u32) -> Time {
    Time::Stopped {
        at_ms: min(at),
        ending: Ending::TimeUp,
        waiting_minutes,
    }
}

/// Running until minute `at`.
fn until(at: i64) -> Time {
    Time::Running {
        deadline_ms: min(at),
    }
}

/// A grant of `minutes` at minute `at`.
fn grant(at: i64, minutes: u16) -> Event {
    Event::Grant {
        at_ms: min(at),
        minutes,
    }
}

#[test]
fn the_first_run_lasts_the_test_and_the_extra_minutes() {
    let plan = plan(60, 15, 600);
    assert_eq!(time_at(&plan, &[], min(30)), until(75));
    assert_eq!(time_at(&plan, &[], min(75)), time_up(75, 0));
}

#[test]
fn the_close_time_cuts_the_test_minutes_but_not_the_extra_ones() {
    // Started 20 minutes before the close: 20 of the test's 60 minutes,
    // then all 15 extra ones, past the close.
    assert_eq!(time_at(&plan(60, 15, 20), &[], min(1)), until(35));
    // A close time moved before the start leaves the extra minutes only.
    assert_eq!(time_at(&plan(60, 15, -5), &[], min(1)), until(15));
}

#[test]
fn minutes_given_during_a_run_move_its_end() {
    let events = [grant(10, 5), grant(50, 10)];
    assert_eq!(time_at(&plan(60, 0, 600), &events, min(55)), until(75));
}

#[test]
fn minutes_given_after_the_time_ran_out_wait_for_start() {
    let plan = plan(60, 0, 600);
    let given = [grant(90, 10)];
    assert_eq!(time_at(&plan, &given, min(200)), time_up(60, 10));
    assert!(time_at(&plan, &given, min(200)).may_resume());

    // "Start" at minute 200 runs the 10 minutes from then.
    let resumed = [grant(90, 10), Event::Resume { at_ms: min(200) }];
    assert_eq!(time_at(&plan, &resumed, min(205)), until(210));
    assert_eq!(time_at(&plan, &resumed, min(210)), time_up(210, 0));
}

#[test]
fn a_grant_at_the_very_deadline_waits() {
    let plan = plan(60, 0, 600);
    assert_eq!(time_at(&plan, &[grant(60, 5)], min(61)), time_up(60, 5));
}

#[test]
fn grants_after_a_stop_add_up_and_a_second_run_can_be_extended() {
    let plan = plan(30, 0, 600);
    let events = [
        grant(40, 5),
        grant(45, 10),
        Event::Resume { at_ms: min(100) },
        grant(110, 5),
    ];
    assert_eq!(time_at(&plan, &events, min(111)), until(120));
}

#[test]
fn a_submit_stops_the_time_and_keeps_no_minutes_left() {
    let plan = plan(60, 0, 600);
    let submitted = [Event::Submit { at_ms: min(20) }];
    let stopped = Time::Stopped {
        at_ms: min(20),
        ending: Ending::Submitted,
        waiting_minutes: 0,
    };
    assert_eq!(time_at(&plan, &submitted, min(21)), stopped);
    assert!(!stopped.may_resume());

    // Reopened by the teacher: only the 10 minutes given run, not the 40
    // left at the submit.
    let reopened = [
        Event::Submit { at_ms: min(20) },
        grant(30, 10),
        Event::Resume { at_ms: min(35) },
    ];
    assert_eq!(time_at(&plan, &reopened, min(36)), until(45));
}

#[test]
fn a_resume_with_nothing_waiting_and_a_second_submit_change_nothing() {
    let plan = plan(60, 0, 600);
    let events = [
        Event::Resume { at_ms: min(10) },
        Event::Submit { at_ms: min(20) },
        Event::Resume { at_ms: min(25) },
        Event::Submit { at_ms: min(30) },
    ];
    assert_eq!(
        time_at(&plan, &events, min(40)),
        Time::Stopped {
            at_ms: min(20),
            ending: Ending::Submitted,
            waiting_minutes: 0,
        }
    );
}

#[test]
fn answers_are_taken_a_few_seconds_after_the_time_ran_out_but_not_after_a_submit() {
    let ran_out = time_up(60, 0);
    assert!(until(60).takes_answers(min(59)));
    assert!(ran_out.takes_answers(min(60) + SAVE_GRACE_MS));
    assert!(!ran_out.takes_answers(min(60) + SAVE_GRACE_MS + 1));
    let submitted = Time::Stopped {
        at_ms: min(20),
        ending: Ending::Submitted,
        waiting_minutes: 5,
    };
    assert!(!submitted.takes_answers(min(20)));
}

#[test]
fn the_api_shows_the_time_left_the_minutes_waiting_or_why_it_ended() {
    assert_eq!(
        AttemptTime::new(until(60), min(59)),
        AttemptTime::Running {
            deadline: "2026-12-21T10:05:00Z".into(),
            remaining_ms: 60_000,
        }
    );
    assert_eq!(
        AttemptTime::new(time_up(60, 10), min(70)),
        AttemptTime::Waiting { minutes: 10 }
    );
    assert_eq!(
        AttemptTime::new(time_up(60, 0), min(70)),
        AttemptTime::Finished {
            ending: Ending::TimeUp
        }
    );
}

#[test]
fn times_are_written_as_rfc_3339() {
    assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
    assert_eq!(rfc3339(START_MS + 999), "2026-12-21T09:05:00Z");
    assert_eq!(rfc3339(1_709_251_199_000), "2024-02-29T23:59:59Z");
    assert_eq!(rfc3339(951_868_800_000), "2000-03-01T00:00:00Z");
    assert_eq!(rfc3339(-1000), "1969-12-31T23:59:59Z");
}
