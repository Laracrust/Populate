//! The record of a seeder run.

use crate::Outcome;

/// What a [`Seeder`](crate::Seeder) run did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// Name the seeder was built with.
    pub seeder: String,
    /// Reason the `before` hook skipped the whole seeder, when it did.
    pub skipped: Option<String>,
    /// One entry per step that finished, in run order; empty when the seeder was skipped.
    pub steps: Vec<StepReport>,
}

/// What one step did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepReport {
    /// Label the step was added with.
    pub label: String,
    /// What the step answered.
    pub outcome: Outcome,
    /// Times the step ran again after a unique constraint violation.
    pub retries: u32,
}
