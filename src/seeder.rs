//! The seeder builder and its run.

use std::future::Future;
use std::sync::Arc;

use laravel::db::{self, is_unique_violation};
use laravel::model::without_events;

use crate::step::{Task, task};
use crate::{Outcome, PopulateError, Report, Step, StepReport};

type ErrorHook = Arc<dyn Fn(laravel::Error) -> laravel::Error + Send + Sync>;

/// A skipped step travels as an error so its transaction rolls back; the run turns it back.
#[derive(Debug, thiserror::Error)]
#[error("The step was skipped: {0}")]
struct StepSkipped(String);

/// A seeder made of labelled steps. Build it inside a `#[seeder]` function and `run` it.
///
/// Every step runs in its own transaction, which is a savepoint when `db:seed` already wraps the
/// run in one. A failing step stops the run.
pub struct Seeder {
    name: String,
    before: Option<Task>,
    steps: Vec<Step>,
    after: Option<Task>,
    on_error: Option<ErrorHook>,
    transactions: bool,
    without_model_events: bool,
}

impl Seeder {
    /// Builds an empty seeder; the name only labels the [`Report`] and the console.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            before: None,
            steps: Vec::new(),
            after: None,
            on_error: None,
            transactions: true,
            without_model_events: false,
        }
    }

    /// Runs `hook` before any step. Returning [`skip`](crate::skip) skips the whole seeder.
    #[must_use]
    pub fn before<F, Fut, O>(mut self, hook: F) -> Self
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = laravel::Result<O>> + Send + 'static,
        O: Into<Outcome>,
    {
        self.before = Some(task(hook));

        self
    }

    /// Adds a step with default options.
    #[must_use]
    pub fn step<F, Fut, O>(self, label: impl Into<String>, run: F) -> Self
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = laravel::Result<O>> + Send + 'static,
        O: Into<Outcome>,
    {
        self.step_with(Step::new(label, run))
    }

    /// Adds a step built with its own options.
    #[must_use]
    pub fn step_with(mut self, step: Step) -> Self {
        self.steps.push(step);

        self
    }

    /// Runs `hook` once, after every step succeeded.
    #[must_use]
    pub fn after<F, Fut>(mut self, hook: F) -> Self
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = laravel::Result<()>> + Send + 'static,
    {
        self.after = Some(task(hook));

        self
    }

    /// Receives a step failure; the returned error replaces it.
    #[must_use]
    pub fn on_error(
        mut self,
        hook: impl Fn(laravel::Error) -> laravel::Error + Send + Sync + 'static,
    ) -> Self {
        self.on_error = Some(Arc::new(hook));

        self
    }

    /// Runs each step without its own transaction, so a skipped step keeps what it wrote.
    ///
    /// It also turns the unique constraint retry off.
    #[must_use]
    pub fn without_transactions(mut self) -> Self {
        self.transactions = false;

        self
    }

    /// Mutes model events in every step.
    #[must_use]
    pub fn without_model_events(mut self) -> Self {
        self.without_model_events = true;

        self
    }

    /// Runs `before`, every step in order, then `after`, and reports what each step did.
    ///
    /// A step line goes to the console as each step finishes. A `before` hook that skips ends the
    /// run with an empty step list and the reason in [`Report::skipped`].
    ///
    /// # Errors
    ///
    /// Returns [`PopulateError::NoSeedSteps`] when no step was added. Returns the first failing
    /// step's error, after `on_error` replaced it; later steps and `after` do not run. Returns
    /// the error of a failing `before` or `after` hook.
    pub async fn run(self) -> laravel::Result<Report> {
        if self.steps.is_empty() {
            return Err(PopulateError::NoSeedSteps { seeder: self.name }.into());
        }

        let mut report = Report {
            seeder: self.name.clone(),
            skipped: None,
            steps: Vec::with_capacity(self.steps.len()),
        };

        if let Some(before) = &self.before
            && let Outcome::Skipped(reason) = before().await?
        {
            write_line(&format!("~ {}  SKIPPED", self.name));
            write_reason(&reason);
            report.skipped = Some(reason);

            return Ok(report);
        }

        for step in &self.steps {
            let step_report = self.run_step(step).await?;
            report.steps.push(step_report);
        }

        if let Some(after) = &self.after {
            after().await?;
        }

        Ok(report)
    }

    /// Runs one step, retrying after unique violations, and prints its console line.
    async fn run_step(&self, step: &Step) -> laravel::Result<StepReport> {
        let mut retries = 0;

        loop {
            match self.attempt(step).await {
                Ok(outcome) => {
                    print_outcome(&step.label, &outcome);

                    return Ok(StepReport {
                        label: step.label.clone(),
                        outcome,
                        retries,
                    });
                }
                Err(error)
                    if self.transactions
                        && retries < step.unique_retries
                        && is_unique_violation(&error) =>
                {
                    retries += 1;
                    write_line(&format!("~ {}  RETRY UNIQUE", step.label));
                }
                Err(error) => {
                    write_line(&format!("! {}  ERROR", step.label));

                    return Err(match &self.on_error {
                        Some(on_error) => on_error(error),
                        None => error,
                    });
                }
            }
        }
    }

    /// Runs the step body once, muting model events when asked and turning a skip into an outcome.
    async fn attempt(&self, step: &Step) -> laravel::Result<Outcome> {
        let body = self.run_body(step);

        let result = if self.without_model_events || step.without_model_events {
            without_events(body).await
        } else {
            body.await
        };

        result.or_else(|error| match error.downcast_ref::<StepSkipped>() {
            Some(StepSkipped(reason)) => Ok(Outcome::Skipped(reason.clone())),
            None => Err(error),
        })
    }

    /// Runs the step inside its transaction; a skip fails it so the writes roll back.
    async fn run_body(&self, step: &Step) -> laravel::Result<Outcome> {
        if !self.transactions {
            return (step.run)().await;
        }

        db::transaction(async |_| match (step.run)().await? {
            Outcome::Skipped(reason) => Err(StepSkipped(reason).into()),
            outcome => Ok(outcome),
        })
        .await
    }
}

/// Prints the finished step line, and the skip reason under it.
fn print_outcome(label: &str, outcome: &Outcome) {
    match outcome {
        Outcome::Done => write_line(&format!("~ {label}  DONE")),
        Outcome::Seeded(count) => write_line(&format!("~ {label}  ({count}) DONE")),
        Outcome::Skipped(reason) => {
            write_line(&format!("~ {label}  SKIPPED"));
            write_reason(reason);
        }
    }
}

/// Prints the reason of a skip when there is one.
fn write_reason(reason: &str) {
    if !reason.is_empty() {
        write_line(&format!("  {reason}"));
    }
}

/// Writes one console line.
// shortcut: standard output, because a `#[seeder]` function has no public ambient console, move to it when the framework adds one.
fn write_line(line: &str) {
    println!("{line}");
}
