//! Tests for the `make:super-seeder` command, run against a temporary base path.

mod common;

use std::fs;
use std::path::PathBuf;

use laravel::Application;
use laravel::testing::prelude::*;

const SEEDER: &str = "database/seeders/user_roles.rs";

/// Returns the temporary base path of the test application.
fn base_path() -> PathBuf {
    laravel::config().app.base_path.clone()
}

#[laravel::test(app = common::create_in_temp_dir)]
async fn it_writes_the_seeder_from_the_embedded_stub(app: Application) {
    app.command("make:super-seeder UserRoles")
        .await
        .assert_successful()
        .assert_error_output_contains(SEEDER);

    let contents = fs::read_to_string(base_path().join(SEEDER)).expect("the seeder is written");
    assert!(contents.contains("pub async fn user_roles()"));
    assert!(contents.contains("Seeder::new(\"user_roles\")"));
    assert!(!contents.contains("{{"));
}

#[laravel::test(app = common::create_in_temp_dir)]
async fn it_prefers_the_application_stub(app: Application) {
    fs::create_dir_all(base_path().join("stubs")).unwrap();
    fs::write(
        base_path().join("stubs/super-seeder.stub"),
        "// custom {{ name }}\n",
    )
    .unwrap();

    app.command("make:super-seeder user_roles")
        .await
        .assert_successful();

    let contents = fs::read_to_string(base_path().join(SEEDER)).unwrap();
    assert_eq!(contents, "// custom user_roles\n");
}

#[laravel::test(app = common::create_in_temp_dir)]
async fn it_refuses_to_overwrite_without_force(app: Application) {
    app.command("make:super-seeder user_roles")
        .await
        .assert_successful();
    fs::write(base_path().join(SEEDER), "// edited").unwrap();

    app.command("make:super-seeder user_roles")
        .await
        .assert_failed()
        .assert_error_output_contains("already exists");

    assert_eq!(
        fs::read_to_string(base_path().join(SEEDER)).unwrap(),
        "// edited"
    );
}

#[laravel::test(app = common::create_in_temp_dir)]
async fn it_overwrites_with_force(app: Application) {
    app.command("make:super-seeder user_roles")
        .await
        .assert_successful();
    fs::write(base_path().join(SEEDER), "// edited").unwrap();

    app.command("make:super-seeder user_roles --force")
        .await
        .assert_successful();

    let contents = fs::read_to_string(base_path().join(SEEDER)).unwrap();
    assert!(contents.contains("pub async fn user_roles()"));
}

#[laravel::test(app = common::create_in_temp_dir)]
async fn it_declares_the_module_once_in_an_existing_mod_file(app: Application) {
    let mod_file = base_path().join("database/seeders/mod.rs");
    fs::create_dir_all(mod_file.parent().unwrap()).unwrap();
    fs::write(&mod_file, "mod roles;").unwrap();

    app.command("make:super-seeder user_roles")
        .await
        .assert_successful();
    app.command("make:super-seeder user_roles --force")
        .await
        .assert_successful();

    assert_eq!(
        fs::read_to_string(&mod_file).unwrap(),
        "mod roles;\npub mod user_roles;\n"
    );
}

#[laravel::test(app = common::create_in_temp_dir)]
async fn it_does_not_create_a_mod_file(app: Application) {
    app.command("make:super-seeder user_roles")
        .await
        .assert_successful();

    assert!(!base_path().join("database/seeders/mod.rs").exists());
}

#[laravel::test(app = common::create_in_temp_dir)]
async fn it_rejects_names_that_leave_the_seeders_directory(app: Application) {
    app.command("make:super-seeder ../evil")
        .await
        .assert_failed();

    assert!(!base_path().join("database").exists());
}
