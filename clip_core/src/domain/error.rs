/// Errors returned by [`FolderTree`](super::FolderTree) operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TreeError {
    #[error("folder not found")]
    NotFound,
    #[error("folders would form a cycle")]
    Cycle,
}

/// Reasons why a value is not a valid [`MasterPassword`](super::MasterPassword).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PasswordError {
    #[error("password must not be empty")]
    Empty,
}
