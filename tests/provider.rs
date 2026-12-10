//! Tests for what `PopulateServiceProvider` registers.

mod common;

use laracrust_meta_testing::ProviderAssertions;
use laravel::Application;

#[laravel::test(app = common::create)]
async fn it_registers_the_provider_and_its_command(app: Application) {
    app.assert_has_provider("PopulateServiceProvider");
    app.assert_has_command("make:super-seeder").await;
}
