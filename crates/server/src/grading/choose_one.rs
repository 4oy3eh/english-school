//! "Choose one of these questions" (B1 Writing Part 2): the optional
//! writing tasks of a section form a group, and exactly one of them counts,
//! in the score and in the maximum, so the maximum never shrinks.

/// One task of a group as the student left it.
#[derive(Debug, Clone, Copy)]
pub struct Task {
    /// The student wrote something (not only spaces).
    pub written: bool,
    /// Its marks, once given.
    pub mark: Option<f64>,
    /// The teacher chose it to count.
    pub picked: bool,
}

/// What a task adds to the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// It counts: its marks of its full maximum (0 when none was written).
    Counts,
    /// Written but not counted: adds nothing, and the teacher may choose
    /// it instead.
    Extra,
    /// Left blank while another counts: not marked at all.
    Unchosen,
}

/// The role of each task of a group: the written task the teacher picked
/// counts; else the one written; of several, the highest mark (an unmarked
/// task ranks below a marked one, a tie goes to the first); none written,
/// the first counts 0.
#[must_use]
pub fn choose_one(tasks: &[Task]) -> Vec<Role> {
    let rank = |task: &Task| task.mark.unwrap_or(f64::NEG_INFINITY);
    let mut counted: Option<usize> = None;
    for (index, task) in tasks.iter().enumerate() {
        let better =
            counted.is_none_or(|best| tasks.get(best).is_some_and(|best| rank(task) > rank(best)));
        if task.written && better {
            counted = Some(index);
        }
    }
    let picked = (tasks.iter()).position(|task| task.written && task.picked);
    let counted = picked.or(counted).unwrap_or(0);
    tasks
        .iter()
        .enumerate()
        .map(|(index, task)| match index {
            _ if index == counted => Role::Counts,
            _ if task.written => Role::Extra,
            _ => Role::Unchosen,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Role, Task, choose_one};

    /// A task: written or not, with a mark or not.
    const fn task(written: bool, mark: Option<f64>) -> Task {
        Task {
            written,
            mark,
            picked: false,
        }
    }

    /// A written task with `mark` that the teacher picked.
    const fn picked(mark: Option<f64>) -> Task {
        Task {
            written: true,
            mark,
            picked: true,
        }
    }

    #[test]
    fn the_only_written_task_counts() {
        let roles = choose_one(&[task(false, None), task(true, None)]);
        assert_eq!(roles, [Role::Unchosen, Role::Counts]);
    }

    #[test]
    fn of_several_the_higher_mark_counts() {
        let roles = choose_one(&[task(true, Some(1.0)), task(true, Some(5.0))]);
        assert_eq!(roles, [Role::Extra, Role::Counts]);
        let marked_wins = choose_one(&[task(true, None), task(true, Some(0.0))]);
        assert_eq!(marked_wins, [Role::Extra, Role::Counts]);
    }

    #[test]
    fn a_tie_goes_to_the_first() {
        let roles = choose_one(&[task(true, Some(5.0)), task(true, Some(5.0))]);
        assert_eq!(roles, [Role::Counts, Role::Extra]);
        let unmarked = choose_one(&[task(true, None), task(true, None)]);
        assert_eq!(unmarked, [Role::Counts, Role::Extra]);
    }

    #[test]
    fn none_written_the_first_counts_zero() {
        let roles = choose_one(&[task(false, None), task(false, None)]);
        assert_eq!(roles, [Role::Counts, Role::Unchosen]);
    }

    #[test]
    fn the_task_the_teacher_picked_counts_while_written() {
        let roles = choose_one(&[task(true, Some(5.0)), picked(Some(1.0))]);
        assert_eq!(roles, [Role::Extra, Role::Counts]);
        let blank = Task {
            written: false,
            mark: None,
            picked: true,
        };
        let roles = choose_one(&[blank, task(true, None)]);
        assert_eq!(roles, [Role::Unchosen, Role::Counts]);
    }
}
