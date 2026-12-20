use uuid::Uuid;

use super::Payload;

/// Single saved clipboard item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: Uuid,
    /// Folder holding the entry, `None` is root.
    pub folder_id: Option<Uuid>,
    pub payload: Payload,
}
