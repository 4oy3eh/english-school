//! The results of attempts (step 3.3): grading once an attempt's time
//! stopped, and the answer events of domain rule 3. The marking rules are
//! in [`crate::grading`]; `docs/DECISIONS.md`, "Grading".
//!
//! - `marks`: the marks of an attempt and its answer events as pure
//!   functions, tested in `marks_tests.rs`;
//! - [`job`]: grading in the database, at a submit and by the sweep.

pub mod job;
mod marks;

#[cfg(test)]
#[path = "marks_tests.rs"]
mod marks_tests;

pub use job::{grade_if_due, sweep, sweep_forever};
