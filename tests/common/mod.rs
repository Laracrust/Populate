//! Shared test application and helpers for the `laracrust-populate` suites.

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use laracrust_populate::PopulateServiceProvider;
use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Returns a test application builder on an in-memory SQLite database.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("DATABASE_URL", "sqlite::memory:"),
            ("DB_MAX_CONNECTIONS", "1"),
        ])
        .refresh_database()
        .with_providers(|providers| {
            providers.add(PopulateServiceProvider);
        })
}

/// Builds the default test application.
pub fn create() -> Application {
    configure().create()
}

/// Creates the `items` table the tests write to; `name` is unique.
pub async fn create_items_table() -> laravel::Result<()> {
    laravel::db::default_connection()?
        .schema()
        .create("items", |table| {
            table.id();
            table.string("name").unique();
        })
        .await
}

/// Creates an empty directory under the system temporary directory, unique per call.
pub fn temp_dir() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);

    let dir = std::env::temp_dir().join(format!(
        "laracrust-populate-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the temporary directory can be created");
    dir
}

/// Builds a test application whose base path is a fresh temporary directory.
pub fn create_in_temp_dir() -> Application {
    Application::configure()
        .for_testing(temp_dir())
        .with_envs([("DATABASE_URL", "sqlite::memory:")])
        .with_providers(|providers| {
            providers.add(PopulateServiceProvider);
        })
        .create()
}
