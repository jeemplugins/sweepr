// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

//! Sweepr core: platform-aware, safety-first system cleaning primitives.
//!
//! Every destructive operation goes through [`safety::Scope`], which refuses
//! to touch anything outside an explicitly granted root, never follows
//! symlinks, and refuses well-known system locations.

pub mod cancel;
pub mod dupes;
pub mod error;
pub mod fsutil;
pub mod junk;
pub mod large;
pub mod licensing;
pub mod ops;
pub mod safety;
pub mod shred;
pub mod startup;
pub mod system;

pub use cancel::CancelToken;
pub use error::{CoreError, Result};

/// What the current platform lets the app do. The UI hides what's unsupported.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub platform: &'static str,
    pub mobile: bool,
    pub junk: bool,
    pub large_files: bool,
    pub duplicates: bool,
    pub startup: bool,
    pub shredder: bool,
    pub trash: bool,
}

pub fn capabilities() -> Capabilities {
    let platform = std::env::consts::OS;
    let mobile = cfg!(any(target_os = "android", target_os = "ios"));
    Capabilities {
        platform,
        mobile,
        junk: true,
        // iOS apps only see their own sandbox, so browsing for big files is pointless there.
        large_files: !cfg!(target_os = "ios"),
        duplicates: !cfg!(target_os = "ios"),
        startup: !mobile,
        shredder: !cfg!(target_os = "ios"),
        trash: !mobile,
    }
}
