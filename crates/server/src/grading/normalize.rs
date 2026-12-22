//! What never decides an answer: case, spaces, and the typographic quotes
//! a phone types. Internal punctuation stays (`21/06`, `don't`).

/// The plain character for a typographic apostrophe, quote or Russian
/// `ё`; any other character unchanged.
const fn fold(character: char) -> char {
    match character {
        '\u{2019}' | '\u{2018}' | '\u{02BC}' | '\u{201B}' | '\u{2032}' | '\u{00B4}' | '`'
        | '\u{FF07}' => '\'',
        '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{201F}' | '\u{00AB}' | '\u{00BB}'
        | '\u{2033}' | '\u{FF02}' => '"',
        'ё' => 'е',
        'Ё' => 'Е',
        other => other,
    }
}

/// `text` with typographic apostrophes and quotes as ASCII `'` and `"`, and
/// Russian `ё` as `е` (print often writes `е` for it).
pub fn fold_typography(text: &str) -> String {
    text.chars().map(fold).collect()
}

/// `text` folded, in lower case, its words separated by single spaces.
#[must_use]
pub fn normalize(text: &str) -> String {
    fold_typography(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn case_spaces_and_typography_never_decide() {
        assert_eq!(normalize("  Foo   Bar "), "foo bar");
        for apostrophe in ["Don’t", "donʼt", "don‘t", "don't"] {
            assert_eq!(normalize(apostrophe), "don't");
        }
        assert_eq!(normalize("“hi”"), "\"hi\"");
        assert_eq!(normalize("«hi»"), "\"hi\"");
        assert_eq!(normalize("ЁЛКИ"), normalize("елки"));
        assert_eq!(normalize("21/06"), "21/06");
    }
}
