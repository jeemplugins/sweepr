// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

//! Overwrite-then-delete. On SSDs and copy-on-write filesystems (APFS, Btrfs)
//! overwriting can't guarantee old blocks are gone; the UI says so.

use crate::fsutil::CleanReport;
use crate::safety::{is_protected, resolve_no_follow};
use crate::{CancelToken, CoreError, Result};
use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const CHUNK: usize = 1024 * 1024;

fn random_name() -> String {
    let mut b = [0u8; 12];
    getrandom::fill(&mut b).unwrap_or_default();
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn shred_file(p: &Path, passes: u8, cancel: &CancelToken) -> Result<u64> {
    let passes = passes.clamp(1, 7);
    let meta = fs::symlink_metadata(p).map_err(|e| CoreError::io(p, e))?;
    if !meta.file_type().is_file() {
        return Err(CoreError::Refused(format!(
            "{} is not a regular file",
            p.display()
        )));
    }
    // Overwriting a file with several hard links would also destroy the copy
    // seen under its other names, which the user never picked.
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() > 1 {
            return Err(CoreError::Refused(format!(
                "{} has other names (hard links) that would be destroyed too",
                p.display()
            )));
        }
    }
    let resolved = resolve_no_follow(p)?;
    if is_protected(&resolved) {
        return Err(CoreError::Refused(format!(
            "{} is a protected system location",
            resolved.display()
        )));
    }
    let len = meta.len();
    {
        let mut f = OpenOptions::new()
            .write(true)
            .open(&resolved)
            .map_err(|e| CoreError::io(&resolved, e))?;
        let mut buf = vec![0u8; CHUNK];
        for _ in 0..passes {
            f.seek(SeekFrom::Start(0))
                .map_err(|e| CoreError::io(&resolved, e))?;
            let mut left = len;
            while left > 0 {
                cancel.check()?;
                let n = left.min(CHUNK as u64) as usize;
                getrandom::fill(&mut buf[..n])
                    .map_err(|e| CoreError::io(&resolved, std::io::Error::other(e.to_string())))?;
                f.write_all(&buf[..n])
                    .map_err(|e| CoreError::io(&resolved, e))?;
                left -= n as u64;
            }
            f.sync_all().map_err(|e| CoreError::io(&resolved, e))?;
        }
        f.set_len(0).map_err(|e| CoreError::io(&resolved, e))?;
    }
    // Rename first so the original name doesn't linger in the directory entry.
    let renamed: PathBuf = resolved.with_file_name(random_name());
    let target = if fs::rename(&resolved, &renamed).is_ok() {
        renamed
    } else {
        resolved
    };
    fs::remove_file(&target).map_err(|e| CoreError::io(&target, e))?;
    Ok(len)
}

/// Shreds each file. Cancel stops at once; a file that was mid-overwrite is
/// reported, because its contents are already partly destroyed.
pub fn shred_paths(paths: &[PathBuf], passes: u8, cancel: &CancelToken) -> Result<CleanReport> {
    let mut r = CleanReport::default();
    for p in paths {
        if cancel.is_cancelled() {
            r.stopped = true;
            break;
        }
        match shred_file(p, passes, cancel) {
            Ok(n) => r.record_ok(n),
            Err(CoreError::Cancelled) => {
                r.record_failure(format!(
                    "{}: stopped part-way. The file is partly overwritten and can't be used any more",
                    p.display()
                ));
                r.stopped = true;
                break;
            }
            Err(e) => r.record_failure(e.to_string()),
        }
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shreds_and_removes() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("secret.txt");
        fs::write(&f, vec![b'A'; 3 * CHUNK + 17]).unwrap();
        let n = shred_file(&f, 2, &CancelToken::new()).unwrap();
        assert_eq!(n, 3 * CHUNK as u64 + 17);
        assert!(!f.exists());
        assert_eq!(
            fs::read_dir(d.path()).unwrap().count(),
            0,
            "no renamed leftovers"
        );
    }

    #[test]
    fn refuses_directories() {
        let d = tempfile::tempdir().unwrap();
        assert!(shred_file(d.path(), 1, &CancelToken::new()).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symlinks_and_keeps_target() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("t");
        fs::write(&t, b"keep").unwrap();
        let l = d.path().join("l");
        std::os::unix::fs::symlink(&t, &l).unwrap();
        assert!(shred_file(&l, 1, &CancelToken::new()).is_err());
        assert_eq!(fs::read(&t).unwrap(), b"keep");
    }

    #[cfg(unix)]
    #[test]
    fn refuses_hard_linked_files() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a");
        fs::write(&a, b"keep").unwrap();
        fs::hard_link(&a, d.path().join("b")).unwrap();
        assert!(shred_file(&a, 1, &CancelToken::new()).is_err());
        assert_eq!(fs::read(d.path().join("b")).unwrap(), b"keep");
    }

    #[test]
    fn cancel_before_start_touches_nothing() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("f");
        fs::write(&f, b"data").unwrap();
        let t = CancelToken::new();
        t.cancel();
        let r = shred_paths(std::slice::from_ref(&f), 1, &t).unwrap();
        assert!(r.stopped);
        assert_eq!(fs::read(&f).unwrap(), b"data");
    }

    #[test]
    fn report_collects_failures() {
        let d = tempfile::tempdir().unwrap();
        let ok = d.path().join("ok");
        fs::write(&ok, b"x").unwrap();
        let r = shred_paths(&[ok, d.path().join("missing")], 1, &CancelToken::new()).unwrap();
        assert_eq!((r.files_deleted, r.failed), (1, 1));
    }
}
