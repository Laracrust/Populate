//! Errors raised by super seeders.

/// Errors of the super seeder flows.
#[derive(Debug, thiserror::Error)]
pub enum PopulateError {
    /// The seeder ran without any step to run.
    #[error("The {seeder} seeder has no seed steps.")]
    NoSeedSteps {
        /// Name the seeder was built with.
        seeder: String,
    },

    /// The generator refused to overwrite a seeder file that already exists.
    #[error("The {path} seeder already exists.")]
    SeederAlreadyExists {
        /// Path of the existing seeder file.
        path: String,
    },
}
