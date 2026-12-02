// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

use serde::Serialize;
use sysinfo::{Disks, System};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskInfo {
    pub name: String,
    pub mount: String,
    pub total: u64,
    pub available: u64,
    pub removable: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub os: String,
    pub host: String,
    pub cpu: String,
    pub cores: usize,
    pub mem_total: u64,
    pub mem_used: u64,
    pub disks: Vec<DiskInfo>,
}

pub fn system_info() -> SystemInfo {
    // sysinfo returns Err on platforms it can't inspect (e.g. some mobile targets);
    // degrade to empty values instead of failing the whole dashboard.
    let (cpu, cores, mem_total, mem_used) = match System::new() {
        Ok(mut sys) => {
            sys.refresh_memory();
            sys.refresh_cpu_all();
            let cpu = sys
                .cpus()
                .first()
                .map(|c| c.brand().trim().to_string())
                .unwrap_or_default();
            (cpu, sys.cpus().len(), sys.total_memory(), sys.used_memory())
        }
        Err(_) => (String::new(), 0, 0, 0),
    };
    let mut seen = std::collections::HashSet::new();
    let disk_list = Disks::new_with_refreshed_list();
    let disks = disk_list
        .iter()
        .flat_map(|d| d.iter())
        .filter(|d| d.total_space() > 0)
        // Containers and macOS list the same volume many times; keep one per (name, size).
        .filter(|d| seen.insert((d.name().to_os_string(), d.total_space())))
        .map(|d| DiskInfo {
            name: d.name().to_string_lossy().to_string(),
            mount: d.mount_point().to_string_lossy().to_string(),
            total: d.total_space(),
            available: d.available_space(),
            removable: d.is_removable(),
        })
        .collect();
    SystemInfo {
        os: System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.into()),
        host: System::host_name().unwrap_or_default(),
        cpu,
        cores,
        mem_total,
        mem_used,
        disks,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reports_memory() {
        let s = super::system_info();
        assert!(s.mem_total > 0 && s.mem_used <= s.mem_total);
        assert!(!s.os.is_empty());
    }
}
