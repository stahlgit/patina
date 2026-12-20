use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Named container for entries and other folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: Uuid,
    /// Parent folder, `None` is root.
    pub parent_id: Option<Uuid>,
    pub name: String,
    /// Manual order among siblings.
    pub position: i64,
    pub updated_at: DateTime<Utc>,
    /// Tombstone, kept so that sync can propagate the deletion.
    pub deleted: bool,
}
