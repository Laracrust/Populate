//! Behaviour of `Seeder::run`: order, hooks, skipping, transactions, retries and errors.

mod common;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use laracrust_populate::{Outcome, PopulateError, Seeder, Step, skip};
use laravel::db;

/// Inserts one row into `items`.
async fn insert(name: &'static str) -> laravel::Result<()> {
    db::query!("INSERT INTO items (name) VALUES ({name})")
        .insert()
        .await?;

    Ok(())
}

/// Counts the rows of `items`.
async fn count() -> i64 {
    db::query!("SELECT COUNT(*) FROM items")
        .scalar::<i64>()
        .await
        .expect("the database answers")
        .unwrap_or(0)
}

/// A log that steps push their name into, to assert the order.
type Log = Arc<Mutex<Vec<&'static str>>>;

fn push(log: &Log, entry: &'static str) {
    log.lock().expect("the log is not poisoned").push(entry);
}

#[laravel::test(app = common::create)]
async fn before_steps_and_after_run_in_order() {
    let log = Log::default();
    let (before, first, second, after) = (log.clone(), log.clone(), log.clone(), log.clone());

    let report = Seeder::new("ordered")
        .before(move || {
            push(&before, "before");
            async { Ok(()) }
        })
        .step("First", move || {
            push(&first, "first");
            async { Ok(()) }
        })
        .step("Second", move || {
            push(&second, "second");
            async { Ok(2_u64) }
        })
        .after(move || {
            push(&after, "after");
            async { Ok(()) }
        })
        .run()
        .await
        .unwrap();

    assert_eq!(*log.lock().unwrap(), ["before", "first", "second", "after"]);
    assert_eq!(report.seeder, "ordered");
    assert_eq!(report.skipped, None);
    assert_eq!(report.steps.len(), 2);
    assert_eq!(report.steps[0].label, "First");
    assert_eq!(report.steps[0].outcome, Outcome::Done);
    assert_eq!(report.steps[1].outcome, Outcome::Seeded(2));
}

#[laravel::test(app = common::create)]
async fn steps_count_items_from_a_vec_and_a_usize() {
    let report = Seeder::new("counts")
        .step("Vec", || async { Ok(vec!["a", "b", "c"]) })
        .step("Usize", || async { Ok(4_usize) })
        .run()
        .await
        .unwrap();

    assert_eq!(report.steps[0].outcome, Outcome::Seeded(3));
    assert_eq!(report.steps[1].outcome, Outcome::Seeded(4));
}

#[laravel::test(app = common::create)]
async fn a_seeder_without_steps_fails() {
    let error = Seeder::new("empty").run().await.unwrap_err();

    assert!(matches!(
        error.downcast_ref::<PopulateError>(),
        Some(PopulateError::NoSeedSteps { seeder }) if seeder == "empty"
    ));
}

#[laravel::test(app = common::create)]
async fn a_before_hook_that_skips_skips_the_whole_seeder() {
    let log = Log::default();
    let (step, after) = (log.clone(), log.clone());

    let report = Seeder::new("skipped")
        .before(|| async { Ok(skip("Not today")) })
        .step("Step", move || {
            push(&step, "step");
            async { Ok(()) }
        })
        .after(move || {
            push(&after, "after");
            async { Ok(()) }
        })
        .run()
        .await
        .unwrap();

    assert!(log.lock().unwrap().is_empty());
    assert_eq!(report.skipped.as_deref(), Some("Not today"));
    assert!(report.steps.is_empty());
}

#[laravel::test(app = common::create)]
async fn a_successful_step_commits_its_writes() {
    common::create_items_table().await.unwrap();

    Seeder::new("commit")
        .step("Insert", || async {
            insert("one").await?;

            Ok(1_u64)
        })
        .run()
        .await
        .unwrap();

    assert_eq!(count().await, 1);
}

#[laravel::test(app = common::create)]
async fn a_skipped_step_rolls_back_only_that_step() {
    common::create_items_table().await.unwrap();

    let report = Seeder::new("skip step")
        .step("Kept", || async {
            insert("kept").await?;

            Ok(())
        })
        .step("Skipped", || async {
            insert("dropped").await?;

            Ok(skip("Changed my mind"))
        })
        .run()
        .await
        .unwrap();

    assert_eq!(
        report.steps[1].outcome,
        Outcome::Skipped("Changed my mind".to_owned())
    );
    assert_eq!(count().await, 1);
}

#[laravel::test(app = common::create)]
async fn a_skipped_step_keeps_its_writes_without_transactions() {
    common::create_items_table().await.unwrap();

    let report = Seeder::new("no transactions")
        .without_transactions()
        .step("Skipped", || async {
            insert("kept").await?;

            Ok(skip(""))
        })
        .run()
        .await
        .unwrap();

    assert_eq!(report.steps[0].outcome, Outcome::Skipped(String::new()));
    assert_eq!(count().await, 1);
}

#[laravel::test(app = common::create)]
async fn a_failing_step_rolls_back_stops_the_run_and_skips_after() {
    common::create_items_table().await.unwrap();
    let after_ran = Arc::new(AtomicU32::new(0));
    let after = after_ran.clone();

    let error = Seeder::new("failing")
        .step("Fails", || async {
            insert("dropped").await?;

            Err::<(), _>(laravel::Error::msg("boom"))
        })
        .step("Never", || async {
            insert("never").await?;

            Ok(())
        })
        .after(move || {
            after.fetch_add(1, Ordering::SeqCst);
            async { Ok(()) }
        })
        .run()
        .await
        .unwrap_err();

    assert!(error.to_string().contains("boom"));
    assert_eq!(count().await, 0);
    assert_eq!(after_ran.load(Ordering::SeqCst), 0);
}

#[laravel::test(app = common::create)]
async fn a_failure_inside_one_step_does_not_roll_back_earlier_steps() {
    common::create_items_table().await.unwrap();

    let result = Seeder::new("partial")
        .step("Kept", || async {
            insert("kept").await?;

            Ok(())
        })
        .step("Fails", || async {
            Err::<(), _>(laravel::Error::msg("boom"))
        })
        .run()
        .await;

    assert!(result.is_err());
    assert_eq!(count().await, 1);
}

#[laravel::test(app = common::create)]
async fn on_error_replaces_the_failure() {
    let error = Seeder::new("replaced")
        .step("Fails", || async {
            Err::<(), _>(laravel::Error::msg("boom"))
        })
        .on_error(|_| laravel::Error::msg("replaced"))
        .run()
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "replaced");
}

#[laravel::test(app = common::create)]
async fn a_unique_violation_is_retried_once_by_default() {
    common::create_items_table().await.unwrap();
    insert("taken").await.unwrap();
    let attempts = Arc::new(AtomicU32::new(0));
    let counter = attempts.clone();

    // Fails on the first run, then writes a free name, like a factory picking a new value.
    let report = Seeder::new("retry")
        .step("Insert", move || {
            let attempt = counter.fetch_add(1, Ordering::SeqCst);

            async move {
                insert(if attempt == 0 { "taken" } else { "free" }).await?;

                Ok(())
            }
        })
        .run()
        .await
        .unwrap();

    assert_eq!(attempts.load(Ordering::SeqCst), 2);
    assert_eq!(report.steps[0].retries, 1);
    assert_eq!(count().await, 2);
}

#[laravel::test(app = common::create)]
async fn a_unique_violation_fails_when_retries_are_disabled() {
    common::create_items_table().await.unwrap();
    insert("taken").await.unwrap();
    let attempts = Arc::new(AtomicU32::new(0));
    let counter = attempts.clone();

    let step = Step::new("Insert", move || {
        counter.fetch_add(1, Ordering::SeqCst);

        async {
            insert("taken").await?;

            Ok(())
        }
    })
    .with_unique_retries(0);

    let error = Seeder::new("no retry")
        .step_with(step)
        .run()
        .await
        .unwrap_err();

    assert!(db::is_unique_violation(&error));
    assert_eq!(attempts.load(Ordering::SeqCst), 1);
}

#[laravel::test(app = common::create)]
async fn a_unique_violation_fails_after_the_retries_run_out() {
    common::create_items_table().await.unwrap();
    insert("taken").await.unwrap();
    let attempts = Arc::new(AtomicU32::new(0));
    let counter = attempts.clone();

    let error = Seeder::new("exhausted")
        .step("Insert", move || {
            counter.fetch_add(1, Ordering::SeqCst);

            async {
                insert("taken").await?;

                Ok(())
            }
        })
        .run()
        .await
        .unwrap_err();

    assert!(db::is_unique_violation(&error));
    assert_eq!(attempts.load(Ordering::SeqCst), 2);
}

#[laravel::test(app = common::create)]
async fn a_unique_violation_is_not_retried_without_transactions() {
    common::create_items_table().await.unwrap();
    insert("taken").await.unwrap();
    let attempts = Arc::new(AtomicU32::new(0));
    let counter = attempts.clone();

    let result = Seeder::new("no transactions")
        .without_transactions()
        .step("Insert", move || {
            counter.fetch_add(1, Ordering::SeqCst);

            async {
                insert("taken").await?;

                Ok(())
            }
        })
        .run()
        .await;

    assert!(result.is_err());
    assert_eq!(attempts.load(Ordering::SeqCst), 1);
}

#[laravel::test(app = common::create)]
async fn the_run_future_can_cross_threads() {
    fn assert_send<T: Send>(_: &T) {}

    let run = Seeder::new("send").step("Step", || async { Ok(()) }).run();

    assert_send(&run);
    run.await.unwrap();
}

#[laravel::test(app = common::create)]
async fn without_model_events_options_run_the_steps() {
    let report = Seeder::new("muted")
        .without_model_events()
        .step("Seeder wide", || async { Ok(()) })
        .step_with(Step::new("Own", || async { Ok(()) }).without_model_events())
        .run()
        .await
        .unwrap();

    assert_eq!(report.steps.len(), 2);
}

#[laravel::test(app = common::create)]
async fn a_step_is_a_savepoint_inside_an_outer_transaction() {
    common::create_items_table().await.unwrap();

    db::transaction(async |_| {
        insert("outer").await?;

        Seeder::new("nested")
            .step("Skipped", || async {
                insert("inner").await?;

                Ok(skip(""))
            })
            .run()
            .await?;

        Ok(())
    })
    .await
    .unwrap();

    assert_eq!(count().await, 1);
}
