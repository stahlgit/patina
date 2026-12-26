use uuid::Uuid;

/// Errors returned by [`FolderTree`](super::FolderTree) operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TreeError {
    #[error("cannot build folder tree: folder {id} has missing or deleted parent {parent_id}")]
    BuildMissingParent { id: Uuid, parent_id: Uuid },
    #[error("cannot build folder tree: folder {id} is not reachable from root because of a cycle")]
    BuildCycle { id: Uuid },
    #[error("cannot create folder: parent folder {parent_id} does not exist")]
    CreateMissingParent { parent_id: Uuid },
    #[error("cannot move folder {id}: it does not exist")]
    MoveMissingFolder { id: Uuid },
    #[error("cannot move folder {id}: target folder {target_id} does not exist")]
    MoveMissingTarget { id: Uuid, target_id: Uuid },
    #[error(
        "cannot move folder {id}: target folder {target_id} is the folder itself or lies in it"
    )]
    MoveCycle { id: Uuid, target_id: Uuid },
    #[error("cannot rename folder {id}: it does not exist")]
    RenameMissingFolder { id: Uuid },
    #[error("cannot delete folder {id}: it does not exist")]
    DeleteMissingFolder { id: Uuid },
}

/// Reasons why a value is not a valid [`MasterPassword`](super::MasterPassword).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PasswordError {
    #[error("cannot use master password: it is empty")]
    Empty,
    #[error("cannot use master password: it contains a NUL character")]
    ContainsNul,
}
