# Populate

[![Latest Version on crates.io](https://img.shields.io/crates/v/laracrust-populate.svg)](https://crates.io/crates/laracrust-populate)
[![Documentation](https://docs.rs/laracrust-populate/badge.svg)](https://docs.rs/laracrust-populate)
[![Latest stable test run](https://github.com/Laracrust/Populate/workflows/Tests/badge.svg)](https://github.com/Laracrust/Populate/actions)
[![Codecov coverage](https://codecov.io/gh/Laracrust/Populate/graph/badge.svg)](https://codecov.io/gh/Laracrust/Populate)

Populate your database with supercharged seeders made of steps in Laravel Rust.

```rust
use laracrust_populate::{Seeder, skip};

#[laravel::db::seeder]
pub async fn users() -> laravel::Result<()> {
    Seeder::new("users")
        .step("Normal users", || async { Ok(5_u64) })
        .step("Banned users", || async { Ok(skip("Already there")) })
        .run()
        .await?;

    Ok(())
}
```

## Keep this package free

[![](.github/assets/support.png)](https://github.com/sponsors/DarkGhostHunter)

Your support allows me to keep this package free, up-to-date and maintainable. Alternatively, you can **spread the word on social media**.

## Requirements

* Rust 1.99 or later (edition 2024)
* Laravel Rust 0.3 (`laravel-rust`)

## Installation

Fire up Cargo and require it into your project:

```bash
cargo add laracrust-populate
```

### Cargo features

The seeders write to the database, and Laravel Rust needs a database driver to compile its `database` feature. Enable the same driver your application uses:

| Feature | Default | Enables |
|---|---|---|
| `sqlite` | Yes | `laravel-rust/database-sqlite` |
| `postgres` | No | `laravel-rust/database-postgres` |
| `mysql` | No | `laravel-rust/database-mysql` (MySQL and MariaDB) |

```bash
cargo add laracrust-populate --no-default-features --features postgres
```

### Register the provider

The provider only adds the `make:super-seeder` command. Building and running a `Seeder` works without it.

```rust
use laracrust_populate::PopulateServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(PopulateServiceProvider);
});
```

## How this works

In Laravel Rust, a seeder is a plain `#[seeder]` function. This package gives you a `Seeder` builder to run inside it. The builder holds labelled steps and runs them in order, each one in its own transaction, so you can retry, skip and report them without writing that plumbing.

## Set up

Create a super seeder with the `make:super-seeder` command and the name of the seeder.

```shell
cargo run -- make:super-seeder UserSeeder
```

It writes `database/seeders/user_seeder.rs` (the name is converted to snake case) and, if `database/seeders/mod.rs` exists, adds `pub mod user_seeder;` to it once. The command refuses to overwrite an existing file unless you pass `--force`.

```rust
use laracrust_populate::Seeder;
use laravel::db::seeder;

/// Populate the database with records.
#[seeder]
pub async fn user_seeder() -> laravel::Result<()> {
    Seeder::new("user_seeder")
        .before(|| async { Ok(()) })
        .step("Seed records", || async { Ok(()) })
        .after(|| async { Ok(()) })
        .run()
        .await?;

    Ok(())
}
```

To change the stub, create `stubs/super-seeder.stub` in your application base path. It wins over the embedded one, and `{{ name }}` is replaced with the snake case name.

## Usage

Add a step with `step(label, closure)`. The label is what the console shows. The closure returns `laravel::Result<O>`, where `O` becomes the step [outcome](#outcomes).

```rust
use laracrust_populate::Seeder;

let report = Seeder::new("users")
    .step("Normal users", || async {
        User::factory().count(5).create().await?;
        Ok(())
    })
    .step("VIP users", || async {
        let users = User::factory().vip().count(3).create().await?;
        Ok(users)
    })
    .run()
    .await?;
```

Steps run in the order you add them. The first failing step stops the run. A seeder without steps fails with `PopulateError::NoSeedSteps`.

`run()` returns a `Report`: its `steps` hold one `StepReport` per step with the `label`, the `outcome` and the number of `retries`.

### Outcomes

What a step returns decides what the console shows and what the report holds:

| Return | Outcome | Console |
|---|---|---|
| `()` | `Outcome::Done` | `~ Label  DONE` |
| `u64`, `usize` | `Outcome::Seeded(count)` | `~ Label  (5) DONE` |
| `Vec<T>` | `Outcome::Seeded(len)` | `~ Label  (5) DONE` |
| `skip("reason")` | `Outcome::Skipped(reason)` | `~ Label  SKIPPED` and the reason |

### Before & After

Use `before()` to run logic before any step, and `after()` to run logic once every step succeeded. If a step fails, `after` does not run.

```rust
Seeder::new("users")
    .before(|| async { Ok(()) })
    .step("Normal users", || async { Ok(()) })
    .after(|| async { Ok(()) })
    .run()
    .await?;
```

### Skipping

Return `skip(reason)` to skip. Returned by `before`, it skips the whole seeder: no step and no `after` runs, and the reason is in `Report::skipped`. Returned by a step, it skips only that step and **rolls back what the step wrote**.

```rust
use laracrust_populate::skip;

Seeder::new("users")
    .before(|| async {
        if Admin::count().await? > 100 {
            return Ok(skip("Too many admins to seed"));
        }

        Ok(laracrust_populate::Outcome::Done)
    })
    .step("Admins", || async {
        if Admin::count().await? > 0 {
            return Ok(skip("There are admins already"));
        }

        Admin::factory().create().await?;
        Ok(())
    })
    .run()
    .await?;
```

### Transactions

Each step runs in its own database transaction, so a failing or skipped step leaves no half-written rows, and earlier steps stay committed. To run the steps without a transaction, call `without_transactions()`. A skipped step then keeps what it wrote, and the unique constraint retry is off.

```rust
Seeder::new("logs").without_transactions().step("Logs", || async { Ok(()) }).run().await?;
```

#### Inside `db:seed`

The `db:seed` command wraps the whole run in one transaction. A step transaction inside it is a **savepoint** of that transaction: when a step fails or is skipped, only that step is rolled back, and when `db:seed` fails later, everything is rolled back, steps that succeeded included.

### Unique constraint retries

A step that hits a unique constraint violation runs once more, since the data that conflicted may be gone after the rollback (or the unique value is random). Set the number of retries with `Step::with_unique_retries()`; `0` disables it. The report holds how many retries happened.

```rust
use laracrust_populate::Step;

Seeder::new("users")
    .step_with(Step::new("Users", || async { Ok(()) }).with_unique_retries(3))
    .step_with(Step::new("Tokens", || async { Ok(()) }).with_unique_retries(0))
    .run()
    .await?;
```

The closure runs again on each retry, so it must be safe to call more than once.

### Model events

Use `without_model_events()` on the `Seeder` to mute model events in every step, or on a `Step` to mute them only there.

```rust
Seeder::new("users")
    .without_model_events()
    .step("Users", || async { Ok(()) })
    .step_with(Step::new("Posts", || async { Ok(()) }).without_model_events())
    .run()
    .await?;
```

### Handling errors

When a step fails, the seeder prints `! Label  ERROR`, and passes the error to `on_error()`. The error you return replaces the original one.

```rust
Seeder::new("users")
    .on_error(|error| laravel::Error::msg(format!("Seeding users failed: {error}")))
    .step("Users", || async { Ok(()) })
    .run()
    .await?;
```

### Console output

Each step prints one line as it finishes: `~ Label  DONE`, `~ Label  (5) DONE`, `~ Label  SKIPPED` (with the reason below), `~ Label  RETRY UNIQUE` before a retry, and `! Label  ERROR`.

These lines go to the **standard output**, because a `#[seeder]` function has no console handle. Assert on the returned `Report` in your tests instead of the output.

## Testing

Run the seeder inside a test application and assert the `Report` and the database.

```rust
#[laravel::test(app = create)]
async fn it_seeds_users() {
    let report = users_seeder().run().await.unwrap();

    assert_eq!(report.steps[0].outcome, Outcome::Seeded(5));
}
```

## Differences from the PHP package

| PHP feature | Rust port | Reason |
|---|---|---|
| Seeders extend `Laragear\Populate\Seeder`, with steps found by the `seed` method prefix or `#[SeedStep]` | `Seeder::new(..).step(label, closure)` inside a `#[seeder]` function | Rust has no runtime reflection |
| `before()` and `after()` methods | `before(closure)` and `after(closure)` | Same reason |
| `$this->skip()` throws to skip | Return `skip(reason)` | No exceptions for flow control |
| Container injection and arguments in steps | Closures capture what they need; resolve services with `laravel::resolve` | No container-called methods |
| Steps return factories or models and the package creates them | The step calls `.create().await?` itself; a `Vec<T>` return still counts its items | No return-value magic |
| `db:seed --continue` and the continue file | Not ported | `db:seed` rolls everything back on failure, so nothing is left to resume; a package cannot add options to `db:seed` |
| `vendor:publish --tag=stubs` | Put your stub at `stubs/super-seeder.stub` | No publishing in Laravel Rust |
| Classic `run()` seeders | A plain `#[seeder]` function | It already is one |
| A skip inside a step committed its writes (the code, not the README) | A skip inside a step rolls back the step | The documented behaviour wins |
| `$usesTransactions` property (documented, never read) | `without_transactions()` | Documented behaviour made real |
| Console lines through the Artisan output | Standard output (`println!`) | A `#[seeder]` function has no console handle |
| Pipeline classes | One run function with private helpers | Internal plumbing |
| `Seeder::run()` returns nothing | Returns a `Report` | Tests assert on values |

## Laravel Boost compatibility

This package includes Laravel Boost AI Guidelines for your agents, and the following AI Skills:

- Super seeders

* `resources/boost/guidelines/core.md`
* `resources/boost/skills/super-seeder/SKILL.md`

> [!NOTE]
>
> `laravel-rust` 0.3 does not yet include a package Boost consumer command (equivalent to `php artisan boost:update`). These files are pickup-ready for when framework support lands, and are usable directly by AI coding agents reading this repository today.

## Security

If you discover any security-related issues, please email darkghosthunter@gmail.com instead of using the issue tracker.

# License

This specific package version is licensed under the terms of the [MIT License](LICENSE), at the time of publishing.

[Laravel](https://laravel.com) is a Trademark of [Taylor Otwell](https://github.com/TaylorOtwell/). Copyright © 2011–2026 Laravel LLC.
