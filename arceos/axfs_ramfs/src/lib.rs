//! RAM filesystem used by [ArceOS](https://github.com/arceos-org/arceos).
//!
//! The implementation is based on [`axfs_vfs`].

#![cfg_attr(not(test), no_std)]

extern crate alloc;

mod dir;
mod file;

#[cfg(test)]
mod tests;

pub use self::dir::DirNode;
pub use self::file::FileNode;

use alloc::sync::Arc;
use axfs_vfs::{VfsNodeRef, VfsOps, VfsResult, VfsError};
use spin::once::Once;

/// A RAM filesystem that implements [`axfs_vfs::VfsOps`].
pub struct RamFileSystem {
    parent: Once<VfsNodeRef>,
    root: Arc<DirNode>,
}

impl RamFileSystem {
    /// Create a new instance.
    pub fn new() -> Self {
        Self {
            parent: Once::new(),
            root: DirNode::new(None),
        }
    }

    /// Returns the root directory node in [`Arc<DirNode>`](DirNode).
    pub fn root_dir_node(&self) -> Arc<DirNode> {
        self.root.clone()
    }
}

impl VfsOps for RamFileSystem {
    fn mount(&self, _path: &str, mount_point: VfsNodeRef) -> VfsResult {
        if let Some(parent) = mount_point.parent() {
            self.root.set_parent(Some(self.parent.call_once(|| parent)));
        } else {
            self.root.set_parent(None);
        }
        Ok(())
    }

    fn root_dir(&self) -> VfsNodeRef {
        self.root.clone()
    }

    fn rename(&self, src_path: &str, dst_path: &str) -> VfsResult {
        // 只支持同一目录下改名（不移动）
        fn split_parent_name(path: &str) -> (&str, &str) {
            let trimmed = path.trim_start_matches('/');
            if let Some(pos) = trimmed.rfind('/') {
                (&trimmed[..pos], &trimmed[pos + 1..])
            } else {
                ("", trimmed)
            }
        }

        let (src_parent, src_name) = split_parent_name(src_path);
        let (dst_parent, dst_name) = split_parent_name(dst_path);

        if src_name.is_empty() || dst_name.is_empty() {
            return Err(VfsError::InvalidInput);
        }
        if dst_parent != src_parent {
            // 不支持跨目录
            return Err(VfsError::Unsupported);
        }

        // 获取父目录节点
        let dir_ref = if src_parent.is_empty() {
            self.root.clone() as VfsNodeRef
        } else {
            self.root.lookup(src_parent)?
        };

        // 必须是目录
        let dir_node = dir_ref
            .as_any()
            .downcast_ref::<self::dir::DirNode>()
            .ok_or(VfsError::NotADirectory)?;

        // 在该目录的 children 中改名
        let mut children = dir_node.children.write();
        if !children.contains_key(src_name) {
            return Err(VfsError::NotFound);
        }
        if children.contains_key(dst_name) {
            return Err(VfsError::AlreadyExists);
        }
        let node = children.remove(src_name).unwrap();
        children.insert(dst_name.into(), node);
        Ok(())
    }
}

impl Default for RamFileSystem {
    fn default() -> Self {
        Self::new()
    }
}
