//! Shared test application and helpers for the `laracrust-populate` suites.

#![allow(dead_code)]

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
