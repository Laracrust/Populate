//! Populate your database with supercharged seeders made of steps in Laravel Rust.
//!
//! A [`Seeder`] holds labelled steps, runs each one in its own transaction, retries a step that
//! hits a unique constraint, and skips what it should not run. Build one inside a `#[seeder]`
//! function and run it.
//!
//! ```no_run
//! use laracrust_populate::{Seeder, skip};
//!
//! #[laravel::db::seeder]
//! async fn database() -> laravel::Result<()> {
//!     Seeder::new("database")
//!         .step("Roles", || async { Ok(3_u64) })
//!         .step("Admin", || async { Ok(skip("Already there")) })
//!         .run()
//!         .await?;
//!
//!     Ok(())
//! }
//! ```

mod command;
pub mod error;
pub mod outcome;
pub mod provider;
pub mod report;
pub mod seeder;
pub mod step;

pub use error::PopulateError;
pub use outcome::{Outcome, skip};
pub use provider::PopulateServiceProvider;
pub use report::{Report, StepReport};
pub use seeder::Seeder;
pub use step::Step;
