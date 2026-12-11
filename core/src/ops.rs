// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

//! Deleting user-chosen files (from Large Files / Duplicates), scoped to the scanned root.

use crate::fsutil::CleanReport;
use crate::safety::Scope;
use crate::{CancelToken, CoreError, Result};
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DeleteMode {
    /// Recycle Bin / Trash. Recoverable. Desktop only.
    Trash,
    Permanent,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DupeSelection {
    pub all: Vec<PathBuf>,
    pub delete: Vec<PathBuf>,
}

fn remove(p: &Path, mode: DeleteMode) -> std::io::Result<()> {
    match mode {
        DeleteMode::Permanent => std::fs::remove_file(p),
        DeleteMode::Trash => {
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            {
                trash::delete(p).map_err(|e| std::io::Error::other(e.to_string()))
            }
            #[cfg(any(target_os = "android", target_os = "ios"))]
            {
                Err(std::io::Error::new(
                    std::io::ErrorKind::Unsupported,
                    "no trash on mobile",
                ))
            }
        }
    }
}

/// Deletes `paths`, each of which must be a file strictly inside `root`.
/// Cancel stops between files and returns what was done with `stopped` set.
pub fn delete_paths(
    root: &Path,
    paths: &[PathBuf],
    mode: DeleteMode,
    cancel: &CancelToken,
) -> Result<CleanReport> {
    let scope = Scope::new(root, false)?;
    let mut r = CleanReport::default();
    for p in paths {
        if cancel.is_cancelled() {
            r.stopped = true;
            break;
        }
        delete_one(&scope, p, mode, &mut r);
    }
    Ok(r)
}

fn delete_one(scope: &Scope, p: &Path, mode: DeleteMode, r: &mut CleanReport) {
    match scope.check(p) {
        Ok(resolved) => {
            let len = std::fs::symlink_metadata(&resolved)
                .map(|m| m.len())
                .unwrap_or(0);
            match remove(&resolved, mode) {
                Ok(()) => r.record_ok(len),
                Err(e) => r.record_failure(format!("{}: {e}", p.display())),
            }
        }
        Err(e) => r.record_failure(e.to_string()),
    }
}

/// Every selection must keep at least one file of its group and only delete group members.
pub fn validate_dupe_selections(sel: &[DupeSelection]) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for (i, s) in sel.iter().enumerate() {
        let all: HashSet<&PathBuf> = s.all.iter().collect();
        let del: HashSet<&PathBuf> = s.delete.iter().collect();
        if !del.is_subset(&all) {
            return Err(CoreError::Invalid(format!(
                "group {}: selection includes a file outside the group",
                i + 1
            )));
        }
        if del.len() >= all.len() {
            return Err(CoreError::Refused(format!(
                "group {}: at least one copy must be kept",
                i + 1
            )));
        }
        out.extend(del.into_iter().cloned());
    }
    Ok(out)
}

/// Deletes the selected copies, but only after re-checking each one against a
/// copy that is being kept: files can change between the scan and the click,
/// and a "duplicate" that no longer matches is not a duplicate any more.
pub fn delete_duplicates(
    root: &Path,
    sel: &[DupeSelection],
    mode: DeleteMode,
    cancel: &CancelToken,
) -> Result<CleanReport> {
    validate_dupe_selections(sel)?;
    let scope = Scope::new(root, false)?;
    let mut r = CleanReport::default();
    'groups: for s in sel {
        let del: HashSet<&PathBuf> = s.delete.iter().collect();
        // First kept copy that is still a readable regular file inside the scope.
        let keeper = s
            .all
            .iter()
            .filter(|p| !del.contains(p))
            .filter(|p| scope.check(p).is_ok())
            .find_map(|p| crate::dupes::full_hash(p, cancel).map(|h| (p, h)));
        let Some((keeper, keep_hash)) = keeper else {
            if cancel.is_cancelled() {
                r.stopped = true;
                break;
            }
            for p in &del {
                r.record_failure(format!(
                    "{}: kept, because no other copy of it could be found any more",
                    p.display()
                ));
            }
            continue;
        };
        for p in del {
            if cancel.is_cancelled() {
                r.stopped = true;
                break 'groups;
            }
            match crate::dupes::full_hash(p, cancel) {
                Some(h) if h == keep_hash => delete_one(&scope, p, mode, &mut r),
                _ if cancel.is_cancelled() => {
                    r.stopped = true;
                    break 'groups;
                }
                Some(_) => r.record_failure(format!(
                    "{}: kept, because it changed since the scan and no longer matches {}",
                    p.display(),
                    keeper.display()
                )),
                None => r.record_failure(format!(
                    "{}: kept, because it couldn't be read",
                    p.display()
                )),
            }
        }
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn permanent_delete_within_scope_only() {
        let outer = tempfile::tempdir().unwrap();
        let root = outer.path().join("root");
        fs::create_dir(&root).unwrap();
        let inside = root.join("big.bin");
        let outside = outer.path().join("keep.bin");
        fs::write(&inside, vec![1u8; 10]).unwrap();
        fs::write(&outside, b"k").unwrap();
        let r = delete_paths(
            &root,
            &[inside.clone(), outside.clone()],
            DeleteMode::Permanent,
            &CancelToken::new(),
        )
        .unwrap();
        assert_eq!((r.files_deleted, r.bytes_freed, r.failed), (1, 10, 1));
        assert!(!inside.exists() && outside.exists());
    }

    #[test]
    fn duplicate_that_changed_since_scan_is_kept() {
        let d = tempfile::tempdir().unwrap();
        let (a, b, c) = (d.path().join("a"), d.path().join("b"), d.path().join("c"));
        fs::write(&a, b"same").unwrap();
        fs::write(&b, b"same").unwrap();
        fs::write(&c, b"EDIT").unwrap(); // was "same" at scan time
        let sel = DupeSelection {
            all: vec![a.clone(), b.clone(), c.clone()],
            delete: vec![b.clone(), c.clone()],
        };
        let r = delete_duplicates(d.path(), &[sel], DeleteMode::Permanent, &CancelToken::new())
            .unwrap();
        assert_eq!((r.files_deleted, r.failed), (1, 1));
        assert!(a.exists() && !b.exists() && c.exists());
    }

    #[test]
    fn duplicate_kept_when_keeper_is_gone() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("a"), d.path().join("b"));
        fs::write(&b, b"only copy").unwrap(); // `a` was deleted after the scan
        let sel = DupeSelection {
            all: vec![a.clone(), b.clone()],
            delete: vec![b.clone()],
        };
        let r = delete_duplicates(d.path(), &[sel], DeleteMode::Permanent, &CancelToken::new())
            .unwrap();
        assert_eq!((r.files_deleted, r.failed), (0, 1));
        assert!(b.exists());
    }

    #[test]
    fn cancelled_delete_stops_before_touching_files() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        fs::write(&f, b"x").unwrap();
        let t = CancelToken::new();
        t.cancel();
        let r = delete_paths(
            d.path(),
            std::slice::from_ref(&f),
            DeleteMode::Permanent,
            &t,
        )
        .unwrap();
        assert!(r.stopped && f.exists());
    }

    #[test]
    fn dupe_selection_must_keep_one() {
        let a = PathBuf::from("/x/a");
        let b = PathBuf::from("/x/b");
        let ok = DupeSelection {
            all: vec![a.clone(), b.clone()],
            delete: vec![b.clone()],
        };
        let all_gone = DupeSelection {
            all: vec![a.clone(), b.clone()],
            delete: vec![a.clone(), b.clone()],
        };
        let foreign = DupeSelection {
            all: vec![a.clone(), b.clone()],
            delete: vec!["/etc/passwd".into()],
        };
        let dup_entries = DupeSelection {
            all: vec![a.clone(), b.clone()],
            delete: vec![b.clone(), b.clone()],
        };
        assert_eq!(validate_dupe_selections(&[ok]).unwrap(), vec![b.clone()]);
        assert!(validate_dupe_selections(&[all_gone]).is_err());
        assert!(validate_dupe_selections(&[foreign]).is_err());
        assert_eq!(validate_dupe_selections(&[dup_entries]).unwrap().len(), 1);
    }
}
