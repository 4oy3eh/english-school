//! One saved answer against the one before it, as a single splice (step
//! 3.5a): the common start and end are kept and the span between them is
//! replaced. Positions and lengths count Unicode code points, as Python's
//! `str` does, so the `integrity-review` skill replays a text with plain
//! slicing: `text[:pos] + ins + text[pos + del:]`.

/// The change from one text to the next: `del` code points removed at
/// `pos`, then `ins` put there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Splice {
    /// Code points kept before the change.
    pub pos: usize,
    /// Code points removed at `pos`.
    pub del: usize,
    /// The text put at `pos`.
    pub ins: String,
}

/// The splice that turns `old` into `new`; `None` when they are equal.
#[must_use]
pub fn diff(old: &str, new: &str) -> Option<Splice> {
    if old == new {
        return None;
    }
    let (prefix_bytes, prefix_chars) = common_prefix(old, new);
    let (old_rest, new_rest) = (&old[prefix_bytes..], &new[prefix_bytes..]);
    let suffix_bytes = common_suffix(old_rest, new_rest);
    let removed = &old_rest[..old_rest.len() - suffix_bytes];
    Some(Splice {
        pos: prefix_chars,
        del: removed.chars().count(),
        ins: new_rest[..new_rest.len() - suffix_bytes].to_owned(),
    })
}

/// `text` with `splice` applied, counting code points; `None` when the
/// splice reaches past the end of `text`.
#[must_use]
pub fn apply(text: &str, splice: &Splice) -> Option<String> {
    let start = byte_at(text, splice.pos)?;
    let end = start + byte_at(&text[start..], splice.del)?;
    Some([&text[..start], splice.ins.as_str(), &text[end..]].concat())
}

/// The byte offset of code point `index` in `text`; its length at the end.
fn byte_at(text: &str, index: usize) -> Option<usize> {
    text.char_indices()
        .map(|(offset, _)| offset)
        .chain(std::iter::once(text.len()))
        .nth(index)
}

/// The bytes and the code points the two texts start with in common.
fn common_prefix(left: &str, right: &str) -> (usize, usize) {
    let mut bytes = 0;
    let mut chars = 0;
    for (one, other) in left.chars().zip(right.chars()) {
        if one != other {
            break;
        }
        bytes += one.len_utf8();
        chars += 1;
    }
    (bytes, chars)
}

/// The bytes the two texts end with in common.
fn common_suffix(left: &str, right: &str) -> usize {
    left.chars()
        .rev()
        .zip(right.chars().rev())
        .take_while(|(one, other)| one == other)
        .map(|(one, _)| one.len_utf8())
        .sum()
}
