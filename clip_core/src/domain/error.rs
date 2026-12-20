/// Errors returned by [`FolderTree`](super::FolderTree) operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TreeError {
    #[error("folder not found")]
    NotFound,
    #[error("folders would form a cycle")]
    Cycle,
}
