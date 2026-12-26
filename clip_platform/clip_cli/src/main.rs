//! Command line front end of the clipboard manager.

mod args;
mod commands;
mod error;
mod password;

use std::{error::Error, fs, io, path::PathBuf, process::ExitCode};

use args::{Args, Command};
use clap::Parser;
use clip_core::{domain::Payload, repository::SqliteRepository, service::ClipService};
use clip_platform::{ArboardClipboard, ClipboardBackend};
use error::CliError;
use uuid::Uuid;

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            print_error(&error);
            ExitCode::FAILURE
        }
    }
}

fn run(args: Args) -> Result<(), CliError> {
    match args.command {
        // Init
        Command::Init => init(args.db),
        // mkdir
        Command::Mkdir { folder } => commands::mkdir(&mut unlock(args.db)?, &folder),
        // Add
        Command::Add {
            text,
            folder,
            label,
        } => {
            let (mut service, folder_id) = open_folder(args.db, folder.as_deref())?;
            let text = match text {
                Some(text) => text,
                None => ArboardClipboard::connect()?.read_text()?,
            };
            service.add_entry(folder_id, label, Payload::Text(text))?;
            Ok(())
        }
        // ls
        Command::Ls { folder } => {
            let (service, folder_id) = open_folder(args.db, folder.as_deref())?;
            commands::ls(&service, folder_id, &mut io::stdout().lock())
        }
        // copy
        Command::Copy { number, folder } => {
            let (service, folder_id) = open_folder(args.db, folder.as_deref())?;
            let text = commands::text_of(&service, folder_id, number)?;
            // Lock the database, waiting below can take hours.
            drop(service);
            let mut clipboard = ArboardClipboard::connect()?;
            eprintln!("Holding the value until something else is copied, Ctrl+C to stop.");
            Ok(clipboard.hold_text(&text)?)
        }
    }
}

fn init(db: Option<PathBuf>) -> Result<(), CliError> {
    let path = match db {
        Some(path) => path,
        None => {
            let path = default_path()?;
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir).map_err(|source| CliError::CreateDataDir {
                    path: dir.to_path_buf(),
                    source,
                })?;
            }
            path
        }
    };
    SqliteRepository::create(&path, &password::ask_new()?)?;
    eprintln!("Created {}", path.display());
    Ok(())
}

fn unlock(db: Option<PathBuf>) -> Result<ClipService<SqliteRepository>, CliError> {
    let path = db.map_or_else(default_path, Ok)?;
    let repository = SqliteRepository::open(path, &password::ask()?)?;
    Ok(ClipService::load(repository)?)
}

fn default_path() -> Result<PathBuf, CliError> {
    let dir = dirs::data_dir().ok_or(CliError::UnknownDataDir)?;
    Ok(dir.join("patina").join("patina.db"))
}

fn open_folder(
    db: Option<PathBuf>,
    folder: Option<&str>,
) -> Result<(ClipService<SqliteRepository>, Option<Uuid>), CliError> {
    let service: ClipService<SqliteRepository> = unlock(db)?;
    let folder_id: Option<Uuid> = commands::find_folder(service.tree(), folder)?;
    Ok((service, folder_id))
}

/// Prints `error` with everything that caused it, one cause per line.
fn print_error(error: &dyn Error) {
    eprintln!("error: {error}");
    let mut cause = error.source();
    while let Some(error) = cause {
        eprintln!("  caused by: {error}");
        cause = error.source();
    }
}
