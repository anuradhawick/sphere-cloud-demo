//! Shared replace/toggle/clear behavior, independent of either renderer.

use std::collections::HashSet;

#[derive(Default)]
pub struct Selection {
    ids: HashSet<u32>,
    revision: u64,
}
impl Selection {
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn contains(&self, id: u32) -> bool {
        self.ids.contains(&id)
    }
    pub fn ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.ids.iter().copied()
    }
    // Only changed flags are uploaded. A Ctrl-click of empty space is a no-op.
    pub fn apply(&mut self, id: Option<u32>, additive: bool) -> Vec<(u32, u32)> {
        let mut changes = Vec::new();
        if additive {
            if let Some(id) = id {
                if self.ids.remove(&id) {
                    changes.push((id, 0));
                } else {
                    self.ids.insert(id);
                    changes.push((id, 1));
                }
            }
        } else if !(self.ids.len() == 1 && id.is_some_and(|id| self.ids.contains(&id))) {
            for old in self.ids.drain() {
                changes.push((old, 0));
            }
            if let Some(id) = id {
                self.ids.insert(id);
                changes.push((id, 1));
            }
        }
        if !changes.is_empty() {
            self.revision += 1;
        }
        changes
    }
}
