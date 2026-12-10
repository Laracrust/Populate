//! A labelled unit of seeding work.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use crate::Outcome;

/// A stored step or hook body, ready to run any number of times.
pub(crate) type Task =
    Arc<dyn Fn() -> Pin<Box<dyn Future<Output = laravel::Result<Outcome>> + Send>> + Send + Sync>;

/// Erases the closure and its future into a [`Task`], turning the answer into an [`Outcome`].
pub(crate) fn task<F, Fut, O>(run: F) -> Task
where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: Future<Output = laravel::Result<O>> + Send + 'static,
    O: Into<Outcome>,
{
    Arc::new(move || {
        let future = run();

        Box::pin(async move { Ok(future.await?.into()) })
    })
}

/// A labelled unit of seeding work with its own options.
///
/// Add it to a [`Seeder`](crate::Seeder) with `step_with`; use `step` when the defaults fit.
pub struct Step {
    pub(crate) label: String,
    pub(crate) run: Task,
    pub(crate) unique_retries: u32,
    pub(crate) without_model_events: bool,
}

impl Step {
    /// Builds a step that runs `run` and retries once after a unique constraint violation.
    ///
    /// The closure may answer `()`, a count, a `Vec` or [`skip`](crate::skip). It runs again on
    /// each retry, so it must be safe to call more than once.
    pub fn new<F, Fut, O>(label: impl Into<String>, run: F) -> Self
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = laravel::Result<O>> + Send + 'static,
        O: Into<Outcome>,
    {
        Self {
            label: label.into(),
            run: task(run),
            unique_retries: 1,
            without_model_events: false,
        }
    }

    /// Sets how many times the step runs again after a unique constraint violation.
    ///
    /// `0` disables the retry. The retry only happens while the seeder runs steps in transactions.
    #[must_use]
    pub fn with_unique_retries(mut self, times: u32) -> Self {
        self.unique_retries = times;

        self
    }

    /// Mutes model events while this step runs.
    #[must_use]
    pub fn without_model_events(mut self) -> Self {
        self.without_model_events = true;

        self
    }
}
