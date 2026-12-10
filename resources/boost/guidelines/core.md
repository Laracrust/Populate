# Super seeders

- Use `laracrust_populate` to write seeders made of labelled steps. A seeder is still a `#[seeder]` function (`laravel::db::seeder`); build a `Seeder` inside it and call `.run().await?`.
- Add steps with `step(label, closure)`; use `step_with(Step::new(..).with_unique_retries(n).without_model_events())` for per-step options. The closure returns `laravel::Result<O>` with `O` as `()`, a count (`u64`, `usize`), a `Vec<T>`, or `skip("reason")`.
- Each step runs in its own transaction (a savepoint inside `db:seed`). A failing step stops the run and rolls back only itself. `skip(reason)` from a step rolls that step back; from `before` it skips the whole seeder.
- A unique constraint violation retries the step once by default; `with_unique_retries(0)` disables it. Keep step closures safe to run twice. `without_transactions()` turns transactions and retries off.
- `run()` returns a `Report` (`steps` with `label`, `outcome`, `retries`; `skipped`). Console lines go to standard output; assert on the `Report` in tests.
- A seeder without steps fails with `PopulateError::NoSeedSteps`. `on_error(|error| ..)` may replace a step failure.
- Generate one with `make:super-seeder {name} [--force]` after registering `PopulateServiceProvider` in `with_providers`. It writes `database/seeders/<snake_name>.rs` and declares the module in `database/seeders/mod.rs` when that file exists. An application stub at `stubs/super-seeder.stub` wins over the embedded one.
- Activate the `laracrust-populate-super-seeder` skill when writing or generating seeders.
