// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

//! Junk categories (temp, caches, logs, trash, browser caches) and their
//! scan / clean passes. Only *files* are removed; folders are left in place
//! because apps expect their cache folders to exist.

use crate::fsutil::{CleanReport, age_secs};
use crate::safety::Scope;
use crate::{CancelToken, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use walkdir::WalkDir;

const DAY: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub name: String,
    pub group: String,
    pub description: String,
    pub roots: Vec<PathBuf>,
    /// Files newer than this are left alone (they may be in use).
    pub min_age_secs: u64,
    pub default_selected: bool,
}

impl Category {
    fn new(
        id: &str,
        group: &str,
        name: &str,
        desc: &str,
        roots: Vec<PathBuf>,
        min_age: u64,
        sel: bool,
    ) -> Self {
        Category {
            id: id.into(),
            name: name.into(),
            group: group.into(),
            description: desc.into(),
            roots,
            min_age_secs: min_age,
            default_selected: sel,
        }
    }

    /// The app's own cache directory — the only junk a sandboxed mobile app can reach.
    pub fn app_cache(dir: PathBuf) -> Self {
        Category::new(
            "app-cache",
            "System",
            "App cache",
            "This app's own temporary data.",
            vec![dir],
            0,
            true,
        )
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryReport {
    pub id: String,
    pub name: String,
    pub group: String,
    pub description: String,
    pub files: u64,
    pub bytes: u64,
    /// Entries that couldn't be read (permissions).
    pub unreadable: u64,
    pub default_selected: bool,
}

/// Lists chromium-style profile folders ("Default", "Profile 1", ...) and appends sub-paths.
fn chromium_profiles(user_data: &Path, subs: &[&str]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(user_data) else {
        return out;
    };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if (name == "Default" || name.starts_with("Profile ")) && e.path().is_dir() {
            for s in subs {
                out.push(e.path().join(s));
            }
        }
    }
    out
}

/// Firefox profiles: `<profiles>/<random>.<name>/cache2`.
fn firefox_profiles(profiles: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(profiles) else {
        return Vec::new();
    };
    rd.flatten()
        .map(|e| e.path().join("cache2"))
        .filter(|p| p.is_dir())
        .collect()
}

fn existing(v: Vec<PathBuf>) -> Vec<PathBuf> {
    v.into_iter().filter(|p| p.exists()).collect()
}

/// Built-in categories for this OS. Categories whose roots don't exist are dropped.
pub fn default_categories() -> Vec<Category> {
    let mut c: Vec<Category> = Vec::new();
    let temp = std::env::temp_dir();
    let home = dirs::home_dir();

    #[cfg(windows)]
    {
        let local = dirs::data_local_dir();
        let roaming = dirs::data_dir();
        c.push(Category::new(
            "user-temp",
            "System",
            "Temporary files",
            "Files apps left in your temp folder (older than a day).",
            vec![temp],
            DAY,
            true,
        ));
        let win = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| "C:\\Windows".into());
        c.push(Category::new(
            "system-temp",
            "System",
            "Windows temp files",
            "Shared temp folder. Needs administrator rights for most files.",
            vec![win.join("Temp")],
            DAY,
            true,
        ));
        if let Some(l) = &local {
            c.push(Category::new(
                "crash-dumps",
                "System",
                "Crash dumps",
                "Memory dumps saved when apps crashed.",
                vec![l.join("CrashDumps")],
                0,
                true,
            ));
            c.push(Category::new(
                "wer",
                "System",
                "Error reports",
                "Windows Error Reporting files.",
                vec![
                    l.join("Microsoft\\Windows\\WER\\ReportArchive"),
                    l.join("Microsoft\\Windows\\WER\\ReportQueue"),
                ],
                0,
                true,
            ));
            c.push(Category::new(
                "inet-cache",
                "Browsers",
                "Internet cache (legacy)",
                "Internet Explorer / WebView cache.",
                vec![l.join("Microsoft\\Windows\\INetCache")],
                0,
                true,
            ));
            let chromium = [
                (
                    "chrome-cache",
                    "Google Chrome cache",
                    "Google\\Chrome\\User Data",
                ),
                (
                    "edge-cache",
                    "Microsoft Edge cache",
                    "Microsoft\\Edge\\User Data",
                ),
                (
                    "brave-cache",
                    "Brave cache",
                    "BraveSoftware\\Brave-Browser\\User Data",
                ),
            ];
            for (id, name, ud) in chromium {
                let roots = chromium_profiles(
                    &l.join(ud),
                    &["Cache\\Cache_Data", "Code Cache", "GPUCache"],
                );
                c.push(Category::new(id, "Browsers", name, "Cached web pages and images. Close the browser first. Logins and history are kept.", roots, 0, true));
            }
            c.push(Category::new(
                "firefox-cache",
                "Browsers",
                "Firefox cache",
                "Cached web pages and images. Logins and history are kept.",
                firefox_profiles(&l.join("Mozilla\\Firefox\\Profiles")),
                0,
                true,
            ));
        }
        if let Some(r) = &roaming {
            c.push(Category::new(
                "recent",
                "Privacy",
                "Recent items list",
                "Shortcuts behind the Recent files list in Explorer. Files themselves are kept.",
                vec![r.join("Microsoft\\Windows\\Recent")],
                0,
                false,
            ));
        }
    }

    #[cfg(target_os = "macos")]
    if let Some(h) = &home {
        let lib = h.join("Library");
        c.push(Category::new(
            "user-temp",
            "System",
            "Temporary files",
            "Files apps left in your temp folder (older than a day).",
            vec![temp],
            DAY,
            true,
        ));
        c.push(Category::new(
            "user-caches",
            "System",
            "App caches",
            "Caches apps rebuild on demand (older than a day).",
            vec![lib.join("Caches")],
            DAY,
            true,
        ));
        c.push(Category::new(
            "user-logs",
            "System",
            "Logs",
            "Diagnostic logs written by apps.",
            vec![lib.join("Logs")],
            0,
            true,
        ));
        c.push(Category::new(
            "trash",
            "System",
            "Trash",
            "Everything in the Trash. Needs Full Disk Access.",
            vec![h.join(".Trash")],
            0,
            false,
        ));
        c.push(Category::new(
            "chrome-cache",
            "Browsers",
            "Google Chrome cache",
            "Close Chrome first. Logins and history are kept.",
            chromium_profiles(
                &lib.join("Application Support/Google/Chrome"),
                &["Code Cache", "GPUCache"],
            ),
            0,
            true,
        ));
        c.push(Category::new(
            "firefox-cache",
            "Browsers",
            "Firefox cache",
            "Logins and history are kept.",
            firefox_profiles(&lib.join("Caches/Firefox/Profiles")),
            0,
            true,
        ));
        c.push(Category::new(
            "xcode-derived",
            "Developer",
            "Xcode DerivedData",
            "Build products Xcode regenerates.",
            vec![lib.join("Developer/Xcode/DerivedData")],
            0,
            false,
        ));
    }

    #[cfg(all(
        unix,
        not(target_os = "macos"),
        not(target_os = "android"),
        not(target_os = "ios")
    ))]
    {
        c.push(Category::new(
            "user-temp",
            "System",
            "Temporary files",
            "Your files in the temp folder older than a day.",
            vec![temp, PathBuf::from("/var/tmp")],
            DAY,
            true,
        ));
        if let Some(cache) = dirs::cache_dir() {
            c.push(Category::new(
                "user-caches",
                "System",
                "App caches",
                "~/.cache: data apps rebuild on demand (older than a day).",
                vec![cache.clone()],
                DAY,
                true,
            ));
            c.push(Category::new(
                "thumbnails",
                "System",
                "Thumbnails",
                "Image previews the file manager regenerates.",
                vec![cache.join("thumbnails")],
                0,
                false,
            ));
        }
        if let Some(data) = dirs::data_local_dir() {
            c.push(Category::new(
                "trash",
                "System",
                "Trash",
                "Everything in the Trash.",
                vec![data.join("Trash/files"), data.join("Trash/info")],
                0,
                false,
            ));
            c.push(Category::new(
                "recent",
                "Privacy",
                "Recent files list",
                "The desktop's list of recently opened files.",
                vec![data.join("recently-used.xbel")],
                0,
                false,
            ));
        }
        if let Some(cfg) = dirs::config_dir() {
            c.push(Category::new(
                "chrome-cache",
                "Browsers",
                "Google Chrome code cache",
                "Close Chrome first. Logins and history are kept.",
                chromium_profiles(&cfg.join("google-chrome"), &["Code Cache", "GPUCache"]),
                0,
                true,
            ));
        }
        if let Some(h) = &home {
            c.push(Category::new(
                "firefox-cache",
                "Browsers",
                "Firefox cache",
                "Logins and history are kept.",
                firefox_profiles(&h.join(".cache/mozilla/firefox")),
                0,
                true,
            ));
        }
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        // Sandboxed: the shell supplies the app cache via Category::app_cache.
        let _ = (&temp, &home);
    }

    #[allow(unused_variables)]
    let _ = &home;

    for cat in &mut c {
        cat.roots = existing(std::mem::take(&mut cat.roots));
    }
    c.retain(|cat| !cat.roots.is_empty());
    c
}

/// Calls `f(path, meta)` for every eligible regular file in `root` (a folder or a single file).
fn for_each_eligible(
    root: &Path,
    min_age: u64,
    cancel: &CancelToken,
    unreadable: &mut u64,
    mut f: impl FnMut(&Path, &std::fs::Metadata),
) -> Result<()> {
    let now = SystemTime::now();
    let ok_age =
        |m: &std::fs::Metadata| min_age == 0 || age_secs(m, now).is_some_and(|a| a >= min_age);
    for entry in WalkDir::new(root)
        .follow_links(false)
        .same_file_system(true)
    {
        cancel.check()?;
        let entry = match entry {
            Ok(e) => e,
            Err(_) => {
                *unreadable += 1;
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue; // dirs, symlinks, sockets, fifos are never touched
        }
        match entry.metadata() {
            Ok(m) if ok_age(&m) => f(entry.path(), &m),
            Ok(_) => {}
            Err(_) => *unreadable += 1,
        }
    }
    Ok(())
}

pub fn scan(cats: &[Category], cancel: &CancelToken) -> Result<Vec<CategoryReport>> {
    let mut out = Vec::with_capacity(cats.len());
    for cat in cats {
        let (mut files, mut bytes, mut unreadable) = (0u64, 0u64, 0u64);
        for root in &cat.roots {
            for_each_eligible(root, cat.min_age_secs, cancel, &mut unreadable, |_, m| {
                files += 1;
                bytes += m.len();
            })?;
        }
        out.push(CategoryReport {
            id: cat.id.clone(),
            name: cat.name.clone(),
            group: cat.group.clone(),
            description: cat.description.clone(),
            files,
            bytes,
            unreadable,
            default_selected: cat.default_selected,
        });
    }
    Ok(out)
}

pub fn clean(cats: &[Category], cancel: &CancelToken) -> Result<CleanReport> {
    let mut report = CleanReport::default();
    for cat in cats {
        for root in &cat.roots {
            // A single-file root (e.g. recently-used.xbel) is scoped to its parent.
            let scope_dir = if root.is_file() {
                root.parent().unwrap_or(root)
            } else {
                root.as_path()
            };
            let scope = match Scope::new(scope_dir, true) {
                Ok(s) => s,
                Err(e) => {
                    report.record_failure(e.to_string());
                    continue;
                }
            };
            let mut unreadable = 0;
            for_each_eligible(
                root,
                cat.min_age_secs,
                cancel,
                &mut unreadable,
                |p, m| match scope.check(p) {
                    Ok(resolved) => match std::fs::remove_file(&resolved) {
                        Ok(()) => report.record_ok(m.len()),
                        Err(e) => report.record_err(p, &e),
                    },
                    Err(e) => report.record_failure(e.to_string()),
                },
            )?;
            report.skipped += unreadable;
        }
    }
    Ok(report)
}

/// Picks categories by id, keeping the caller's order. Unknown ids are an error.
pub fn select(all: &[Category], ids: &[String]) -> Result<Vec<Category>> {
    ids.iter()
        .map(|id| {
            all.iter()
                .find(|c| &c.id == id)
                .cloned()
                .ok_or_else(|| crate::CoreError::NotFound(format!("junk category '{id}'")))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;

    fn cat(root: &Path, min_age: u64) -> Category {
        Category::new(
            "t",
            "Test",
            "Test",
            "",
            vec![root.to_path_buf()],
            min_age,
            true,
        )
    }

    fn age_file(p: &Path, secs: u64) {
        let f = fs::File::options().write(true).open(p).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_secs(secs))
            .unwrap();
    }

    #[test]
    fn scan_counts_and_clean_removes_files_but_keeps_folders() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("a/b")).unwrap();
        fs::write(d.path().join("one"), vec![0u8; 100]).unwrap();
        fs::write(d.path().join("a/b/two"), vec![0u8; 50]).unwrap();
        let cats = vec![cat(d.path(), 0)];
        let t = CancelToken::new();

        let r = scan(&cats, &t).unwrap();
        assert_eq!((r[0].files, r[0].bytes), (2, 150));

        let c = clean(&cats, &t).unwrap();
        assert_eq!((c.files_deleted, c.bytes_freed, c.failed), (2, 150, 0));
        assert!(d.path().join("a/b").is_dir(), "folders must be kept");
        assert_eq!(scan(&cats, &t).unwrap()[0].files, 0);
    }

    #[test]
    fn respects_min_age() {
        let d = tempfile::tempdir().unwrap();
        let fresh = d.path().join("fresh");
        let old = d.path().join("old");
        fs::write(&fresh, b"new").unwrap();
        fs::write(&old, b"old!").unwrap();
        age_file(&old, 2 * DAY);
        let cats = vec![cat(d.path(), DAY)];
        let c = clean(&cats, &CancelToken::new()).unwrap();
        assert_eq!(c.files_deleted, 1);
        assert!(fresh.exists() && !old.exists());
    }

    #[cfg(unix)]
    #[test]
    fn never_follows_symlinks_out_of_the_root() {
        let outside = tempfile::tempdir().unwrap();
        let keep = outside.path().join("precious");
        fs::write(&keep, b"keep").unwrap();
        let junk = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), junk.path().join("dirlink")).unwrap();
        std::os::unix::fs::symlink(&keep, junk.path().join("filelink")).unwrap();
        clean(&[cat(junk.path(), 0)], &CancelToken::new()).unwrap();
        assert!(keep.exists());
    }

    #[test]
    fn single_file_root() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("recently-used.xbel");
        let other = d.path().join("other");
        fs::write(&f, b"<xbel/>").unwrap();
        fs::write(&other, b"x").unwrap();
        let c = clean(&[cat(&f, 0)], &CancelToken::new()).unwrap();
        assert_eq!(c.files_deleted, 1);
        assert!(!f.exists() && other.exists());
    }

    #[test]
    fn cancel_stops_scan() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("x"), b"x").unwrap();
        let t = CancelToken::new();
        t.cancel();
        assert!(matches!(
            scan(&[cat(d.path(), 0)], &t),
            Err(crate::CoreError::Cancelled)
        ));
    }

    #[test]
    fn select_rejects_unknown_ids() {
        let d = tempfile::tempdir().unwrap();
        let all = vec![cat(d.path(), 0)];
        assert!(select(&all, &["t".into()]).is_ok());
        assert!(select(&all, &["nope".into()]).is_err());
    }

    #[test]
    fn default_categories_only_lists_existing_roots() {
        for c in default_categories() {
            assert!(!c.roots.is_empty());
            assert!(c.roots.iter().all(|r| r.exists()), "{}", c.id);
        }
    }
}
