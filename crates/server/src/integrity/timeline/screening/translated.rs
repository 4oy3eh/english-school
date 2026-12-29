//! The page translated by the browser (`page_translated`), from the
//! timeline's `translated`. The events exist only since the app asks every
//! translator not to translate its pages (2026-12-28, the same change), so
//! each one recorded was turned on by the student: the answers given
//! during it annul (owner); a translation with none read the page in
//! another language and answered after it, a suspicion (owner,
//! 2026-12-29).

use std::fmt::Write as _;

use super::{
    super::{Data, translated},
    Flag, Tier, count,
};

/// The translations of the attempt `data.attempt`, in one flag.
pub(super) fn check(data: &Data, flags: &mut Vec<Flag>) {
    let found = translated::report(data, None);
    if found.is_empty() {
        return;
    }
    let mut answered: Vec<&str> = Vec::new();
    for name in found.iter().flat_map(|one| &one.answered_while_translated) {
        if !answered.contains(&name.as_str()) {
            answered.push(name);
        }
    }
    let lasted: f64 = found.iter().filter_map(|one| one.lasted_s).sum();
    let open = found.iter().filter(|one| one.lasted_s.is_none()).count();
    let languages = languages(&found);
    let times = found.len();
    let mut evidence =
        format!("The page was translated {times} time(s) ({languages}), {lasted:.0} s in all");
    if open > 0 {
        let _ = write!(evidence, ", {open} never turned back");
    }
    let tier = if answered.is_empty() {
        evidence.push_str(": no answer given meanwhile; ask what was read in translation.");
        Tier::Suspicion
    } else {
        evidence.push_str(": annul the answers given meanwhile, ");
        evidence.push_str(&answered.join(", "));
        evidence.push('.');
        Tier::Annul
    };
    let numbers = [
        ("translations", count(times)),
        ("translated_s", lasted),
        ("never_ended", count(open)),
        ("answered_meanwhile", count(answered.len())),
    ];
    flags.push(Flag::new("page_translated", tier, None, &numbers, evidence));
}

/// The languages translated into, each once, `?` for an unknown one.
fn languages(found: &[translated::Translation]) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for one in found {
        let lang = one.translated_to.as_deref().unwrap_or("?");
        if !seen.contains(&lang) {
            seen.push(lang);
        }
    }
    seen.join(", ")
}
