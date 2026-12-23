//! What the teacher's marks of the drafts show: the satisfied share, per
//! length asked for and per item type, the reasons of the unsatisfied
//! ones, and the words of the drafts and of the approved texts. Pure
//! functions over the marked drafts.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::prompt::Length;

/// Why the teacher is not satisfied with a draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// It says something false.
    Wrong,
    /// It says more than the student needs.
    TooLong,
    /// It leaves out what the student needs.
    TooShort,
    /// It is hard to follow.
    Unclear,
    /// The question needs no explanation.
    NotNeeded,
}

impl Reason {
    /// Every reason, in the order the page lists them.
    pub const ALL: [Self; 5] = [
        Self::Wrong,
        Self::TooLong,
        Self::TooShort,
        Self::Unclear,
        Self::NotNeeded,
    ];

    /// Its code, as stored.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Wrong => "wrong",
            Self::TooLong => "too_long",
            Self::TooShort => "too_short",
            Self::Unclear => "unclear",
            Self::NotNeeded => "not_needed",
        }
    }
}

/// One marked draft, as the statistics count it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reviewed {
    /// The length it was asked for.
    pub length: Length,
    /// The item's type, such as `single_choice`.
    pub item_type: String,
    /// The teacher was satisfied.
    pub satisfied: bool,
    /// Why not.
    pub reason: Option<Reason>,
    /// Words of the AI's text in the language it was judged in.
    pub draft_words: usize,
    /// Words of the approved text in that language; none when unused.
    pub approved_words: Option<usize>,
}

/// The marks of the drafts of one length.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct LengthStats {
    /// The length asked for.
    pub length: Length,
    /// Its marked drafts.
    pub reviewed: usize,
    /// Of those, the satisfied ones.
    pub satisfied: usize,
    /// The median words of its drafts; none without one.
    pub draft_words: Option<f64>,
    /// The median words of the texts approved from them; none without one.
    pub approved_words: Option<f64>,
}

/// The marks of the drafts on one item type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct TypeStats {
    /// The item type, such as `single_choice`.
    pub item_type: String,
    /// Its marked drafts.
    pub reviewed: usize,
    /// Of those, the satisfied ones.
    pub satisfied: usize,
}

/// How many unsatisfied drafts gave one reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ReasonCount {
    /// The reason.
    pub reason: Reason,
    /// The drafts that gave it.
    pub count: usize,
}

/// What the marks so far show.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Stats {
    /// Marked drafts.
    pub reviewed: usize,
    /// Of those, the satisfied ones.
    pub satisfied: usize,
    /// Per length asked for, short first.
    pub lengths: Vec<LengthStats>,
    /// Per item type with a marked draft, by name.
    pub types: Vec<TypeStats>,
    /// Per reason, in [`Reason::ALL`]'s order; a reason no draft gave
    /// counts 0.
    pub reasons: Vec<ReasonCount>,
}

/// The median of `values`; none when empty.
#[must_use]
pub fn median(values: &mut [usize]) -> Option<f64> {
    values.sort_unstable();
    let middle = values.len() / 2;
    // Word counts fit `u32`, whose every value an `f64` holds exactly.
    let at = |index: usize| {
        (values.get(index)).and_then(|value| u32::try_from(*value).ok().map(f64::from))
    };
    if values.len() % 2 == 1 {
        at(middle)
    } else {
        Some(f64::midpoint(at(middle.checked_sub(1)?)?, at(middle)?))
    }
}

/// The marks of the drafts of `length` among `all`.
fn length_stats(all: &[Reviewed], length: Length) -> LengthStats {
    let of: Vec<&Reviewed> = all.iter().filter(|each| each.length == length).collect();
    let mut drafts: Vec<usize> = of.iter().map(|each| each.draft_words).collect();
    let mut approved: Vec<usize> = of.iter().filter_map(|each| each.approved_words).collect();
    LengthStats {
        length,
        reviewed: of.len(),
        satisfied: of.iter().filter(|each| each.satisfied).count(),
        draft_words: median(&mut drafts),
        approved_words: median(&mut approved),
    }
}

/// What the marked drafts `all` show.
#[must_use]
pub fn stats(all: &[Reviewed]) -> Stats {
    let mut names: Vec<&str> = all.iter().map(|each| each.item_type.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    let types = (names.into_iter())
        .map(|name| {
            let of: Vec<&Reviewed> = all.iter().filter(|each| each.item_type == name).collect();
            TypeStats {
                item_type: name.to_owned(),
                reviewed: of.len(),
                satisfied: of.iter().filter(|each| each.satisfied).count(),
            }
        })
        .collect();
    let reasons = (Reason::ALL.into_iter())
        .map(|reason| ReasonCount {
            reason,
            count: all
                .iter()
                .filter(|each| each.reason == Some(reason))
                .count(),
        })
        .collect();
    Stats {
        reviewed: all.len(),
        satisfied: all.iter().filter(|each| each.satisfied).count(),
        lengths: (Length::ALL.into_iter())
            .map(|length| length_stats(all, length))
            .collect(),
        types,
        reasons,
    }
}
