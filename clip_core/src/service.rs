//! Use cases shared by all front ends.

use uuid::Uuid;

use crate::{
    domain::{Entry, FolderTree, Payload, TreeError, time::now},
    repository::{Repository, RepositoryError},
};

/// Failure of a [`ClipService`] use case.
#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error(transparent)]
    Tree(#[from] TreeError),
    #[error(transparent)]
    Repository(#[from] RepositoryError),
    #[error("cannot add entry: folder {folder_id} does not exist")]
    AddEntryMissingFolder { folder_id: Uuid },
}

/// Folder tree in memory kept in step with its [`Repository`].
pub struct ClipService<R> {
    repository: R,
    tree: FolderTree,
}

impl<R: Repository> ClipService<R> {
    /// Loads the folder tree from `repository`.
    pub fn load(repository: R) -> Result<Self, ServiceError> {
        let tree = FolderTree::from_folders(repository.load_folders()?)?;
        Ok(Self { repository, tree })
    }

    pub fn tree(&self) -> &FolderTree {
        &self.tree
    }

    /// Creates and stores a folder under `parent`, `None` is root.
    pub fn create_folder(
        &mut self,
        parent: Option<Uuid>,
        name: &str,
    ) -> Result<Uuid, ServiceError> {
        let id = self.tree.create(parent, name)?;
        if let Some(folder) = self.tree.get(id)
            && let Err(error) = self.repository.save_folder(folder)
        {
            // Memory must not hold a folder that was never stored.
            self.tree.delete(id)?;
            return Err(error.into());
        }
        Ok(id)
    }

    /// Returns entries directly in `folder_id` in creation order, `None` is root.
    pub fn entries_in(&self, folder_id: Option<Uuid>) -> Result<Vec<Entry>, ServiceError> {
        Ok(self.repository.entries_in(folder_id)?)
    }

    /// Stores a new entry in `folder_id`, `None` is root.
    pub fn add_entry(
        &mut self,
        folder_id: Option<Uuid>,
        label: Option<String>,
        payload: Payload,
    ) -> Result<Uuid, ServiceError> {
        if let Some(folder_id) = folder_id
            && self.tree.get(folder_id).is_none()
        {
            return Err(ServiceError::AddEntryMissingFolder { folder_id });
        }
        let entry = Entry {
            id: Uuid::new_v4(),
            label,
            folder_id,
            payload,
            updated_at: now(),
            deleted: false,
        };
        self.repository.save_entry(&entry)?;
        Ok(entry.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::Folder, repository::SqliteRepository};

    fn service() -> ClipService<SqliteRepository> {
        ClipService::load(SqliteRepository::open_in_memory().unwrap()).unwrap()
    }

    #[test]
    fn created_folder_and_entry_are_stored() {
        let mut service = service();
        let job = service.create_folder(None, "job").unwrap();
        let payload = Payload::Text("text".to_owned());
        let id = service
            .add_entry(Some(job), Some("label".to_owned()), payload.clone())
            .unwrap();

        let reloaded = ClipService::load(service.repository).unwrap();
        assert_eq!(reloaded.tree().get(job).unwrap().name, "job");
        let entries = reloaded.entries_in(Some(job)).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, id);
        assert_eq!(entries[0].label.as_deref(), Some("label"));
        assert_eq!(entries[0].payload, payload);
    }

    #[test]
    fn entry_in_unknown_folder_is_rejected() {
        let missing = Uuid::new_v4();
        assert!(matches!(
            service().add_entry(Some(missing), None, Payload::Text(String::new())),
            Err(ServiceError::AddEntryMissingFolder { folder_id }) if folder_id == missing
        ));
    }

    /// Empty repository that fails every write.
    struct ReadOnly;

    impl Repository for ReadOnly {
        fn load_folders(&self) -> Result<Vec<Folder>, RepositoryError> {
            Ok(Vec::new())
        }

        fn save_folder(&mut self, folder: &Folder) -> Result<(), RepositoryError> {
            Err(RepositoryError::SaveFolder {
                id: folder.id,
                source: rusqlite::Error::InvalidQuery,
            })
        }

        fn delete_folders(&mut self, _: &[Folder]) -> Result<(), RepositoryError> {
            unreachable!()
        }

        fn entries_in(&self, _: Option<Uuid>) -> Result<Vec<Entry>, RepositoryError> {
            unreachable!()
        }

        fn save_entry(&mut self, _: &Entry) -> Result<(), RepositoryError> {
            unreachable!()
        }
    }

    #[test]
    fn folder_that_was_not_stored_is_not_kept_in_memory() {
        let mut service = ClipService::load(ReadOnly).unwrap();
        assert!(service.create_folder(None, "a").is_err());
        assert_eq!(service.tree().children(None).count(), 0);
    }
}
