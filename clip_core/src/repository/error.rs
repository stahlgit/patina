use std::path::PathBuf;

/// Failure while reading or writing an open repository.
#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    #[error("database error")]
    Database(#[from] rusqlite::Error),
}

/// Failure while creating or unlocking a repository.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    /// SQLCipher cannot tell these two cases apart.
    #[error("authentication failed or database is corrupted: {0}")]
    WrongPassword(#[source] rusqlite::Error),

    #[error("unsupported database schema version {found} (expected {expected})")]
    UnsupportedSchema { found: i64, expected: i64 },

    #[error("cannot create database file at {path}: {source}")]
    CreateFile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}
