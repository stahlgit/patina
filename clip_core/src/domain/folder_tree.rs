use std::collections::{HashMap, HashSet};

use uuid::Uuid;

use super::{Folder, TreeError, time::now};

/// FolderTree for Folder representation
///
/// Holds only live folders, never tombstones.
#[derive(Debug, Default)]
pub struct FolderTree {
    folders: HashMap<Uuid, Folder>,
    /// Child folder ids by parent, `None` is root.
    children: HashMap<Option<Uuid>, Vec<Uuid>>,
}

impl FolderTree {
    /// Builds the tree from stored folders, given in any order.
    ///
    /// Tombstones are skipped. Fails with [`TreeError::BuildMissingParent`] when
    /// a parent is missing or deleted, and with [`TreeError::BuildCycle`] when
    /// folders form a cycle.
    pub fn from_folders(folders: Vec<Folder>) -> Result<Self, TreeError> {
        let mut tree = Self::default();
        for folder in folders.into_iter().filter(|folder| !folder.deleted) {
            tree.folders.insert(folder.id, folder);
        }

        let mut ordered: Vec<&Folder> = tree.folders.values().collect();
        // Id breaks ties, so that equal positions still give a stable order.
        ordered.sort_by_key(|folder| (folder.position, folder.id));
        for folder in ordered {
            if let Some(parent_id) = folder.parent_id
                && !tree.folders.contains_key(&parent_id)
            {
                return Err(TreeError::BuildMissingParent {
                    id: folder.id,
                    parent_id,
                });
            }
            tree.children
                .entry(folder.parent_id)
                .or_default()
                .push(folder.id);
        }

        // Every parent exists, so only a cycle can make a folder unreachable.
        let mut reachable = HashSet::new();
        let mut pending: Vec<&Folder> = tree.children(None).collect();
        while let Some(folder) = pending.pop() {
            reachable.insert(folder.id);
            pending.extend(tree.children(Some(folder.id)));
        }
        if let Some(&id) = tree.folders.keys().find(|id| !reachable.contains(id)) {
            return Err(TreeError::BuildCycle { id });
        }
        Ok(tree)
    }

    /// Returns folder `id`, or `None` when it does not exist.
    pub fn get(&self, id: Uuid) -> Option<&Folder> {
        self.folders.get(&id)
    }

    /// Returns direct children of `parent` in their manual order.
    ///
    /// Unknown parent yields no children.
    pub fn children(&self, parent: Option<Uuid>) -> impl Iterator<Item = &Folder> {
        self.children
            .get(&parent)
            .into_iter()
            .flatten()
            .filter_map(|id| self.folders.get(id))
    }

    /// Creates a folder under `parent` and returns its id.
    pub fn create(&mut self, parent: Option<Uuid>, name: &str) -> Result<Uuid, TreeError> {
        if let Some(parent_id) = parent
            && !self.folders.contains_key(&parent_id)
        {
            return Err(TreeError::CreateMissingParent { parent_id });
        }

        let id = Uuid::new_v4();
        let folder = Folder {
            id,
            parent_id: parent,
            name: name.to_owned(),
            position: self.next_position(parent),
            updated_at: now(),
            deleted: false,
        };
        self.folders.insert(id, folder);
        self.children.entry(parent).or_default().push(id);
        Ok(id)
    }

    /// Moves folder `id` under `new_parent`, placing it after its new siblings.
    ///
    /// Moving a folder to its current parent changes nothing.
    pub fn move_to(&mut self, id: Uuid, new_parent: Option<Uuid>) -> Result<(), TreeError> {
        let missing = TreeError::MoveMissingFolder { id };
        let old_parent = self.folders.get(&id).ok_or(missing)?.parent_id;
        if let Some(target_id) = new_parent {
            if !self.folders.contains_key(&target_id) {
                return Err(TreeError::MoveMissingTarget { id, target_id });
            }
            if self.is_self_or_descendant(target_id, id) {
                return Err(TreeError::MoveCycle { id, target_id });
            }
        }
        if old_parent == new_parent {
            return Ok(());
        }

        let position = self.next_position(new_parent);
        self.detach(id, old_parent);
        self.children.entry(new_parent).or_default().push(id);
        let folder = self.folders.get_mut(&id).ok_or(missing)?;
        folder.parent_id = new_parent;
        folder.position = position;
        folder.updated_at = now();
        Ok(())
    }

    /// Renames folder `id`.
    pub fn rename(&mut self, id: Uuid, name: &str) -> Result<(), TreeError> {
        let folder = self
            .folders
            .get_mut(&id)
            .ok_or(TreeError::RenameMissingFolder { id })?;
        folder.name = name.to_owned();
        folder.updated_at = now();
        Ok(())
    }

    /// Deletes folder `id` together with all its descendants.
    ///
    /// Returns tombstones of all deleted folders, so the caller can store them
    /// and also handle the entries they held.
    ///
    /// NOTE: Deletion is cascading and happens without confirmation. GUI must
    /// warn the user before calling this.
    pub fn delete(&mut self, id: Uuid) -> Result<Vec<Folder>, TreeError> {
        let parent = self
            .folders
            .get(&id)
            .ok_or(TreeError::DeleteMissingFolder { id })?
            .parent_id;
        self.detach(id, parent);

        let deleted_at = now();
        let mut tombstones = Vec::new();
        let mut pending = vec![id];
        while let Some(current) = pending.pop() {
            pending.extend(self.children.remove(&Some(current)).unwrap_or_default());
            if let Some(mut folder) = self.folders.remove(&current) {
                folder.deleted = true;
                folder.updated_at = deleted_at;
                tombstones.push(folder);
            }
        }
        Ok(tombstones)
    }

    /// Returns whether `id` is `ancestor` itself or lies anywhere below it.
    fn is_self_or_descendant(&self, id: Uuid, ancestor: Uuid) -> bool {
        let mut current = Some(id);
        while let Some(folder_id) = current {
            if folder_id == ancestor {
                return true;
            }
            current = self.folders.get(&folder_id).and_then(|f| f.parent_id);
        }
        false
    }

    /// Returns the position following the last child of `parent`.
    fn next_position(&self, parent: Option<Uuid>) -> i64 {
        self.children(parent)
            .map(|folder| folder.position + 1)
            .max()
            .unwrap_or(0)
    }

    /// Removes `id` from the child list of `parent`.
    fn detach(&mut self, id: Uuid, parent: Option<Uuid>) {
        if let Some(siblings) = self.children.get_mut(&parent) {
            siblings.retain(|&sibling| sibling != id);
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Utc};

    use super::*;

    /// Returns a stored folder that was last updated at the Unix epoch.
    fn stored(parent_id: Option<Uuid>, name: &str, position: i64) -> Folder {
        Folder {
            id: Uuid::new_v4(),
            parent_id,
            name: name.to_owned(),
            position,
            updated_at: DateTime::<Utc>::UNIX_EPOCH,
            deleted: false,
        }
    }

    #[test]
    fn move_into_own_child_is_rejected() {
        let mut tree = FolderTree::default();
        let a = tree.create(None, "a").unwrap();
        let b = tree.create(Some(a), "b").unwrap();
        assert_eq!(
            tree.move_to(a, Some(b)),
            Err(TreeError::MoveCycle {
                id: a,
                target_id: b
            })
        );
    }

    #[test]
    fn move_into_itself_is_rejected() {
        let mut tree = FolderTree::default();
        let a = tree.create(None, "a").unwrap();
        assert_eq!(
            tree.move_to(a, Some(a)),
            Err(TreeError::MoveCycle {
                id: a,
                target_id: a
            })
        );
    }

    #[test]
    fn create_appends_after_siblings() {
        let mut tree = FolderTree::default();
        let a = tree.create(None, "a").unwrap();
        let b = tree.create(None, "b").unwrap();
        assert_eq!(tree.children[&None], vec![a, b]);
        assert_eq!(tree.folders[&a].position, 0);
        assert_eq!(tree.folders[&b].position, 1);
    }

    #[test]
    fn move_updates_both_parents() {
        let mut tree = FolderTree::default();
        let a = tree.create(None, "a").unwrap();
        let b = tree.create(None, "b").unwrap();
        let c = tree.create(Some(a), "c").unwrap();

        tree.move_to(b, Some(a)).unwrap();

        assert_eq!(tree.children[&None], vec![a]);
        assert_eq!(tree.children[&Some(a)], vec![c, b]);
        assert_eq!(tree.folders[&b].parent_id, Some(a));
        assert_eq!(tree.folders[&b].position, 1);
    }

    #[test]
    fn move_to_current_parent_keeps_order() {
        let mut tree = FolderTree::default();
        let a = tree.create(None, "a").unwrap();
        let b = tree.create(None, "b").unwrap();
        tree.move_to(a, None).unwrap();
        assert_eq!(tree.children[&None], vec![a, b]);
        assert_eq!(tree.folders[&a].position, 0);
    }

    #[test]
    fn rename_changes_name() {
        let mut tree = FolderTree::default();
        let a = tree.create(None, "a").unwrap();
        tree.rename(a, "b").unwrap();
        assert_eq!(tree.folders[&a].name, "b");
    }

    #[test]
    fn delete_removes_all_descendants_only() {
        let mut tree = FolderTree::default();
        let a = tree.create(None, "a").unwrap();
        let b = tree.create(Some(a), "b").unwrap();
        let c = tree.create(Some(b), "c").unwrap();
        let other = tree.create(None, "other").unwrap();

        let tombstones = tree.delete(a).unwrap();

        assert!(tombstones.iter().all(|folder| folder.deleted));
        let mut deleted: Vec<Uuid> = tombstones.iter().map(|folder| folder.id).collect();
        deleted.sort();
        let mut expected = vec![a, b, c];
        expected.sort();
        assert_eq!(deleted, expected);
        assert_eq!(tree.folders.keys().collect::<Vec<_>>(), vec![&other]);
        assert_eq!(tree.children, HashMap::from([(None, vec![other])]));
    }

    #[test]
    fn unknown_folder_is_not_found() {
        let mut tree = FolderTree::default();
        let a = tree.create(None, "a").unwrap();
        let missing = Uuid::new_v4();
        assert_eq!(
            tree.create(Some(missing), "x"),
            Err(TreeError::CreateMissingParent { parent_id: missing })
        );
        assert_eq!(
            tree.move_to(missing, None),
            Err(TreeError::MoveMissingFolder { id: missing })
        );
        assert_eq!(
            tree.move_to(a, Some(missing)),
            Err(TreeError::MoveMissingTarget {
                id: a,
                target_id: missing
            })
        );
        assert_eq!(
            tree.rename(missing, "x"),
            Err(TreeError::RenameMissingFolder { id: missing })
        );
        assert_eq!(
            tree.delete(missing),
            Err(TreeError::DeleteMissingFolder { id: missing })
        );
    }

    #[test]
    fn get_folder() {
        let mut tree = FolderTree::default();
        let a = tree.create(None, "a").unwrap();
        assert_eq!(tree.get(a).unwrap().name, "a");
        assert_eq!(tree.get(Uuid::new_v4()), None);
    }

    #[test]
    fn changes_refresh_updated_at() {
        let a = stored(None, "a", 0);
        let b = stored(None, "b", 1);
        let (a_id, b_id) = (a.id, b.id);
        let epoch = a.updated_at;
        let mut tree = FolderTree::from_folders(vec![a, b]).unwrap();

        tree.rename(a_id, "renamed").unwrap();
        assert!(tree.get(a_id).unwrap().updated_at > epoch);
        assert_eq!(tree.get(b_id).unwrap().updated_at, epoch);

        tree.move_to(b_id, Some(a_id)).unwrap();
        assert!(tree.get(b_id).unwrap().updated_at > epoch);
    }

    #[test]
    fn delete_refreshes_updated_at() {
        let a = stored(None, "a", 0);
        let (id, epoch) = (a.id, a.updated_at);
        let mut tree = FolderTree::from_folders(vec![a]).unwrap();
        assert!(tree.delete(id).unwrap()[0].updated_at > epoch);
    }

    #[test]
    fn from_folders_restores_tree_in_position_order() {
        let root = stored(None, "root", 0);
        let first = stored(Some(root.id), "first", 0);
        let second = stored(Some(root.id), "second", 5);
        let root_id = root.id;

        let tree =
            FolderTree::from_folders(vec![second.clone(), first.clone(), root.clone()]).unwrap();

        assert_eq!(tree.children(None).collect::<Vec<_>>(), vec![&root]);
        assert_eq!(
            tree.children(Some(root_id)).collect::<Vec<_>>(),
            vec![&first, &second]
        );
    }

    #[test]
    fn from_folders_skips_tombstones() {
        let mut a = stored(None, "a", 0);
        a.deleted = true;
        let id = a.id;
        let tree = FolderTree::from_folders(vec![a]).unwrap();
        assert_eq!(tree.get(id), None);
        assert_eq!(tree.children(None).count(), 0);
    }

    #[test]
    fn from_folders_rejects_missing_or_deleted_parent() {
        let missing = Uuid::new_v4();
        let orphan = stored(Some(missing), "orphan", 0);
        let id = orphan.id;
        assert_eq!(
            FolderTree::from_folders(vec![orphan]).unwrap_err(),
            TreeError::BuildMissingParent {
                id,
                parent_id: missing
            }
        );

        let mut parent = stored(None, "parent", 0);
        parent.deleted = true;
        let child = stored(Some(parent.id), "child", 0);
        let (id, parent_id) = (child.id, parent.id);
        assert_eq!(
            FolderTree::from_folders(vec![parent, child]).unwrap_err(),
            TreeError::BuildMissingParent { id, parent_id }
        );
    }

    #[test]
    fn from_folders_rejects_cycle() {
        let root = stored(None, "root", 0);
        let mut a = stored(None, "a", 0);
        let b = stored(Some(a.id), "b", 0);
        a.parent_id = Some(b.id);
        let cycle = [a.id, b.id];
        assert!(matches!(
            FolderTree::from_folders(vec![root, a, b]),
            Err(TreeError::BuildCycle { id }) if cycle.contains(&id)
        ));
    }
}
