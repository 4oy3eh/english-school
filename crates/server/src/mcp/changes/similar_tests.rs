//! Tests of the similar names (`similar.rs`).

use super::similar::{edits, similar};

#[test]
fn counts_the_letters_to_change() {
    assert_eq!(edits("", ""), 0);
    assert_eq!(edits("masha", "masha"), 0);
    assert_eq!(edits("masha", "mascha"), 1);
    assert_eq!(edits("kitten", "sitting"), 3);
    assert_eq!(edits("", "ann"), 3);
}

#[test]
fn a_spelling_or_a_shared_word_is_similar() {
    assert!(similar("Masha Ivanova", "masha ivanova"));
    assert!(similar("Masha", "Mascha"));
    assert!(similar("Masha Ivanova", "Masha Petrova"));
    assert!(similar("Олег", "Олэг"));
}

#[test]
fn other_names_and_short_words_are_not() {
    assert!(!similar("Masha", "Petya"));
    assert!(!similar("Li Wei", "Li Na Zhang"));
}
