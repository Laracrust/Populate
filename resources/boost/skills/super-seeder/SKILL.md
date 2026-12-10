---
name: laracrust-populate-super-seeder
description: "Use this skill when writing seeders made of steps, skipping, retrying or reporting seeding in Laravel Rust."
---

## Generate a super seeder

Register `PopulateServiceProvider` in `with_providers`, then run:

```shell
cargo run -- make:super-seeder UserSeeder
```

It writes `database/seeders/user_seeder.rs`. Pass `--force` to overwrite. Put your own stub at `stubs/super-seeder.stub` to change the template (`{{ name }}` is the snake case name).

## Write the steps

```rust
use laracrust_populate::{Seeder, Step, skip};
use laravel::db::seeder;

#[seeder]
pub async fn user_seeder() -> laravel::Result<()> {
    Seeder::new("user_seeder")
        .before(|| async { Ok(()) })
        .step("Normal users", || async {
            let users = User::factory().count(5).create().await?;
            Ok(users) // a Vec counts its items
        })
        .step_with(Step::new("Admins", || async { Ok(skip("Already there")) }).with_unique_retries(0))
        .after(|| async { Ok(()) })
        .run()
        .await?;

    Ok(())
}
```

- A step returns `()`, a count, a `Vec<T>` or `skip("reason")`.
- `skip` in a step rolls the step back; in `before` it skips the whole seeder.
- Each step is a transaction (a savepoint inside `db:seed`); a failure stops the run and rolls back that step only.
- A unique violation retries once; the closure must be safe to run twice.
- `without_model_events()` works on the `Seeder` and on a `Step`; `without_transactions()` is on the `Seeder`.

## Test it

`run()` returns a `Report`. Assert on it instead of the console, which writes to standard output.

```rust
let report = Seeder::new("users").step("Users", || async { Ok(2_u64) }).run().await?;

assert_eq!(report.steps[0].outcome, Outcome::Seeded(2));
```
