//! The Cambridge assessment scales of writing, word for word from the
//! handbooks for teachers, as data: which subscales a task of a level is
//! marked on, the marks of each and what each band means.
//!
//! - B1 Preliminary to C2 Proficiency: Content, Communicative Achievement,
//!   Organisation and Language, 0 to 5 in whole marks each, 20 a task.
//!   "The subscale Content is common to all levels"; the other three take
//!   the descriptors of a CEFR level: band 5 the exam's level, band 3 the
//!   level below, band 1 the one below that (B1 Preliminary handbook 2020,
//!   pp. 25–27; the old version cited B2 First pp. 31–33, C1 Advanced
//!   pp. 33–35, C2 Proficiency pp. 31–33).
//! - A2 Key: Content, Organisation and Language, 0 to 5 each, 15 for Part 6
//!   and 15 for Part 7, with a scale of its own (A2 Key handbook 2020, p. 21).
//! - A2 Flyers Part 7: one mark of 0 to 5 for the story (Young Learners
//!   handbook 2024, p. 70).
//! - A1 Movers Part 6: a mark for a comprehensible response and a mark for
//!   one that shows the picture; a one-mark question only the second
//!   (Young Learners handbook 2024, p. 44).
//! - Pre A1 Starters writes no text of its own, and the reasoning test has
//!   no scale: their writing is marked by the teacher.

use crate::exams::content::Level;

/// A subscale and what its bands mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Criterion {
    /// Its name in a job and in the database, such as `content`.
    pub name: &'static str,
    /// Its name as Cambridge writes it.
    pub label: &'static str,
    /// Its top mark.
    pub max: u8,
    /// What a mark means, top band first; a mark without a line shares
    /// the features of the bands around it.
    pub bands: &'static [(u8, &'static str)],
}

/// How a writing task of a level is marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WritingScale {
    /// The exam and the part, as the examiner is told.
    pub exam: &'static str,
    /// The subscales, in Cambridge's order.
    pub criteria: &'static [Criterion],
    /// What else the handbook tells the examiner.
    pub notes: &'static [&'static str],
}

impl WritingScale {
    /// The marks of a perfect text: the sum of the subscales' top marks.
    #[must_use]
    pub fn max(&self) -> u8 {
        self.criteria.iter().map(|criterion| criterion.max).sum()
    }
}

/// The scale of a writing task worth `points` at `level`; `None` when
/// Cambridge has no scale for it (Pre A1 Starters, the reasoning test).
#[must_use]
pub const fn scale_of(level: Level, points: u8) -> Option<&'static WritingScale> {
    Some(match level {
        Level::C2Proficiency => &C2_PROFICIENCY,
        Level::C1Advanced => &C1_ADVANCED,
        Level::B2First => &B2_FIRST,
        Level::B1Preliminary => &B1_PRELIMINARY,
        Level::A2Key => &A2_KEY,
        Level::A2Flyers => &A2_FLYERS,
        Level::A1Movers if points <= 1 => &A1_MOVERS_ONE_MARK,
        Level::A1Movers => &A1_MOVERS,
        Level::PreA1Starters | Level::Iq => return None,
    })
}

/// "Performance shares features of Bands 3 and 5."
const SHARES_3_5: &str = "Performance shares features of Bands 3 and 5.";
/// "Performance shares features of Bands 1 and 3."
const SHARES_1_3: &str = "Performance shares features of Bands 1 and 3.";
/// "Performance below Band 1."
const BELOW_1: &str = "Performance below Band 1.";

/// The Content subscale, common to B1 Preliminary and above, and A2 Key's.
const CONTENT_BANDS: [(u8, &str); 6] = [
    (
        5,
        "All content is relevant to the task. Target reader is fully informed.",
    ),
    (4, SHARES_3_5),
    (
        3,
        "Minor irrelevances and/or omissions may be present. Target reader is on the whole informed.",
    ),
    (2, SHARES_1_3),
    (
        1,
        "Irrelevances and misinterpretation of task may be present. Target reader is minimally informed.",
    ),
    (
        0,
        "Content is totally irrelevant. Target reader is not informed.",
    ),
];

/// What the Writing handbooks of B1 Preliminary and above tell examiners
/// about length and errors (B1 Preliminary handbook 2020, pp. 22, 25).
const GENERAL_NOTES: [&str; 2] = [
    "Guidelines on length are provided for each task; responses which are too short may not have an adequate range of language and may not provide all the information that is required, while responses which are too long may contain irrelevant content and have a negative effect on the reader. These may affect candidates' marks on the relevant subscales.",
    "Non-impeding errors, which do not affect communication, will not necessarily be penalised. These include spelling, grammar or punctuation errors. However, errors which interfere with or cause a breakdown in communication will be treated more severely.",
];

/// A CEFR level's descriptors of Communicative Achievement, Organisation
/// and Language, from the overall scale of the Writing handbooks.
struct Cefr {
    /// Communicative Achievement.
    communicative: &'static str,
    /// Organisation.
    organisation: &'static str,
    /// Language.
    language: &'static str,
}

/// C2.
const C2: Cefr = Cefr {
    communicative: "Demonstrates complete command of the conventions of the communicative task. Communicates complex ideas in an effective and convincing way, holding the target reader's attention with ease, fulfilling all communicative purposes.",
    organisation: "Text is organised impressively and coherently using a wide range of cohesive devices and organisational patterns with complete flexibility.",
    language: "Uses a wide range of vocabulary, including less common lexis, with fluency, precision, sophistication and style. Use of grammar is sophisticated, fully controlled and completely natural. Any inaccuracies occur only as slips.",
};

/// C1.
const C1: Cefr = Cefr {
    communicative: "Uses the conventions of the communicative task with sufficient flexibility to communicate complex ideas in an effective way, holding the target reader's attention with ease, fulfilling all communicative purposes.",
    organisation: "Text is a well-organised, coherent whole, using a variety of cohesive devices and organisational patterns with flexibility.",
    language: "Uses a range of vocabulary, including less common lexis, effectively and precisely. Uses a wide range of simple and complex grammatical forms with full control, flexibility and sophistication. Errors, if present, are related to less common words and structures, or occur as slips.",
};

/// B2.
const B2: Cefr = Cefr {
    communicative: "Uses the conventions of the communicative task effectively to hold the target reader's attention and communicate straightforward and complex ideas, as appropriate.",
    organisation: "Text is well organised and coherent, using a variety of cohesive devices and organisational patterns to generally good effect.",
    language: "Uses a range of vocabulary, including less common lexis, appropriately. Uses a range of simple and complex grammatical forms with control and flexibility. Occasional errors may be present but do not impede communication.",
};

/// B1.
const B1: Cefr = Cefr {
    communicative: "Uses the conventions of the communicative task to hold the target reader's attention and communicate straightforward ideas.",
    organisation: "Text is generally well organised and coherent, using a variety of linking words and cohesive devices.",
    language: "Uses a range of everyday vocabulary appropriately, with occasional inappropriate use of less common lexis. Uses a range of simple and some complex grammatical forms with a good degree of control. Errors do not impede communication.",
};

/// A2.
const A2: Cefr = Cefr {
    communicative: "Uses the conventions of the communicative task in generally appropriate ways to communicate straightforward ideas.",
    organisation: "Text is connected and coherent, using basic linking words and a limited number of cohesive devices.",
    language: "Uses everyday vocabulary generally appropriately, while occasionally overusing certain lexis. Uses simple grammatical forms with a good degree of control. While errors are noticeable, meaning can still be determined.",
};

/// The row below A2: band 1 of B1 Preliminary, band 3 of A2 Key.
const BELOW_A2: Cefr = Cefr {
    communicative: "Produces text that communicates simple ideas in simple ways.",
    organisation: "Text is connected using basic, high-frequency linking words.",
    language: "Uses basic vocabulary reasonably appropriately. Uses simple grammatical forms with some degree of control. Errors may impede meaning at times.",
};

/// The bands of a subscale whose bands 5, 3 and 1 are `top`, `middle` and
/// `bottom`.
const fn bands(
    top: &'static str,
    middle: &'static str,
    bottom: &'static str,
) -> [(u8, &'static str); 6] {
    [
        (5, top),
        (4, SHARES_3_5),
        (3, middle),
        (2, SHARES_1_3),
        (1, bottom),
        (0, BELOW_1),
    ]
}

/// The four subscales of an exam whose bands 5, 3 and 1 are `top`,
/// `middle` and `bottom`.
macro_rules! four_subscales {
    ($top:expr, $middle:expr, $bottom:expr) => {
        [
            Criterion {
                name: "content",
                label: "Content",
                max: 5,
                bands: &CONTENT_BANDS,
            },
            Criterion {
                name: "communicative_achievement",
                label: "Communicative Achievement",
                max: 5,
                bands: &bands(
                    $top.communicative,
                    $middle.communicative,
                    $bottom.communicative,
                ),
            },
            Criterion {
                name: "organisation",
                label: "Organisation",
                max: 5,
                bands: &bands(
                    $top.organisation,
                    $middle.organisation,
                    $bottom.organisation,
                ),
            },
            Criterion {
                name: "language",
                label: "Language",
                max: 5,
                bands: &bands($top.language, $middle.language, $bottom.language),
            },
        ]
    };
}

/// C2 Proficiency: bands 5, 3, 1 at C2, C1, B2.
const C2_PROFICIENCY: WritingScale = WritingScale {
    exam: "C2 Proficiency Writing",
    criteria: &four_subscales!(C2, C1, B2),
    notes: &GENERAL_NOTES,
};

/// C1 Advanced: bands 5, 3, 1 at C1, B2, B1.
const C1_ADVANCED: WritingScale = WritingScale {
    exam: "C1 Advanced Writing",
    criteria: &four_subscales!(C1, B2, B1),
    notes: &GENERAL_NOTES,
};

/// B2 First: bands 5, 3, 1 at B2, B1, A2.
const B2_FIRST: WritingScale = WritingScale {
    exam: "B2 First Writing",
    criteria: &four_subscales!(B2, B1, A2),
    notes: &GENERAL_NOTES,
};

/// B1 Preliminary: bands 5, 3, 1 at B1, A2 and the row below.
const B1_PRELIMINARY: WritingScale = WritingScale {
    exam: "B1 Preliminary Writing",
    criteria: &four_subscales!(B1, A2, BELOW_A2),
    notes: &GENERAL_NOTES,
};

/// A2 Key Writing Parts 6 and 7: its own scale of three subscales.
const A2_KEY: WritingScale = WritingScale {
    exam: "A2 Key Reading and Writing, Part 6 or Part 7",
    criteria: &[
        Criterion {
            name: "content",
            label: "Content",
            max: 5,
            bands: &CONTENT_BANDS,
        },
        Criterion {
            name: "organisation",
            label: "Organisation",
            max: 5,
            bands: &bands(
                A2.organisation,
                BELOW_A2.organisation,
                "Production unlikely to be connected, though punctuation and simple connectors (i.e. 'and') may on occasion be used.",
            ),
        },
        Criterion {
            name: "language",
            label: "Language",
            max: 5,
            bands: &bands(
                A2.language,
                BELOW_A2.language,
                "Produces basic vocabulary of isolated words and phrases. Produces few simple grammatical forms with only limited control.",
            ),
        },
    ],
    notes: &[
        "Part 6 asks for a short email or note of 25 words or more, Part 7 for a short story of 35 words or more based on three pictures. Learners should aim to write roughly the required number of words, so that they don't leave out important information.",
    ],
};

/// A2 Flyers Reading and Writing Part 7: the story, 0 to 5.
const A2_FLYERS: WritingScale = WritingScale {
    exam: "A2 Flyers Reading and Writing, Part 7",
    criteria: &[Criterion {
        name: "story",
        label: "Story",
        max: 5,
        bands: &[
            (
                5,
                "Response describes a progression of events which are explicitly connected to each other and response is based on all three pictures and minimal effort is required on the part of the reader to make sense of the response.",
            ),
            (
                4,
                "Response describes a progression of events, some of which are explicitly connected to each other and response is based on all three pictures and some effort is required on the part of the reader to make sense of the response.",
            ),
            (
                3,
                "Response describes a progression of events and response addresses at least one of the pictures OR response describes a progression of events and addresses all three pictures but imposes a significant strain on the reader, who may be required to read it more than once in order to make sense of it.",
            ),
            (
                2,
                "Response includes at least one phrase that is clearly comprehensible.",
            ),
            (
                1,
                "Response includes some English words discernible by the reader.",
            ),
            (
                0,
                "Question unattempted or totally incomprehensible response.",
            ),
        ],
    }],
    notes: &[
        "Candidates write a short story based on three pictures, 20 or more words. This tests the candidate's ability to communicate ideas and to link those ideas, in written English.",
    ],
};

/// A1 Movers Part 6: "1 mark is available for a response which is an
/// accurate representation of the picture."
const MOVERS_PICTURE: Criterion = Criterion {
    name: "picture",
    label: "Accurate representation of the picture",
    max: 1,
    bands: &[
        (
            1,
            "1 mark is available for a response which is an accurate representation of the picture.",
        ),
        (
            0,
            "The response is not an accurate representation of the picture.",
        ),
    ],
};

/// The note of A1 Movers Part 6.
const MOVERS_NOTE: &str = "The focus is on communicative success, and therefore grammatical errors, such as verb agreement, which do not impede communication, will not affect a candidate's score in A1 Movers Part 6.";

/// A1 Movers Part 6, Questions 3 to 6: 2 marks.
const A1_MOVERS: WritingScale = WritingScale {
    exam: "A1 Movers Reading and Writing, Part 6",
    criteria: &[
        Criterion {
            name: "comprehensible",
            label: "Comprehensible",
            max: 1,
            bands: &[
                (
                    1,
                    "1 mark is available for a response which is comprehensible.",
                ),
                (0, "The response is not comprehensible."),
            ],
        },
        MOVERS_PICTURE,
    ],
    notes: &[MOVERS_NOTE],
};

/// A1 Movers Part 6, Questions 1 and 2: 1 mark.
const A1_MOVERS_ONE_MARK: WritingScale = WritingScale {
    exam: "A1 Movers Reading and Writing, Part 6, Questions 1 and 2",
    criteria: &[MOVERS_PICTURE],
    notes: &[MOVERS_NOTE],
};
