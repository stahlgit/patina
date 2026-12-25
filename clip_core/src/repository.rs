use crate::domain::{Entry, Folder};

mod error;
mod sqlite;

use uuid::Uuid;

pub use error::{RepositoryError, StorageError};
pub use sqlite::SqliteRepository;

/// Persistent storage of folders and entries.
pub trait Repository {
    /// Returns all folders in any order, including tombstones.
    fn load_folders(&self) -> Result<Vec<Folder>, RepositoryError>;

    /// Inserts `folder`, or overwrites the stored one with the same id.
    fn save_folder(&mut self, folder: &Folder) -> Result<(), RepositoryError>;

    /// Stores folder tombstones and marks entries held by those folders as deleted.
    ///
    /// Either everything is stored, or nothing is.
    fn delete_folders(&mut self, tombstones: &[Folder]) -> Result<(), RepositoryError>;

    /// Returns live entries directly in `folder_id`, `None` is root.
    fn entries_in(&self, folder_id: Option<Uuid>) -> Result<Vec<Entry>, RepositoryError>;

    /// Inserts `entry`, or overwrites the stored one with the same id.
    fn save_entry(&mut self, entry: &Entry) -> Result<(), RepositoryError>;
}
