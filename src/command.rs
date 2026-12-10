//! The `make:super-seeder` generator command.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use laravel::console::{Console, clap};
use laravel::str::Str as _;

use crate::error::PopulateError;

/// Stub embedded in the crate, used when the application has no `stubs/super-seeder.stub`.
const STUB: &str = include_str!("../resources/stubs/super-seeder.stub");

/// Create a super seeder.
#[derive(clap::Parser)]
#[command(name = "make:super-seeder")]
pub(crate) struct MakeSuperSeeder {
    /// Name of the seeder, such as `Roles` or `roles`.
    name: String,
    /// Overwrite the seeder when it already exists.
    #[arg(long)]
    force: bool,
}

#[laravel::console::command]
impl MakeSuperSeeder {
    /// Writes the seeder under the application's base path and reports where.
    async fn handle(self, console: &mut Console) -> laravel::Result<()> {
        let path = generate(&laravel::config().app.base_path, &self.name, self.force)?;
        console.success(format!("Seeder created at `{path}`."));
        Ok(())
    }
}

/// Writes `database/seeders/<name>.rs` under `base_path` and declares its module.
///
/// The application's `stubs/super-seeder.stub` wins over the embedded stub. The name is converted
/// to snake case and may hold only letters, digits and underscores, so it cannot leave
/// `database/seeders`. Returns the relative path written.
///
/// # Errors
///
/// Returns [`PopulateError::SeederAlreadyExists`] when the file exists and `force` is off, and an
/// error when the name is invalid or a file operation fails.
pub(crate) fn generate(base_path: &Path, name: &str, force: bool) -> laravel::Result<String> {
    let name = name.snake();
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(laravel::Error::msg(format!(
            "seeder name `{name}` can only have letters, digits, and underscores"
        )));
    }

    let path = format!("database/seeders/{name}.rs");
    let file = base_path.join(&path);
    if file.exists() && !force {
        return Err(PopulateError::SeederAlreadyExists { path }.into());
    }

    let stub = fs::read_to_string(base_path.join("stubs/super-seeder.stub"))
        .unwrap_or_else(|_| STUB.to_owned());
    fs::create_dir_all(base_path.join("database/seeders"))?;
    fs::write(&file, stub.replace("{{ name }}", &name))?;

    declare_module(&base_path.join("database/seeders/mod.rs"), &name)?;

    Ok(path)
}

/// Appends `pub mod <name>;` to the seeders `mod.rs` when that file exists and lacks the line.
fn declare_module(mod_file: &Path, name: &str) -> laravel::Result<()> {
    let Ok(contents) = fs::read_to_string(mod_file) else {
        return Ok(());
    };
    let declaration = format!("pub mod {name};");
    if contents.lines().any(|line| line.trim() == declaration) {
        return Ok(());
    }

    let mut file = OpenOptions::new().append(true).open(mod_file)?;
    // A file that does not end in a newline would glue the declaration to its last line.
    let separator = if contents.is_empty() || contents.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    writeln!(file, "{separator}{declaration}")?;
    Ok(())
}
