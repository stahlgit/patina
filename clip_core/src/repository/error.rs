use std::path::PathBuf;

use uuid::Uuid;

/// Failure while reading or writing an open repository.
#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    #[error("cannot load folders")]
    LoadFolders(#[source] rusqlite::Error),
    #[error("cannot save folder {id}")]
    SaveFolder {
        id: Uuid,
        #[source]
        source: rusqlite::Error,
    },
    #[error("cannot begin transaction deleting {count} folders")]
    BeginDeleteFolders {
        count: usize,
        #[source]
        source: rusqlite::Error,
    },
    #[error("cannot store tombstone of folder {id}")]
    DeleteFolder {
        id: Uuid,
        #[source]
        source: rusqlite::Error,
    },
    #[error("cannot mark entries of folder {folder_id} as deleted")]
    DeleteFolderEntries {
        folder_id: Uuid,
        #[source]
        source: rusqlite::Error,
    },
    #[error("cannot commit transaction deleting {count} folders")]
    CommitDeleteFolders {
        count: usize,
        #[source]
        source: rusqlite::Error,
    },
    #[error("cannot load entries of {}", folder_name(.folder_id))]
    LoadEntries {
        /// Folder being read, `None` is root.
        folder_id: Option<Uuid>,
        #[source]
        source: rusqlite::Error,
    },
    #[error("cannot save entry {id}")]
    SaveEntry {
        id: Uuid,
        #[source]
        source: rusqlite::Error,
    },
    #[error("cannot change database password")]
    ChangePassword(#[source] rusqlite::Error),
}

/// Failure while creating or unlocking a repository.
///
/// Path of an in-memory database is `:memory:`.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("cannot create database file at {path}")]
    CreateFile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("cannot open database at {path}")]
    Open {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("cannot set encryption key of database at {path}")]
    SetKey {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    /// SQLCipher cannot tell these two cases apart.
    #[error("cannot unlock database at {path}: password is wrong or the file is damaged")]
    WrongPassword {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("cannot verify encryption key of database at {path}")]
    VerifyKey {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("cannot enable foreign keys in database at {path}")]
    EnableForeignKeys {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("cannot read schema version of database at {path}")]
    ReadSchemaVersion {
        path: PathBuf,
        #[source]
        source: rusqlite::Error,
    },
    #[error("cannot create schema version {version} in database at {path}")]
    CreateSchema {
        path: PathBuf,
        version: i64,
        #[source]
        source: rusqlite::Error,
    },
    #[error("cannot use database at {path}: schema version is {found}, expected {expected}")]
    UnsupportedSchema {
        path: PathBuf,
        found: i64,
        expected: i64,
    },
}

fn folder_name(folder_id: &Option<Uuid>) -> String {
    match folder_id {
        Some(id) => format!("folder {id}"),
        None => "root folder".to_owned(),
    }
}
