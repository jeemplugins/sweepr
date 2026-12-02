// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

use crate::fsutil::FileEntry;
use crate::{CancelToken, CoreError, Result};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::path::Path;
use walkdir::{DirEntry, WalkDir};

pub(crate) fn is_hidden(e: &DirEntry) -> bool {
    e.depth() > 0 && e.file_name().to_string_lossy().starts_with('.')
}

/// The `limit` biggest files of at least `min_bytes` under `root`, largest first.
/// Stays on one filesystem (so `/proc`, network mounts etc. are skipped).
pub fn find_large(
    root: &Path,
    min_bytes: u64,
    limit: usize,
    include_hidden: bool,
    cancel: &CancelToken,
) -> Result<Vec<FileEntry>> {
    if !root.is_dir() {
        return Err(CoreError::Invalid(format!(
            "{} is not a folder",
            root.display()
        )));
    }
    if limit == 0 {
        return Ok(Vec::new());
    }
    let mut heap: BinaryHeap<Reverse<(u64, std::path::PathBuf)>> =
        BinaryHeap::with_capacity(limit + 1);
    let walker = WalkDir::new(root)
        .follow_links(false)
        .same_file_system(true)
        .into_iter()
        .filter_entry(|e| include_hidden || !is_hidden(e));
    for entry in walker {
        cancel.check()?;
        let Ok(entry) = entry else { continue };
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        let len = meta.len();
        if len < min_bytes {
            continue;
        }
        if heap.len() < limit {
            heap.push(Reverse((len, entry.into_path())));
        } else if heap.peek().is_some_and(|Reverse((min, _))| len > *min) {
            heap.pop();
            heap.push(Reverse((len, entry.into_path())));
        }
    }
    let mut out: Vec<FileEntry> = heap
        .into_iter()
        .filter_map(|Reverse((_, p))| {
            std::fs::symlink_metadata(&p)
                .ok()
                .map(|m| FileEntry::from_meta(p, &m))
        })
        .collect();
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn returns_top_n_sorted_and_respects_threshold() {
        let d = tempfile::tempdir().unwrap();
        for (n, sz) in [("a", 10), ("b", 300), ("c", 200), ("d", 100), ("e", 5)] {
            fs::write(d.path().join(n), vec![0u8; sz]).unwrap();
        }
        let r = find_large(d.path(), 50, 2, true, &CancelToken::new()).unwrap();
        let sizes: Vec<u64> = r.iter().map(|e| e.bytes).collect();
        assert_eq!(sizes, vec![300, 200]);
        let r = find_large(d.path(), 50, 10, true, &CancelToken::new()).unwrap();
        assert_eq!(r.len(), 3);
    }

    #[test]
    fn hidden_folders_skipped_unless_asked() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir(d.path().join(".git")).unwrap();
        fs::write(d.path().join(".git/pack"), vec![0u8; 100]).unwrap();
        assert!(
            find_large(d.path(), 1, 10, false, &CancelToken::new())
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            find_large(d.path(), 1, 10, true, &CancelToken::new())
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn rejects_non_folder() {
        let d = tempfile::tempdir().unwrap();
        assert!(find_large(&d.path().join("missing"), 1, 10, true, &CancelToken::new()).is_err());
    }
}
