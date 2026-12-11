// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

//! Startup items. Disabling never deletes anything, so it's always reversible:
//! - Linux: XDG autostart, via a user override with `Hidden=true` (the spec's way).
//! - macOS: user LaunchAgents, moved to a sibling "Disabled" folder (applies at next login).
//! - Windows: HKCU/HKLM `Run` keys via the same StartupApproved flags Task Manager uses,
//!   plus the Startup folder (shortcuts moved to a "Disabled" subfolder).

use crate::{CoreError, Result};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

pub const DISABLED_DIR: &str = "Disabled by Sweepr";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StartupItem {
    /// Opaque id: "<kind>:<payload>".
    pub id: String,
    pub name: String,
    pub command: String,
    pub source: String,
    pub enabled: bool,
}

fn check_file_name(name: &str) -> Result<()> {
    if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." {
        return Err(CoreError::Invalid(format!(
            "bad startup item name '{name}'"
        )));
    }
    Ok(())
}

/// Moves `name` between `dir` and `dir/<DISABLED_DIR>`. Shared by macOS and the Windows Startup folder.
pub fn move_toggle(dir: &Path, name: &str, enable: bool) -> Result<()> {
    check_file_name(name)?;
    let off = dir.join(DISABLED_DIR);
    let (from, to) = if enable {
        (off.join(name), dir.join(name))
    } else {
        (dir.join(name), off.join(name))
    };
    if !from.exists() {
        return Err(CoreError::NotFound(from.display().to_string()));
    }
    if to.exists() {
        return Err(CoreError::Refused(format!(
            "{} already exists",
            to.display()
        )));
    }
    if !enable {
        fs::create_dir_all(&off).map_err(|e| CoreError::io(&off, e))?;
    }
    fs::rename(&from, &to).map_err(|e| CoreError::io(&from, e))
}

fn list_files(dir: &Path, ext: Option<&str>) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| ext.is_none_or(|x| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(x))))
        .collect();
    v.sort();
    v
}

// ---------------------------------------------------------------- XDG (Linux)

pub mod xdg {
    use super::*;

    #[derive(Default)]
    struct Desktop {
        name: Option<String>,
        exec: Option<String>,
        hidden: bool,
        gnome_disabled: bool,
    }

    fn parse(text: &str) -> Desktop {
        let mut d = Desktop::default();
        let mut in_entry = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                in_entry = line == "[Desktop Entry]";
                continue;
            }
            if !in_entry {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            match k.trim() {
                "Name" => d.name = Some(v.trim().to_string()),
                "Exec" => d.exec = Some(v.trim().to_string()),
                "Hidden" => d.hidden = v.trim().eq_ignore_ascii_case("true"),
                "X-GNOME-Autostart-enabled" => {
                    d.gnome_disabled = v.trim().eq_ignore_ascii_case("false")
                }
                _ => {}
            }
        }
        d
    }

    /// Lists user entries, plus system entries not overridden by a user file of the same name.
    pub fn list_in(user: &Path, system: &Path) -> Vec<StartupItem> {
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (dir, source) in [(user, "Autostart (user)"), (system, "Autostart (system)")] {
            for p in list_files(dir, Some("desktop")) {
                let file = p.file_name().unwrap().to_string_lossy().to_string();
                if !seen.insert(file.clone()) {
                    continue;
                }
                let Ok(text) = fs::read_to_string(&p) else {
                    continue;
                };
                let d = parse(&text);
                out.push(StartupItem {
                    id: format!("xdg:{file}"),
                    name: d
                        .name
                        .unwrap_or_else(|| file.trim_end_matches(".desktop").to_string()),
                    command: d.exec.unwrap_or_default(),
                    source: source.into(),
                    enabled: !d.hidden && !d.gnome_disabled,
                });
            }
        }
        out
    }

    /// Rewrites (or creates) the user override, setting `Hidden` and the GNOME flag.
    pub fn set_enabled_in(user: &Path, system: &Path, file: &str, enabled: bool) -> Result<()> {
        check_file_name(file)?;
        let up = user.join(file);
        let src = if up.exists() {
            up.clone()
        } else {
            system.join(file)
        };
        let text = fs::read_to_string(&src).map_err(|e| CoreError::io(&src, e))?;
        let mut out = String::with_capacity(text.len() + 32);
        let mut in_entry = false;
        let mut wrote = false;
        let flag_lines = |out: &mut String| {
            out.push_str(if enabled {
                "Hidden=false\n"
            } else {
                "Hidden=true\n"
            });
            out.push_str(if enabled {
                "X-GNOME-Autostart-enabled=true\n"
            } else {
                "X-GNOME-Autostart-enabled=false\n"
            });
        };
        for line in text.lines() {
            let t = line.trim();
            if t.starts_with('[') {
                if in_entry && !wrote {
                    flag_lines(&mut out);
                    wrote = true;
                }
                in_entry = t == "[Desktop Entry]";
                out.push_str(line);
                out.push('\n');
                continue;
            }
            if in_entry {
                let key = t.split_once('=').map(|(k, _)| k.trim());
                if matches!(key, Some("Hidden") | Some("X-GNOME-Autostart-enabled")) {
                    continue;
                }
            }
            out.push_str(line);
            out.push('\n');
        }
        if in_entry && !wrote {
            flag_lines(&mut out);
            wrote = true;
        }
        if !wrote {
            return Err(CoreError::Invalid(format!(
                "{} has no [Desktop Entry] section",
                src.display()
            )));
        }
        fs::create_dir_all(user).map_err(|e| CoreError::io(user, e))?;
        // Write a sibling temp file then rename over, so a crash or full disk
        // can never leave a half-written autostart entry behind.
        let tmp = user.join(format!(".{file}.sweepr-tmp"));
        fs::write(&tmp, out).map_err(|e| CoreError::io(&tmp, e))?;
        fs::rename(&tmp, &up).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            CoreError::io(&up, e)
        })
    }
}

// ------------------------------------------------------------ macOS agents

pub mod launchd {
    use super::*;

    fn describe(p: &Path) -> (String, String) {
        let file = p
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let Ok(v) = plist::Value::from_file(p) else {
            return (file, String::new());
        };
        let dict = v.as_dictionary();
        let label = dict
            .and_then(|d| d.get("Label"))
            .and_then(|v| v.as_string())
            .map(str::to_string);
        let cmd = dict
            .and_then(|d| d.get("ProgramArguments"))
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .or_else(|| {
                dict.and_then(|d| d.get("Program"))
                    .and_then(|v| v.as_string())
                    .map(str::to_string)
            });
        (label.unwrap_or(file), cmd.unwrap_or_default())
    }

    pub fn list_in(dir: &Path) -> Vec<StartupItem> {
        let mut out = Vec::new();
        for (d, enabled) in [(dir.to_path_buf(), true), (dir.join(DISABLED_DIR), false)] {
            for p in list_files(&d, Some("plist")) {
                let (name, command) = describe(&p);
                out.push(StartupItem {
                    id: format!("launchagent:{}", p.file_name().unwrap().to_string_lossy()),
                    name,
                    command,
                    source: "Launch Agent (user)".into(),
                    enabled,
                });
            }
        }
        out
    }
}

// --------------------------------------------------------- Windows folder

pub mod folder {
    use super::*;

    pub fn list_in(dir: &Path) -> Vec<StartupItem> {
        let mut out = Vec::new();
        for (d, enabled) in [(dir.to_path_buf(), true), (dir.join(DISABLED_DIR), false)] {
            for p in list_files(&d, None) {
                let file = p.file_name().unwrap().to_string_lossy().to_string();
                if file.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                out.push(StartupItem {
                    id: format!("folder:{file}"),
                    name: p
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string(),
                    command: p.display().to_string(),
                    source: "Startup folder".into(),
                    enabled,
                });
            }
        }
        out
    }
}

// ------------------------------------------------------- Windows registry

#[cfg(windows)]
pub mod registry {
    use super::*;
    use winreg::RegKey;
    use winreg::enums::*;

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const APPROVED: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

    fn hive(tag: &str) -> Result<RegKey> {
        match tag {
            "HKCU" => Ok(RegKey::predef(HKEY_CURRENT_USER)),
            "HKLM" => Ok(RegKey::predef(HKEY_LOCAL_MACHINE)),
            _ => Err(CoreError::Invalid(format!("unknown hive {tag}"))),
        }
    }

    fn approved(root: &RegKey, name: &str) -> bool {
        // Odd first byte (0x03, 0x07…) = disabled, matching Task Manager.
        root.open_subkey(APPROVED)
            .and_then(|k| k.get_raw_value(name))
            .map(|v| v.bytes.first().is_none_or(|b| b & 1 == 0))
            .unwrap_or(true)
    }

    pub fn list() -> Vec<StartupItem> {
        let mut out = Vec::new();
        for tag in ["HKCU", "HKLM"] {
            let Ok(root) = hive(tag) else { continue };
            let Ok(run) = root.open_subkey(RUN) else {
                continue;
            };
            for (name, _) in run.enum_values().flatten() {
                let command: String = run.get_value(&name).unwrap_or_default();
                out.push(StartupItem {
                    id: format!("reg:{tag}:{name}"),
                    enabled: approved(&root, &name),
                    name,
                    command,
                    source: if tag == "HKCU" {
                        "Registry (current user)".into()
                    } else {
                        "Registry (all users)".into()
                    },
                });
            }
        }
        out
    }

    pub fn set_enabled(tag: &str, name: &str, enabled: bool) -> Result<()> {
        let root = hive(tag)?;
        let (key, _) = root
            .create_subkey(APPROVED)
            .map_err(|e| CoreError::io(APPROVED, e))?;
        let mut bytes = vec![0u8; 12];
        bytes[0] = if enabled { 0x02 } else { 0x03 };
        if !enabled {
            // FILETIME of when it was disabled, as Task Manager records it.
            let ft = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| (d.as_nanos() / 100) as u64 + 116_444_736_000_000_000)
                .unwrap_or(0);
            bytes[4..12].copy_from_slice(&ft.to_le_bytes());
        }
        key.set_raw_value(
            name,
            &winreg::RegValue {
                bytes: bytes.into(),
                vtype: REG_BINARY,
            },
        )
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                CoreError::Refused("changing all-users items needs administrator rights".into())
            } else {
                CoreError::io(APPROVED, e)
            }
        })
    }
}

// ------------------------------------------------------------- dispatch

#[allow(dead_code)]
fn xdg_dirs() -> Option<(PathBuf, PathBuf)> {
    Some((
        dirs::config_dir()?.join("autostart"),
        PathBuf::from("/etc/xdg/autostart"),
    ))
}

#[allow(dead_code)]
fn launch_agents() -> Option<PathBuf> {
    Some(dirs::home_dir()?.join("Library/LaunchAgents"))
}

#[allow(dead_code)]
fn startup_folder() -> Option<PathBuf> {
    Some(dirs::data_dir()?.join(r"Microsoft\Windows\Start Menu\Programs\Startup"))
}

pub fn list() -> Result<Vec<StartupItem>> {
    #[cfg(windows)]
    {
        let mut v = registry::list();
        if let Some(d) = startup_folder() {
            v.extend(folder::list_in(&d));
        }
        Ok(v)
    }
    #[cfg(target_os = "macos")]
    {
        Ok(launch_agents()
            .map(|d| launchd::list_in(&d))
            .unwrap_or_default())
    }
    #[cfg(all(
        unix,
        not(target_os = "macos"),
        not(target_os = "android"),
        not(target_os = "ios")
    ))]
    {
        Ok(xdg_dirs()
            .map(|(u, s)| xdg::list_in(&u, &s))
            .unwrap_or_default())
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        Err(CoreError::Unsupported("startup items".into()))
    }
}

pub fn set_enabled(id: &str, enabled: bool) -> Result<()> {
    let (kind, payload) = id
        .split_once(':')
        .ok_or_else(|| CoreError::Invalid(format!("bad id '{id}'")))?;
    let missing = || CoreError::Unsupported(format!("'{kind}' items on this platform"));
    match kind {
        #[cfg(all(
            unix,
            not(target_os = "macos"),
            not(target_os = "android"),
            not(target_os = "ios")
        ))]
        "xdg" => {
            let (u, s) = xdg_dirs().ok_or_else(missing)?;
            xdg::set_enabled_in(&u, &s, payload, enabled)
        }
        #[cfg(target_os = "macos")]
        "launchagent" => move_toggle(&launch_agents().ok_or_else(missing)?, payload, enabled),
        #[cfg(windows)]
        "folder" => move_toggle(&startup_folder().ok_or_else(missing)?, payload, enabled),
        #[cfg(windows)]
        "reg" => {
            let (tag, name) = payload
                .split_once(':')
                .ok_or_else(|| CoreError::Invalid(id.into()))?;
            registry::set_enabled(tag, name, enabled)
        }
        _ => {
            let _ = (payload, enabled);
            Err(missing())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY: &str = "[Desktop Entry]\nType=Application\nName=Syncer\nExec=/usr/bin/syncer --bg\nX-GNOME-Autostart-enabled=true\n\n[Desktop Action New]\nName=New\nHidden=true\n";

    #[test]
    fn xdg_list_and_toggle_system_entry_via_override() {
        let d = tempfile::tempdir().unwrap();
        let (user, sys) = (d.path().join("user"), d.path().join("sys"));
        fs::create_dir_all(&sys).unwrap();
        fs::write(sys.join("syncer.desktop"), ENTRY).unwrap();

        let items = xdg::list_in(&user, &sys);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "Syncer");
        assert!(
            items[0].enabled,
            "Hidden in another section must be ignored"
        );

        xdg::set_enabled_in(&user, &sys, "syncer.desktop", false).unwrap();
        assert_eq!(
            fs::read_to_string(sys.join("syncer.desktop")).unwrap(),
            ENTRY,
            "system file untouched"
        );
        let items = xdg::list_in(&user, &sys);
        assert_eq!(items.len(), 1);
        assert!(!items[0].enabled);
        assert_eq!(items[0].source, "Autostart (user)");
        let text = fs::read_to_string(user.join("syncer.desktop")).unwrap();
        assert!(
            text.contains("[Desktop Action New]\nName=New\nHidden=true"),
            "other sections kept: {text}"
        );

        xdg::set_enabled_in(&user, &sys, "syncer.desktop", true).unwrap();
        assert!(xdg::list_in(&user, &sys)[0].enabled);
    }

    #[test]
    fn xdg_rejects_path_tricks() {
        let d = tempfile::tempdir().unwrap();
        assert!(xdg::set_enabled_in(d.path(), d.path(), "../x.desktop", false).is_err());
    }

    #[test]
    fn move_toggle_round_trip_and_launchd_listing() {
        let d = tempfile::tempdir().unwrap();
        let mut dict = plist::Dictionary::new();
        dict.insert("Label".into(), "com.example.agent".into());
        dict.insert(
            "ProgramArguments".into(),
            plist::Value::Array(vec!["/bin/agent".into(), "-d".into()]),
        );
        plist::Value::Dictionary(dict)
            .to_file_binary(d.path().join("com.example.agent.plist"))
            .unwrap();

        let items = launchd::list_in(d.path());
        assert_eq!(
            (
                items[0].name.as_str(),
                items[0].command.as_str(),
                items[0].enabled
            ),
            ("com.example.agent", "/bin/agent -d", true)
        );

        move_toggle(d.path(), "com.example.agent.plist", false).unwrap();
        let items = launchd::list_in(d.path());
        assert_eq!(items.len(), 1);
        assert!(!items[0].enabled);
        assert!(
            move_toggle(d.path(), "com.example.agent.plist", false).is_err(),
            "already disabled"
        );
        move_toggle(d.path(), "com.example.agent.plist", true).unwrap();
        assert!(launchd::list_in(d.path())[0].enabled);
    }

    #[test]
    fn startup_folder_skips_desktop_ini() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("desktop.ini"), b"").unwrap();
        fs::write(d.path().join("App.lnk"), b"").unwrap();
        let items = folder::list_in(d.path());
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "App");
    }

    #[test]
    fn rejects_bad_ids() {
        assert!(set_enabled("nocolon", true).is_err());
        assert!(set_enabled("unknown:thing", true).is_err());
    }
}
