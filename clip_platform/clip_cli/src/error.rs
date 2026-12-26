use std::path::PathBuf;

use clip_core::{domain::PasswordError, repository::StorageError, service::ServiceError};
use clip_platform::ClipboardError;
use uuid::Uuid;

/// Failure of a command.
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    #[error("cannot choose default database path: user data directory is unknown, use --db")]
    UnknownDataDir,
    #[error("cannot create directory {path} for the database")]
    CreateDataDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("cannot read password")]
    ReadPassword(#[source] std::io::Error),
    #[error("cannot create database: entered passwords differ")]
    PasswordMismatch,
    #[error("cannot create folder: its path contains no name")]
    EmptyFolderPath,
    /// Name comes from the command line and matches nothing stored.
    #[error("cannot find folder `{name}` in {}", folder_name(.parent_id))]
    FolderNotFound {
        name: String,
        /// Folder that was searched, `None` is root.
        parent_id: Option<Uuid>,
    },
    #[error("cannot find value {number} in {}: it holds {count} values", folder_name(.folder_id))]
    EntryNotFound {
        number: usize,
        /// Folder that was searched, `None` is root.
        folder_id: Option<Uuid>,
        count: usize,
    },
    #[error("cannot write list to standard output")]
    WriteList(#[source] std::io::Error),
    #[error(transparent)]
    Password(#[from] PasswordError),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Service(#[from] ServiceError),
    #[error(transparent)]
    Clipboard(#[from] ClipboardError),
}

fn folder_name(folder_id: &Option<Uuid>) -> String {
    match folder_id {
        Some(id) => format!("folder {id}"),
        None => "root folder".to_owned(),
    }
}
