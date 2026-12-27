//! Whether two names may be one student under two spellings (`docs/MCP.md`,
//! "Dangers": a forgotten student added twice): they share a word of three
//! letters or more, or differ by at most [`MAX_EDITS`] letters. Tested in
//! `similar_tests.rs`.

/// The most letters added, removed or replaced between similar names.
pub const MAX_EDITS: usize = 2;

/// Whether `left` and `right` may name one student.
#[must_use]
pub fn similar(left: &str, right: &str) -> bool {
    let (left, right) = (left.trim().to_lowercase(), right.trim().to_lowercase());
    let shares_word = (left.split_whitespace())
        .filter(|word| word.chars().count() >= 3)
        .any(|word| right.split_whitespace().any(|other| other == word));
    shares_word || edits(&left, &right) <= MAX_EDITS
}

/// The letters to add, remove or replace to turn `left` into `right`
/// (Levenshtein distance, by characters).
#[must_use]
pub fn edits(left: &str, right: &str) -> usize {
    let right: Vec<char> = right.chars().collect();
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    for (row, left_char) in left.chars().enumerate() {
        let mut current = Vec::with_capacity(right.len() + 1);
        current.push(row + 1);
        for (column, right_char) in right.iter().enumerate() {
            let replace = previous[column] + usize::from(left_char != *right_char);
            let remove = previous[column + 1] + 1;
            let add = current[column] + 1;
            current.push(replace.min(remove).min(add));
        }
        previous = current;
    }
    previous.last().copied().unwrap_or_default()
}
