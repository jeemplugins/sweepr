// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

use serde::Serialize;
use std::fs::Metadata;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub path: PathBuf,
    pub bytes: u64,
    /// Seconds since the Unix epoch.
    pub modified: Option<u64>,
}

impl FileEntry {
    pub fn from_meta(path: PathBuf, meta: &Metadata) -> Self {
        FileEntry {
            path,
            bytes: meta.len(),
            modified: meta.modified().ok().and_then(epoch_secs),
        }
    }
}

pub fn epoch_secs(t: SystemTime) -> Option<u64> {
    t.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

/// Age in seconds of a file last modified at `modified`. `None` when unknown.
/// A modification time in the future counts as age 0 (i.e. "fresh").
pub fn age_secs(modified: Option<SystemTime>, now: SystemTime) -> Option<u64> {
    let m = modified?;
    Some(now.duration_since(m).map(|d| d.as_secs()).unwrap_or(0))
}

/// True for the error kinds that mean "locked / not ours", which are normal
/// while cleaning temp folders and shouldn't be shown as failures.
pub fn is_expected_skip(e: &std::io::Error) -> bool {
    use std::io::ErrorKind::*;
    matches!(e.kind(), PermissionDenied | NotFound | ResourceBusy)
        // Windows: ERROR_SHARING_VIOLATION (32) / ERROR_LOCK_VIOLATION (33)
        || matches!(e.raw_os_error(), Some(32) | Some(33)) && cfg!(windows)
}

/// Results of any destructive operation.
#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanReport {
    pub files_deleted: u64,
    pub bytes_freed: u64,
    /// Locked, in use, or owned by another user. Normal for temp folders.
    pub skipped: u64,
    /// Unexpected failures; the first few are kept in `failures`.
    pub failed: u64,
    pub failures: Vec<String>,
    /// The user pressed Cancel part-way. Counts above cover what was done before that.
    pub stopped: bool,
}

impl CleanReport {
    const MAX_FAILURES: usize = 20;

    pub fn record_ok(&mut self, bytes: u64) {
        self.files_deleted += 1;
        self.bytes_freed += bytes;
    }

    pub fn record_err(&mut self, path: &std::path::Path, e: &std::io::Error) {
        if is_expected_skip(e) {
            self.skipped += 1;
        } else {
            self.record_failure(format!("{}: {e}", path.display()));
        }
    }

    pub fn record_failure(&mut self, msg: String) {
        self.failed += 1;
        if self.failures.len() < Self::MAX_FAILURES {
            self.failures.push(msg);
        }
    }

    pub fn merge(&mut self, o: CleanReport) {
        self.files_deleted += o.files_deleted;
        self.bytes_freed += o.bytes_freed;
        self.skipped += o.skipped;
        self.failed += o.failed;
        self.stopped |= o.stopped;
        for f in o.failures {
            if self.failures.len() < Self::MAX_FAILURES {
                self.failures.push(f);
            }
        }
    }
}
