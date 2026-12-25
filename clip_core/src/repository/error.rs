/// Errors returned by [`Repository`](super::Repository) operations.
#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    #[error("database error")]
    Sqlite(#[from] rusqlite::Error),
    #[error("unsupported database schema version {0}")]
    UnsupportedSchema(i64),
}
