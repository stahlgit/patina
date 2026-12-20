use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::Payload;

/// Single saved clipboard item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: Uuid,

    /// Optional name given by user
    pub label: Option<String>,

    /// Folder holding the entry, `None` is root.
    pub folder_id: Option<Uuid>,

    pub payload: Payload,

    pub updated_at: DateTime<Utc>,

    /// Tombstone, kept so that sync can propagate the deletion.
    pub deleted: bool,
}
