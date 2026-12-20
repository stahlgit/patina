use std::collections::HashMap;

use uuid::Uuid;

use super::{Folder, TreeError};

/// FolderTree for Folder representation
#[derive(Debug, Default)]
pub struct FolderTree {
    folders: HashMap<Uuid, Folder>,
    /// Child folder ids by parent, `None` is root.
    children: HashMap<Option<Uuid>, Vec<Uuid>>,
}

impl FolderTree {
    /// Creates a folder under `parent` and returns its id.
    pub fn create(&mut self, parent: Option<Uuid>, name: &str) -> Result<Uuid, TreeError> {
        todo!()
    }

    /// Moves folder `id` under `new_parent`.
    pub fn move_to(&mut self, id: Uuid, new_parent: Option<Uuid>) -> Result<(), TreeError> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_into_own_child_is_rejected() {
        let mut tree = FolderTree::default();
        let a = tree.create(None, "a").unwrap();
        let b = tree.create(Some(a), "b").unwrap();
        assert!(matches!(tree.move_to(a, Some(b)), Err(TreeError::Cycle)));
    }
}
