//! The old version's `test_grading_numbers.py`, the rewrite part.

use super::{canonical_numbers, ordinal_suffix};

#[test]
fn words_become_digits_and_all_else_stays() {
    let cases = [
        ("zero", "0"),
        ("twelve", "12"),
        ("twenty", "20"),
        ("twenty-one", "21"),
        ("twenty one", "21"),
        ("forty five", "45"),
        ("ninety-nine", "99"),
        ("hundred", "100"),
        ("a hundred", "100"),
        ("one hundred", "100"),
        ("one-hundred", "100"),
        ("one hundred and five", "105"),
        ("a hundred and five", "105"),
        ("one hundred five", "105"),
        ("two hundred and fifty", "250"),
        ("nine hundred and ninety-nine", "999"),
        ("first", "1st"),
        ("second", "2nd"),
        ("third", "3rd"),
        ("eleventh", "11th"),
        ("twelfth", "12th"),
        ("twentieth", "20th"),
        ("twenty-first", "21st"),
        ("twenty second", "22nd"),
        ("one hundred and third", "103rd"),
        ("hundredth", "100th"),
        ("two hundredth", "200th"),
        ("twelve apples", "12 apples"),
        ("sixty-five pounds", "65 pounds"),
        ("the twentieth of august", "the 20th of august"),
        ("five and six", "5 and 6"),
        ("hundred and apples", "100 and apples"),
        ("twenty, one", "20, 1"),
        ("twenty zero", "20 0"),
        ("someone", "someone"),
        ("a", "a"),
        ("a boy", "a boy"),
        ("7.30", "7.30"),
        ("05", "05"),
        ("21/06", "21/06"),
        ("", ""),
    ];
    for (text, expected) in cases {
        assert_eq!(canonical_numbers(text), expected, "{text}");
    }
}

/// `one hundred and twenty-three` and so on, from words built here.
fn in_words(mut value: usize) -> String {
    let ones = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ];
    let teens = [
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    let decades = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    let mut words = Vec::new();
    if value >= 100 {
        words.push(format!("{} hundred", ones[value / 100 - 1]));
        value %= 100;
        if value > 0 {
            words.push("and".to_owned());
        }
    }
    if value >= 20 {
        let unit = if value.is_multiple_of(10) {
            String::new()
        } else {
            format!("-{}", ones[value % 10 - 1])
        };
        words.push(format!("{}{unit}", decades[value / 10 - 2]));
    } else if value >= 10 {
        words.push(teens[value - 10].to_owned());
    } else if value > 0 {
        words.push(ones[value - 1].to_owned());
    }
    words.join(" ")
}

#[test]
fn every_value_up_to_999_is_read() {
    for value in 1..1000 {
        assert_eq!(
            canonical_numbers(&in_words(value)),
            value.to_string(),
            "{value}"
        );
    }
}

#[test]
fn ordinal_suffixes() {
    let cases = [
        (1, "st"),
        (2, "and"),
        (3, "rd"),
        (4, "th"),
        (11, "th"),
        (12, "th"),
        (13, "th"),
        (21, "st"),
        (22, "and"),
        (23, "rd"),
        (101, "st"),
        (111, "th"),
        (112, "th"),
    ];
    for (value, suffix) in cases {
        assert_eq!(ordinal_suffix(value), suffix, "{value}");
    }
}
