//! Service provider registering the `make:super-seeder` command.

use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::command::MakeSuperSeeder;

/// Registers the `make:super-seeder` command.
///
/// ```no_run
/// use laracrust_populate::PopulateServiceProvider;
/// use laravel::Application;
///
/// Application::configure().with_providers(|providers| {
///     providers.add(PopulateServiceProvider);
/// });
/// ```
pub struct PopulateServiceProvider;

impl ServiceProvider for PopulateServiceProvider {
    /// Adds the generator command to the application's console.
    fn register(&self, app: &mut Registrar) {
        app.commands().add::<MakeSuperSeeder>();
    }
}
