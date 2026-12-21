//! Counting words the Cambridge way. B2 First: "contracted words (with the
//! exception of can't = cannot) [count] as the full form (e.g. didn't = two
//! words did not)"; C1 and C2: "Contractions count as two words".

use super::normalize::fold_typography;
use crate::exams::content::Level;

/// Words before `'s` that make it a contraction of `is` or `has` (two
/// words); after any other word it is a possessive (one word).
const S_CONTRACTIONS: [&str; 23] = [
    "it",
    "he",
    "she",
    "that",
    "there",
    "what",
    "who",
    "here",
    "where",
    "how",
    "this",
    "let",
    "when",
    "why",
    "everyone",
    "everybody",
    "everything",
    "someone",
    "somebody",
    "something",
    "nobody",
    "nothing",
    "one",
];

/// Endings that make a word two: `I'll`, `we're`, `they've`, `I'd`, `I'm`.
const TWO_WORD_ENDINGS: [&str; 5] = ["'ll", "'re", "'ve", "'d", "'m"];

/// Whether an answer offers alternatives (`in/on`): Cambridge gives no mark.
pub fn has_two_answers(answer: &str) -> bool {
    answer.contains(['/', '\\', '|'])
}

/// How many words one word of an answer counts for at `level`.
pub fn token_words(token: &str, level: Level) -> usize {
    if token == "cannot" {
        return 1;
    }
    if token.ends_with("n't") {
        return if token == "can't" && level == Level::B2First {
            1
        } else {
            2
        };
    }
    let is_contraction = |stem: &str| S_CONTRACTIONS.contains(&stem);
    if TWO_WORD_ENDINGS
        .iter()
        .any(|ending| token.ends_with(ending))
        || token.strip_suffix("'s").is_some_and(is_contraction)
    {
        return 2;
    }
    1
}

/// Words of a typed answer, split on spaces only (`7.30`, `2,000` are one
/// word each), punctuation around a word ignored, contractions counted as
/// their full form.
pub fn answer_words(answer: &str, level: Level) -> usize {
    let punctuation: &[char] = &[
        '.', ',', ';', ':', '!', '?', '"', '(', ')', '[', ']', '{', '}', '\'', '-',
    ];
    fold_typography(answer)
        .to_lowercase()
        .split_whitespace()
        .map(|word| word.trim_matches(punctuation))
        .filter(|word| !word.is_empty())
        .map(|word| token_words(word, level))
        .sum()
}

/// The words of `text` in lower case, punctuation dropped; apostrophes and
/// hyphens inside a word kept (`didn't`, `well-known`).
pub fn tokens(text: &str) -> Vec<String> {
    let kept = |character: char| {
        if character.is_alphanumeric() || matches!(character, '\'' | '-') {
            character
        } else {
            ' '
        }
    };
    let plain: String = fold_typography(text)
        .to_lowercase()
        .chars()
        .map(kept)
        .collect();
    plain
        .split_whitespace()
        .map(|word| word.trim_matches(['\'', '-']))
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The full form of an unambiguous contraction: `didn't` is `did not`,
/// `can't` and `cannot` are `can not`, `we'll` is `we will`. `'d` (had or
/// would) and `'s` (is, has or a possessive) stay as written.
fn expand(token: &str) -> Vec<String> {
    if token == "cannot" {
        return vec!["can".into(), "not".into()];
    }
    if let Some(stem) = token.strip_suffix("n't") {
        let base = match token {
            "can't" => "can",
            "won't" => "will",
            "shan't" => "shall",
            "ain't" => "am",
            _ => stem,
        };
        return [base, "not"]
            .into_iter()
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect();
    }
    let endings = [
        ("'ll", "will"),
        ("'re", "are"),
        ("'ve", "have"),
        ("'m", "am"),
    ];
    for (ending, full) in endings {
        if let Some(stem) = token.strip_suffix(ending).filter(|stem| !stem.is_empty()) {
            return vec![stem.to_owned(), full.to_owned()];
        }
    }
    vec![token.to_owned()]
}

/// `tokens` with unambiguous contractions in full: `didn't go` compares
/// equal to `did not go`.
pub fn comparable(tokens: &[String]) -> Vec<String> {
    tokens.iter().flat_map(|token| expand(token)).collect()
}

#[cfg(test)]
mod tests {
    use super::{answer_words, comparable, tokens};
    use crate::exams::content::Level;

    /// Words of `text` counted as in a key word transformation.
    fn counted(text: &str, level: Level) -> usize {
        tokens(text)
            .iter()
            .map(|token| super::token_words(token, level))
            .sum()
    }

    #[test]
    fn contractions_count_as_two_words_except_cant_at_b2() {
        assert_eq!(counted("didn't want to", Level::B2First), 4);
        assert_eq!(counted("can't afford to", Level::B2First), 3);
        assert_eq!(counted("can't afford to", Level::C1Advanced), 4);
        assert_eq!(counted("cannot afford to", Level::C2Proficiency), 3);
        assert_eq!(counted("it's Tom's car", Level::C2Proficiency), 4);
    }

    #[test]
    fn an_answer_splits_on_spaces_only() {
        for answer in ["7.30", "2,000", "3.5", "Which.", "(which)"] {
            assert_eq!(answer_words(answer, Level::A2Key), 1, "{answer}");
        }
        assert_eq!(answer_words("isn't", Level::B2First), 2);
        assert_eq!(answer_words("can't", Level::B2First), 1);
    }

    #[test]
    fn punctuation_goes_and_contractions_expand() {
        assert_eq!(
            tokens("A good IDEA, to go."),
            ["a", "good", "idea", "to", "go"]
        );
        assert_eq!(tokens("didn’t want"), ["didn't", "want"]);
        assert_eq!(comparable(&tokens("didn't go")), ["did", "not", "go"]);
        assert_eq!(
            comparable(&tokens("can't, cannot")),
            ["can", "not", "can", "not"]
        );
        assert_eq!(comparable(&tokens("we'll I'd")), ["we", "will", "i'd"]);
    }
}
