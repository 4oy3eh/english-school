//! Leaving the test: how often (`leaves_3_plus`) and right answers too
//! fast to read right after a return (`fast_return`), from the timeline's
//! `away` and `returns`.

use super::{
    super::{Data, away, returns},
    Flag, Tier, count, section_of,
};

/// Leaves in the test that put the student under suspicion: the owner
/// asks why a student left three times or more (2026-12-28).
const LEAVES_SUSPICION: usize = 3;

/// Right answers too fast to read after returns, one after another, that
/// make the sign strong (the owner: twice in a row).
const RETURNS_IN_A_ROW: usize = 2;

/// … or in the whole test (the owner: three times; the strong verdict of
/// `returns`).
const RETURNS_IN_TEST: usize = 3;

/// Questions named in the evidence at most.
const NAMED: usize = 3;

/// Both checks on the attempt `data.attempt`.
pub(super) fn check(data: &Data, flags: &mut Vec<Flag>) {
    leaves(data, flags);
    fast_returns(data, flags);
}

/// Three leaves or more: suspicion. One switch to another app sends both
/// `blur` and `hidden`, counted once.
fn leaves(data: &Data, flags: &mut Vec<Flag>) {
    let mut until: Option<f64> = None;
    let (mut leaves, mut total, mut longest) = (0, 0.0_f64, 0.0_f64);
    for leave in away::report(data, None) {
        #[expect(
            clippy::cast_precision_loss,
            reason = "milliseconds since the epoch fit an f64's 52 bits until the year 287396"
        )]
        let at = leave.at as f64 / 1000.0;
        if until.is_some_and(|until| at < until) {
            continue;
        }
        let away = leave.away_s.unwrap_or(0.0);
        until = Some(leave.away_s.map_or(f64::INFINITY, |away| at + away));
        leaves += 1;
        total += away;
        longest = longest.max(away);
    }
    if leaves < LEAVES_SUSPICION {
        return;
    }
    let evidence = format!(
        "Left the test {leaves} times, {total:.0} s away in all, the longest {longest:.0} s: \
         ask why, and look at what came after each return."
    );
    let numbers = [
        ("leaves", count(leaves)),
        ("away_s", total),
        ("longest_s", longest),
    ];
    flags.push(Flag::new(
        "leaves_3_plus",
        Tier::Suspicion,
        None,
        &numbers,
        evidence,
    ));
}

/// Right answers too fast to read after a return: once a suspicion, twice
/// in a row or three times in the test an annul.
fn fast_returns(data: &Data, flags: &mut Vec<Flag>) {
    let found = returns::report(data, None);
    let fast: Vec<bool> = (found.returns.iter())
        .map(|line| line.too_fast && line.right == Some(true))
        .collect();
    let total = fast.iter().filter(|fast| **fast).count();
    if total == 0 {
        return;
    }
    let in_a_row = (fast.split(|fast| !fast).map(<[bool]>::len))
        .max()
        .unwrap_or(0);
    let tier = if in_a_row >= RETURNS_IN_A_ROW || total >= RETURNS_IN_TEST {
        Tier::Annul
    } else {
        Tier::Suspicion
    };
    let lines: Vec<_> = (found.returns.iter())
        .filter(|line| line.too_fast && line.right == Some(true))
        .collect();
    let named: Vec<String> = (lines.iter().take(NAMED))
        .map(|line| {
            format!(
                "{} at {} ({} s away, answered {} s after, {} s on it before against {} s to read)",
                line.question,
                super::super::local_clock(line.left),
                line.away_s,
                line.answer_after_s,
                line.before_s,
                line.needed_s
            )
        })
        .collect();
    let evidence = format!(
        "Came back and answered right too fast to read {total} time(s), {in_a_row} in a row: {}.",
        named.join("; ")
    );
    let part = lines
        .first()
        .and_then(|line| section_of(data, line.item_id));
    let numbers = [
        ("right_too_fast", count(total)),
        ("in_a_row", count(in_a_row)),
        ("returns_answered", count(fast.len())),
    ];
    flags.push(Flag::new("fast_return", tier, part, &numbers, evidence));
}
