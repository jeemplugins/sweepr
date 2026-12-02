// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

//! Guards every delete. A `Scope` is a root the user (or a built-in junk
//! target) granted; only paths strictly inside it can be removed.

use crate::{CoreError, Result};
use std::path::{Path, PathBuf};

/// Locations that are never deleted from, unless a *trusted* built-in junk
/// target lives inside them (e.g. `C:\Windows\Temp`).
pub fn protected_prefixes() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        let sys = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        v.push(PathBuf::from(sys));
        for k in ["ProgramFiles", "ProgramFiles(x86)", "ProgramData"] {
            if let Some(p) = std::env::var_os(k) {
                v.push(PathBuf::from(p));
            }
        }
    }
    #[cfg(target_os = "macos")]
    for p in [
        "/System",
        "/Library",
        "/Applications",
        "/bin",
        "/sbin",
        "/usr",
        "/private/etc",
        "/private/var/db",
        "/Volumes/Recovery",
        "/cores",
    ] {
        v.push(p.into());
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    for p in [
        "/bin",
        "/boot",
        "/dev",
        "/etc",
        "/lib",
        "/lib32",
        "/lib64",
        "/libx32",
        "/opt",
        "/proc",
        "/run",
        "/sbin",
        "/snap",
        "/srv",
        "/sys",
        "/usr",
        "/var/lib",
        "/var/log",
        "/system",
        "/vendor",
        "/apex",
        "/data/system",
    ] {
        v.push(p.into());
    }
    v
}

fn norm(p: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(p.to_string_lossy().to_lowercase())
    }
    #[cfg(not(windows))]
    {
        p.to_path_buf()
    }
}

/// Filesystem roots ("/" or "C:\") and the user's home itself are never deleted.
fn is_root_like(p: &Path) -> bool {
    if p.parent().is_none() {
        return true;
    }
    matches!(dirs::home_dir(), Some(h) if norm(dunce::simplified(&h)) == norm(p))
}

pub fn is_protected(p: &Path) -> bool {
    let n = norm(p);
    is_root_like(p)
        || protected_prefixes()
            .iter()
            .any(|pre| n.starts_with(norm(pre)))
}

/// Resolve a path to an absolute canonical form *without following a final
/// symlink*: the parent is canonicalized and the file name re-attached.
pub fn resolve_no_follow(p: &Path) -> Result<PathBuf> {
    let name = p
        .file_name()
        .ok_or_else(|| CoreError::Refused(format!("{} has no file name", p.display())))?;
    let parent = p
        .parent()
        .filter(|x| !x.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let parent = dunce::canonicalize(parent).map_err(|e| CoreError::io(parent, e))?;
    Ok(parent.join(name))
}

#[derive(Debug, Clone)]
pub struct Scope {
    root: PathBuf,
    trusted: bool,
}

impl Scope {
    /// `trusted` scopes are built-in junk locations; they may sit inside
    /// protected prefixes. User-chosen scopes are untrusted.
    pub fn new(root: &Path, trusted: bool) -> Result<Self> {
        let root = dunce::canonicalize(root).map_err(|e| CoreError::io(root, e))?;
        if !root.is_dir() {
            return Err(CoreError::Invalid(format!(
                "{} is not a folder",
                root.display()
            )));
        }
        if trusted && is_root_like(&root) {
            return Err(CoreError::Refused(format!(
                "{} cannot be a junk root",
                root.display()
            )));
        }
        Ok(Scope { root, trusted })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Returns the resolved path if it's safe to delete, else an error.
    pub fn check(&self, p: &Path) -> Result<PathBuf> {
        let meta = std::fs::symlink_metadata(p).map_err(|e| CoreError::io(p, e))?;
        if meta.is_dir() {
            return Err(CoreError::Refused(format!("{} is a folder", p.display())));
        }
        let r = resolve_no_follow(p)?;
        if norm(&r) == norm(&self.root) || !norm(&r).starts_with(norm(&self.root)) {
            return Err(CoreError::Refused(format!(
                "{} is outside {}",
                r.display(),
                self.root.display()
            )));
        }
        if !self.trusted && is_protected(&r) {
            return Err(CoreError::Refused(format!(
                "{} is a protected system location",
                r.display()
            )));
        }
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn allows_files_inside_scope() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("a.txt");
        fs::write(&f, b"x").unwrap();
        let s = Scope::new(d.path(), false).unwrap();
        assert!(s.check(&f).is_ok());
    }

    #[test]
    fn refuses_outside_and_traversal() {
        let outer = tempfile::tempdir().unwrap();
        let inner = outer.path().join("in");
        fs::create_dir(&inner).unwrap();
        let f = outer.path().join("secret.txt");
        fs::write(&f, b"x").unwrap();
        let s = Scope::new(&inner, false).unwrap();
        assert!(s.check(&f).is_err());
        assert!(s.check(&inner.join("..").join("secret.txt")).is_err());
    }

    #[test]
    fn refuses_folders_and_root() {
        let d = tempfile::tempdir().unwrap();
        let sub = d.path().join("sub");
        fs::create_dir(&sub).unwrap();
        let s = Scope::new(d.path(), false).unwrap();
        assert!(s.check(&sub).is_err());
        assert!(s.check(d.path()).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn symlink_is_checked_not_its_target() {
        let outer = tempfile::tempdir().unwrap();
        let inner = outer.path().join("in");
        fs::create_dir(&inner).unwrap();
        let target = outer.path().join("keep.txt");
        fs::write(&target, b"x").unwrap();
        let link = inner.join("link");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let s = Scope::new(&inner, false).unwrap();
        // The link itself is inside the scope; deleting it must not touch the target.
        let r = s.check(&link).unwrap();
        assert_eq!(r.file_name().unwrap(), "link");
    }

    #[test]
    fn filesystem_root_is_protected() {
        #[cfg(unix)]
        assert!(is_protected(Path::new("/")));
        #[cfg(windows)]
        assert!(is_protected(Path::new("C:\\")));
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn system_dirs_protected_for_untrusted_scope() {
        assert!(is_protected(Path::new("/usr/bin/ls")));
        assert!(is_protected(Path::new("/etc/passwd")));
        assert!(!is_protected(Path::new("/tmp/x")));
    }

    #[test]
    fn trusted_scope_cannot_be_root() {
        #[cfg(unix)]
        assert!(Scope::new(Path::new("/"), true).is_err());
    }
}
