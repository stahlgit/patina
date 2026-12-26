use std::{fs::File, path::Path};

use chrono::{DateTime, Utc};
use rusqlite::{Connection, ErrorCode, OpenFlags, Row, named_params};
use uuid::Uuid;

use super::{Repository, RepositoryError, StorageError};
use crate::domain::{Entry, Folder, MasterPassword, Payload};

const SCHEMA: &str = include_str!("schema.sql");
const SCHEMA_VERSION: i64 = 1;

/// [`Repository`] stored in a SQLite database encrypted by SQLCipher.
pub struct SqliteRepository {
    conn: Connection,
}

impl SqliteRepository {
    /// Creates a new database file at `path`, encrypted with `password`.
    ///
    /// Fails when the file already exists.
    pub fn create(path: impl AsRef<Path>, password: &MasterPassword) -> Result<Self, StorageError> {
        let path = path.as_ref();
        File::create_new(path).map_err(|source| StorageError::CreateFile {
            path: path.to_path_buf(),
            source,
        })?;
        Self::open(path, password)
    }

    /// Unlocks the existing database file at `path`.
    ///
    /// Drop the repository to lock it again.
    pub fn open(path: impl AsRef<Path>, password: &MasterPassword) -> Result<Self, StorageError> {
        let path = path.as_ref();
        // Without the CREATE flag, so that a missing file is an error.
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(
            |source| StorageError::Open {
                path: path.to_path_buf(),
                source,
            },
        )?;
        unlock(&conn, path, password)?;
        Self::from_connection(conn, path)
    }

    /// Encrypts the whole database again with `new_password`.
    pub fn change_password(
        &mut self,
        new_password: &MasterPassword,
    ) -> Result<(), RepositoryError> {
        self.conn
            .pragma_update(None, "rekey", new_password.expose())
            .map_err(RepositoryError::ChangePassword)
    }

    /// Opens an empty unencrypted database that disappears when dropped.
    pub fn open_in_memory() -> Result<Self, StorageError> {
        let path = Path::new(":memory:");
        let conn = Connection::open_in_memory().map_err(|source| StorageError::Open {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_connection(conn, path)
    }

    /// Prepares an unlocked connection, `path` only describes it in errors.
    fn from_connection(mut conn: Connection, path: &Path) -> Result<Self, StorageError> {
        conn.pragma_update(None, "foreign_keys", true)
            .map_err(|source| StorageError::EnableForeignKeys {
                path: path.to_path_buf(),
                source,
            })?;
        migrate(&mut conn, path)?;
        Ok(Self { conn })
    }
}

impl Repository for SqliteRepository {
    fn load_folders(&self) -> Result<Vec<Folder>, RepositoryError> {
        select_folders(&self.conn).map_err(RepositoryError::LoadFolders)
    }

    fn save_folder(&mut self, folder: &Folder) -> Result<(), RepositoryError> {
        upsert_folder(&self.conn, folder).map_err(|source| RepositoryError::SaveFolder {
            id: folder.id,
            source,
        })
    }

    fn delete_folders(&mut self, tombstones: &[Folder]) -> Result<(), RepositoryError> {
        let count = tombstones.len();
        // Dropping the transaction without commit rolls it back.
        let tx = self
            .conn
            .transaction()
            .map_err(|source| RepositoryError::BeginDeleteFolders { count, source })?;
        for folder in tombstones {
            upsert_folder(&tx, folder).map_err(|source| RepositoryError::DeleteFolder {
                id: folder.id,
                source,
            })?;
            tx.execute(
                "UPDATE entries SET deleted = 1, updated_at = :updated_at
                 WHERE folder_id = :folder_id AND deleted = 0",
                named_params! {
                    ":folder_id": folder.id,
                    ":updated_at": folder.updated_at.timestamp_millis(),
                },
            )
            .map_err(|source| RepositoryError::DeleteFolderEntries {
                folder_id: folder.id,
                source,
            })?;
        }
        tx.commit()
            .map_err(|source| RepositoryError::CommitDeleteFolders { count, source })
    }

    fn entries_in(&self, folder_id: Option<Uuid>) -> Result<Vec<Entry>, RepositoryError> {
        select_entries(&self.conn, folder_id)
            .map_err(|source| RepositoryError::LoadEntries { folder_id, source })
    }

    fn save_entry(&mut self, entry: &Entry) -> Result<(), RepositoryError> {
        let Payload::Text(text) = &entry.payload;
        self.conn
            .execute(
                "INSERT INTO entries (id, folder_id, label, text, updated_at, deleted)
             VALUES (:id, :folder_id, :label, :text, :updated_at, :deleted)
             ON CONFLICT(id) DO UPDATE SET
                 folder_id = excluded.folder_id,
                 label = excluded.label,
                 text = excluded.text,
                 updated_at = excluded.updated_at,
                 deleted = excluded.deleted",
                named_params! {
                    ":id": entry.id,
                    ":folder_id": entry.folder_id,
                    ":label": entry.label,
                    ":text": text,
                    ":updated_at": entry.updated_at.timestamp_millis(),
                    ":deleted": entry.deleted,
                },
            )
            .map_err(|source| RepositoryError::SaveEntry {
                id: entry.id,
                source,
            })?;
        Ok(())
    }
}

/// Sets the encryption key and verifies it, must run before any other statement.
fn unlock(conn: &Connection, path: &Path, password: &MasterPassword) -> Result<(), StorageError> {
    conn.pragma_update(None, "key", password.expose())
        .map_err(|source| StorageError::SetKey {
            path: path.to_path_buf(),
            source,
        })?;
    // Setting a wrong key succeeds, only the first read fails.
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
        .map_err(|source| {
            let path = path.to_path_buf();
            match source.sqlite_error_code() {
                Some(ErrorCode::NotADatabase) => StorageError::WrongPassword { path, source },
                _ => StorageError::VerifyKey { path, source },
            }
        })
}

/// Creates the schema in a new database and rejects unknown schema versions.
fn migrate(conn: &mut Connection, path: &Path) -> Result<(), StorageError> {
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|source| StorageError::ReadSchemaVersion {
            path: path.to_path_buf(),
            source,
        })?;
    match version {
        0 => create_schema(conn).map_err(|source| StorageError::CreateSchema {
            path: path.to_path_buf(),
            version: SCHEMA_VERSION,
            source,
        }),
        SCHEMA_VERSION => Ok(()),
        other => Err(StorageError::UnsupportedSchema {
            path: path.to_path_buf(),
            found: other,
            expected: SCHEMA_VERSION,
        }),
    }
}

fn create_schema(conn: &mut Connection) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute_batch(SCHEMA)?;
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    tx.commit()
}

fn select_folders(conn: &Connection) -> rusqlite::Result<Vec<Folder>> {
    let mut statement =
        conn.prepare("SELECT id, parent_id, name, position, updated_at, deleted FROM folders")?;
    statement.query_map([], folder_from_row)?.collect()
}

fn select_entries(conn: &Connection, folder_id: Option<Uuid>) -> rusqlite::Result<Vec<Entry>> {
    // `IS` matches NULL as well, `=` never does.
    let mut statement = conn.prepare(
        "SELECT id, folder_id, label, text, updated_at, deleted FROM entries
         WHERE folder_id IS :folder_id AND deleted = 0
         ORDER BY rowid",
    )?;
    statement
        .query_map(named_params! { ":folder_id": folder_id }, entry_from_row)?
        .collect()
}

/// Takes a plain connection, so that it also works inside a transaction.
fn upsert_folder(conn: &Connection, folder: &Folder) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO folders (id, parent_id, name, position, updated_at, deleted)
         VALUES (:id, :parent_id, :name, :position, :updated_at, :deleted)
         ON CONFLICT(id) DO UPDATE SET
             parent_id = excluded.parent_id,
             name = excluded.name,
             position = excluded.position,
             updated_at = excluded.updated_at,
             deleted = excluded.deleted",
        named_params! {
            ":id": folder.id,
            ":parent_id": folder.parent_id,
            ":name": folder.name,
            ":position": folder.position,
            ":updated_at": folder.updated_at.timestamp_millis(),
            ":deleted": folder.deleted,
        },
    )?;
    Ok(())
}

fn folder_from_row(row: &Row) -> rusqlite::Result<Folder> {
    Ok(Folder {
        id: row.get("id")?,
        parent_id: row.get("parent_id")?,
        name: row.get("name")?,
        position: row.get("position")?,
        updated_at: updated_at(row)?,
        deleted: row.get("deleted")?,
    })
}

fn entry_from_row(row: &Row) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: row.get("id")?,
        label: row.get("label")?,
        folder_id: row.get("folder_id")?,
        payload: Payload::Text(row.get("text")?),
        updated_at: updated_at(row)?,
        deleted: row.get("deleted")?,
    })
}

/// Reads column `updated_at`, stored as Unix milliseconds.
fn updated_at(row: &Row) -> rusqlite::Result<DateTime<Utc>> {
    let column = row.as_ref().column_index("updated_at")?;
    let millis = row.get(column)?;
    DateTime::from_timestamp_millis(millis)
        .ok_or(rusqlite::Error::IntegralValueOutOfRange(column, millis))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{FolderTree, time::now};

    fn repository() -> SqliteRepository {
        SqliteRepository::open_in_memory().unwrap()
    }

    fn password(value: &str) -> MasterPassword {
        MasterPassword::new(value.into()).unwrap()
    }

    fn folder(parent_id: Option<Uuid>, name: &str) -> Folder {
        Folder {
            id: Uuid::new_v4(),
            parent_id,
            name: name.to_owned(),
            position: 0,
            updated_at: now(),
            deleted: false,
        }
    }

    fn entry(folder_id: Option<Uuid>, text: &str) -> Entry {
        Entry {
            id: Uuid::new_v4(),
            label: None,
            folder_id,
            payload: Payload::Text(text.to_owned()),
            updated_at: now(),
            deleted: false,
        }
    }

    #[test]
    fn saved_folder_is_loaded_unchanged() {
        let mut repository = repository();
        let root = folder(None, "root");
        let child = folder(Some(root.id), "child");
        repository.save_folder(&root).unwrap();
        repository.save_folder(&child).unwrap();

        let loaded = repository.load_folders().unwrap();
        assert_eq!(loaded.len(), 2);
        assert!(loaded.contains(&root));
        assert!(loaded.contains(&child));
    }

    #[test]
    fn saving_folder_again_overwrites_it() {
        let mut repository = repository();
        let mut a = folder(None, "a");
        repository.save_folder(&a).unwrap();
        a.name = "renamed".to_owned();
        a.position = 3;
        repository.save_folder(&a).unwrap();
        assert_eq!(repository.load_folders().unwrap(), vec![a]);
    }

    #[test]
    fn entries_are_returned_by_folder_in_creation_order() {
        let mut repository = repository();
        let a = folder(None, "a");
        repository.save_folder(&a).unwrap();
        let in_root = entry(None, "root");
        let mut first = entry(Some(a.id), "first");
        let second = entry(Some(a.id), "second");
        for entry in [&in_root, &first, &second] {
            repository.save_entry(entry).unwrap();
        }
        first.label = Some("label".to_owned());
        repository.save_entry(&first).unwrap();

        assert_eq!(repository.entries_in(None).unwrap(), vec![in_root]);
        assert_eq!(
            repository.entries_in(Some(a.id)).unwrap(),
            vec![first, second]
        );
    }

    #[test]
    fn deleted_entry_is_not_returned() {
        let mut repository = repository();
        let mut a = entry(None, "a");
        repository.save_entry(&a).unwrap();
        a.deleted = true;
        repository.save_entry(&a).unwrap();
        assert_eq!(repository.entries_in(None).unwrap(), vec![]);
    }

    #[test]
    fn delete_folders_also_deletes_their_entries_only() {
        let mut repository = repository();
        let mut a = folder(None, "a");
        let b = folder(None, "b");
        repository.save_folder(&a).unwrap();
        repository.save_folder(&b).unwrap();
        let kept = entry(Some(b.id), "kept");
        repository.save_entry(&entry(Some(a.id), "gone")).unwrap();
        repository.save_entry(&kept).unwrap();

        a.deleted = true;
        repository.delete_folders(std::slice::from_ref(&a)).unwrap();

        assert!(repository.load_folders().unwrap().contains(&a));
        assert_eq!(repository.entries_in(Some(a.id)).unwrap(), vec![]);
        assert_eq!(repository.entries_in(Some(b.id)).unwrap(), vec![kept]);
    }

    #[test]
    fn failed_delete_changes_nothing() {
        let mut repository = repository();
        let a = folder(None, "a");
        repository.save_folder(&a).unwrap();
        let held = entry(Some(a.id), "held");
        repository.save_entry(&held).unwrap();

        let mut deleted = a.clone();
        deleted.deleted = true;
        let orphan = folder(Some(Uuid::new_v4()), "orphan");
        let orphan_id = orphan.id;
        assert!(matches!(
            repository.delete_folders(&[deleted, orphan]),
            Err(RepositoryError::DeleteFolder { id, .. }) if id == orphan_id
        ));

        assert_eq!(repository.load_folders().unwrap(), vec![a.clone()]);
        assert_eq!(repository.entries_in(Some(a.id)).unwrap(), vec![held]);
    }

    #[test]
    fn unknown_schema_version_is_rejected() {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", 99).unwrap();
        assert!(matches!(
            SqliteRepository::from_connection(conn, Path::new(":memory:")),
            Err(StorageError::UnsupportedSchema { found: 99, .. })
        ));
    }

    #[test]
    fn tree_survives_reopening_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");

        let mut tree = FolderTree::default();
        let job = tree.create(None, "job").unwrap();
        let client = tree.create(Some(job), "client 1").unwrap();
        let mut repository = SqliteRepository::create(&path, &password("secret")).unwrap();
        for id in [job, client] {
            repository.save_folder(tree.get(id).unwrap()).unwrap();
        }
        drop(repository);

        let repository = SqliteRepository::open(&path, &password("secret")).unwrap();
        let loaded = FolderTree::from_folders(repository.load_folders().unwrap()).unwrap();
        assert_eq!(loaded.get(job), tree.get(job));
        assert_eq!(loaded.get(client), tree.get(client));
        assert_eq!(loaded.children(Some(job)).count(), 1);
    }

    #[test]
    fn file_contains_no_readable_text() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        let mut repository = SqliteRepository::create(&path, &password("secret")).unwrap();
        repository
            .save_folder(&folder(None, "visible-name"))
            .unwrap();
        repository.save_entry(&entry(None, "visible-text")).unwrap();
        drop(repository);

        let bytes = std::fs::read(&path).unwrap();
        assert!(!bytes.is_empty());
        for text in ["SQLite format 3", "visible-name", "visible-text", "secret"] {
            let found = bytes
                .windows(text.len())
                .any(|part| part == text.as_bytes());
            assert!(!found, "{text} is readable");
        }
    }

    #[test]
    fn wrong_password_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        drop(SqliteRepository::create(&path, &password("secret")).unwrap());
        assert!(matches!(
            SqliteRepository::open(&path, &password("wrong")),
            Err(StorageError::WrongPassword { .. })
        ));
        assert!(SqliteRepository::open(&path, &password("secret")).is_ok());
    }

    #[test]
    fn changed_password_replaces_the_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        // Quote verifies that the password is escaped in the PRAGMA.
        let (old, new) = (password("old"), password("it's new"));
        let a = folder(None, "a");
        let mut repository = SqliteRepository::create(&path, &old).unwrap();
        repository.save_folder(&a).unwrap();
        repository.change_password(&new).unwrap();
        drop(repository);

        assert!(matches!(
            SqliteRepository::open(&path, &old),
            Err(StorageError::WrongPassword { .. })
        ));
        let repository = SqliteRepository::open(&path, &new).unwrap();
        assert_eq!(repository.load_folders().unwrap(), vec![a]);
    }

    #[test]
    fn create_keeps_existing_file_and_open_needs_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        let secret = password("secret");
        assert!(matches!(
            SqliteRepository::open(&path, &secret),
            Err(StorageError::Open { .. })
        ));
        assert!(!path.exists());
        drop(SqliteRepository::create(&path, &secret).unwrap());
        assert!(matches!(
            SqliteRepository::create(&path, &secret),
            Err(StorageError::CreateFile { .. })
        ));
        assert!(SqliteRepository::open(&path, &secret).is_ok());
    }
}
