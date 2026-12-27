// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

//! Duplicate finder: group by size → hash of the first 64 KiB → full BLAKE3.
//! Hard links to the same file are not reported (deleting them frees nothing).

use crate::fsutil::FileEntry;
use crate::{CancelToken, CoreError, Result};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const PARTIAL: u64 = 64 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DupeGroup {
    pub hash: String,
    pub bytes_each: u64,
    /// Space freed by keeping one copy.
    pub wasted: u64,
    pub files: Vec<FileEntry>,
}

fn hash_file(p: &Path, limit: Option<u64>, cancel: &CancelToken) -> Option<[u8; 32]> {
    let f = File::open(p).ok()?;
    let mut r: Box<dyn Read> = match limit {
        Some(n) => Box::new(f.take(n)),
        None => Box::new(f),
    };
    let mut h = blake3::Hasher::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        if cancel.is_cancelled() {
            return None;
        }
        match r.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                h.update(&buf[..n]);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
    Some(*h.finalize().as_bytes())
}

/// Full-content BLAKE3 of `p`, or `None` if it can't be read (or `cancel` fired).
pub(crate) fn full_hash(p: &Path, cancel: &CancelToken) -> Option<[u8; 32]> {
    hash_file(p, None, cancel)
}

/// Splits `paths` into sub-groups with equal hashes, dropping singletons.
fn regroup(
    paths: Vec<PathBuf>,
    limit: Option<u64>,
    cancel: &CancelToken,
) -> Vec<([u8; 32], Vec<PathBuf>)> {
    let hashed: Vec<(PathBuf, [u8; 32])> = paths
        .into_par_iter()
        .filter_map(|p| hash_file(&p, limit, cancel).map(|h| (p, h)))
        .collect();
    let mut m: HashMap<[u8; 32], Vec<PathBuf>> = HashMap::new();
    for (p, h) in hashed {
        m.entry(h).or_default().push(p);
    }
    m.into_iter().filter(|(_, v)| v.len() > 1).collect()
}

pub fn find_duplicates(
    root: &Path,
    min_bytes: u64,
    include_hidden: bool,
    cancel: &CancelToken,
) -> Result<Vec<DupeGroup>> {
    if !root.is_dir() {
        return Err(CoreError::Invalid(format!(
            "{} is not a folder",
            root.display()
        )));
    }
    let min_bytes = min_bytes.max(1); // empty files are all "identical"; ignore them
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    #[cfg_attr(not(unix), allow(unused_mut, unused_variables))]
    let mut seen_inodes: HashSet<(u64, u64)> = HashSet::new();

    let walker = WalkDir::new(root)
        .follow_links(false)
        .same_file_system(true)
        .into_iter()
        .filter_entry(|e| include_hidden || !crate::large::is_hidden(e));
    for entry in walker {
        cancel.check()?;
        let Ok(entry) = entry else { continue };
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if meta.len() < min_bytes {
            continue;
        }
        #[cfg(unix)]
        {
            use walkdir::os::unix::MetadataExt;
            if !seen_inodes.insert((meta.dev(), meta.ino())) {
                continue;
            }
        }
        by_size
            .entry(meta.len())
            .or_default()
            .push(entry.into_path());
    }

    let mut groups = Vec::new();
    for (size, paths) in by_size.into_iter().filter(|(_, v)| v.len() > 1) {
        cancel.check()?;
        for (h, partial_group) in regroup(paths, Some(PARTIAL), cancel) {
            let full = if size <= PARTIAL {
                vec![(h, partial_group)]
            } else {
                regroup(partial_group, None, cancel)
            };
            for (h, mut files) in full {
                files.sort();
                let entries: Vec<FileEntry> = files
                    .into_iter()
                    .filter_map(|p| {
                        std::fs::symlink_metadata(&p)
                            .ok()
                            .map(|m| FileEntry::from_meta(p, &m))
                    })
                    .collect();
                if entries.len() > 1 {
                    groups.push(DupeGroup {
                        hash: blake3::Hash::from(h).to_hex().to_string(),
                        bytes_each: size,
                        wasted: size * (entries.len() as u64 - 1),
                        files: entries,
                    });
                }
            }
        }
    }
    cancel.check()?;
    groups.sort_by(|a, b| b.wasted.cmp(&a.wasted).then_with(|| a.hash.cmp(&b.hash)));
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_identical_content_not_same_size() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir(d.path().join("sub")).unwrap();
        fs::write(d.path().join("a"), b"hello world").unwrap();
        fs::write(d.path().join("sub/b"), b"hello world").unwrap();
        fs::write(d.path().join("c"), b"hello WORLD").unwrap(); // same size, different
        fs::write(d.path().join("e1"), b"").unwrap();
        fs::write(d.path().join("e2"), b"").unwrap();
        let g = find_duplicates(d.path(), 0, true, &CancelToken::new()).unwrap();
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].files.len(), 2);
        assert_eq!(g[0].wasted, 11);
    }

    #[test]
    fn large_files_differing_after_partial_window() {
        let d = tempfile::tempdir().unwrap();
        let mut a = vec![7u8; (PARTIAL as usize) * 2];
        let b = a.clone();
        fs::write(d.path().join("a"), &a).unwrap();
        fs::write(d.path().join("b"), &b).unwrap();
        *a.last_mut().unwrap() = 8;
        fs::write(d.path().join("c"), &a).unwrap();
        let g = find_duplicates(d.path(), 1, true, &CancelToken::new()).unwrap();
        assert_eq!(g.len(), 1);
        let names: Vec<_> = g[0]
            .files
            .iter()
            .map(|f| f.path.file_name().unwrap().to_owned())
            .collect();
        assert_eq!(names, vec!["a", "b"]);
    }

    #[cfg(unix)]
    #[test]
    fn hard_links_are_not_duplicates() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a"), b"same").unwrap();
        fs::hard_link(d.path().join("a"), d.path().join("b")).unwrap();
        assert!(
            find_duplicates(d.path(), 1, true, &CancelToken::new())
                .unwrap()
                .is_empty()
        );
    }
}
