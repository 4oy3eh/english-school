//! An answer's saves (`answer_revisions`): each a splice in code points,
//! `text[..pos] + ins + text[pos + del..]`, replayed from an empty text
//! (`replay` of `review.py`). Read by screening, the Listening report and
//! the reports `writing` and `replay`.

/// One save of an answer: a splice in code points (`answer_revisions`).
#[derive(Clone, Debug)]
pub struct Revision {
    /// When the server stored it, in milliseconds since the epoch.
    pub at: i64,
    /// Where the change starts.
    pub pos: usize,
    /// Code points removed there.
    pub del: usize,
    /// Text put there.
    pub ins: String,
}

impl Revision {
    /// A save from its stored columns; a negative position or length
    /// (never stored) reads as 0.
    #[must_use]
    pub fn from_row(at: i64, pos: i32, del: i32, ins: String) -> Self {
        Self {
            at,
            pos: usize::try_from(pos).unwrap_or(0),
            del: usize::try_from(del).unwrap_or(0),
            ins,
        }
    }
}

/// The answer after each save of `saves`, replayed from an empty text.
#[must_use]
pub fn replay(saves: &[Revision]) -> Vec<String> {
    let mut text: Vec<char> = Vec::new();
    let mut after = Vec::with_capacity(saves.len());
    for save in saves {
        let start = save.pos.min(text.len());
        let end = (start + save.del).min(text.len());
        text.splice(start..end, save.ins.chars());
        after.push(text.iter().collect());
    }
    after
}
