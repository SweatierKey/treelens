use std::collections::HashSet;
use std::path::PathBuf;

use sysinfo::{DiskKind, Disks};

/// Metadata about a local storage volume / mount point.
#[derive(Debug, Clone)]
pub struct DriveInfo {
    pub name: String,
    pub mount_point: PathBuf,
    pub fs_type: String,
    pub kind: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub is_removable: bool,
}

impl DriveInfo {
    pub fn used_ratio(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.used_bytes as f64 / self.total_bytes as f64).clamp(0.0, 1.0) as f32
        }
    }
}

/// Discover mounted local drives cleanly across Linux, Windows, and macOS.
pub fn discover_drives() -> Vec<DriveInfo> {
    let Ok(disks) = Disks::new_with_refreshed_list() else {
        return Vec::new();
    };
    let mut seen_mounts: HashSet<PathBuf> = HashSet::new();
    let mut seen_devices: HashSet<(String, u64)> = HashSet::new();
    let mut out = Vec::new();

    for disk in &disks {
        let mount = disk.mount_point().to_path_buf();
        let total = disk.total_space();
        if total == 0 {
            continue;
        }

        // Filter noisy pseudo/snap mounts on Linux
        #[cfg(target_os = "linux")]
        {
            let mp_str = mount.to_string_lossy();
            if mp_str.starts_with("/snap/")
                || mp_str.starts_with("/boot/efi")
                || mp_str.starts_with("/usr/lib/wsl")
                || mp_str.starts_with("/usr/lib/modules")
                || mp_str.starts_with("/mnt/wsl")
                || mp_str.starts_with("/init")
            {
                continue;
            }
        }

        if !seen_mounts.insert(mount.clone()) {
            continue;
        }

        let dev_name = disk.name().to_string_lossy().into_owned();
        if !dev_name.is_empty() && !seen_devices.insert((dev_name.clone(), total)) {
            // Skip duplicate bind mounts pointing to the same block device
            continue;
        }

        let avail = disk.available_space();
        let used = total.saturating_sub(avail);
        let fs_type = disk.file_system().to_string_lossy().into_owned();
        let kind = match disk.kind() {
            DiskKind::SSD => "SSD",
            DiskKind::HDD => "HDD",
            DiskKind::Unknown(_) => "Disk",
        }
        .to_string();

        let display_name = if dev_name.is_empty() {
            mount.to_string_lossy().into_owned()
        } else {
            dev_name
        };

        out.push(DriveInfo {
            name: display_name,
            mount_point: mount,
            fs_type,
            kind,
            total_bytes: total,
            available_bytes: avail,
            used_bytes: used,
            is_removable: disk.is_removable(),
        });
    }

    out.sort_by(|a, b| a.mount_point.cmp(&b.mount_point));
    out
}
