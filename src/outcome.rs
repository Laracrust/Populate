//! What a seed step or a `before` hook answers.

/// What a step did, or the order to skip it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The step ran and has nothing to count.
    Done,
    /// The step ran and seeded this many items.
    Seeded(u64),
    /// The step was skipped for this reason, which may be empty.
    Skipped(String),
}

/// Builds the outcome that skips the current step or, from `before`, the whole seeder.
///
/// A skipped step rolls back what it wrote when the seeder runs steps in transactions. The reason
/// goes to the console and the [`Report`](crate::Report); it may be empty.
pub fn skip(reason: impl Into<String>) -> Outcome {
    Outcome::Skipped(reason.into())
}

impl From<()> for Outcome {
    fn from((): ()) -> Self {
        Self::Done
    }
}

impl From<u64> for Outcome {
    fn from(count: u64) -> Self {
        Self::Seeded(count)
    }
}

impl From<usize> for Outcome {
    fn from(count: usize) -> Self {
        Self::Seeded(count as u64)
    }
}

impl<T> From<Vec<T>> for Outcome {
    fn from(items: Vec<T>) -> Self {
        Self::Seeded(items.len() as u64)
    }
}
