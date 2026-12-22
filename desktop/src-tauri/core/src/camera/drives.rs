//! The drives a second copy could go to: the built-in disk and any SSD or
//! card plugged in, with their free space, so the second-copy picker can
//! offer "Samsung T7, 812 GB free" instead of a bare folder dialog.
//!
//! Read with sysinfo (disk listing only). Only lists; never writes, mounts
//! or ejects anything. Desktop only; iPadOS and Android choose folders
//! through the system picker.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Drive {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    /// Plugged in rather than built in, as the system reports it.
    pub removable: bool,
}

/// Leave out what isn't a place for footage: read-only volumes, memory and
/// system file systems, and the system's own hidden volumes.
pub fn worth_listing(mount_point: &str, file_system: &str, read_only: bool) -> bool {
    const SYSTEM_FS: [&str; 10] = ["tmpfs", "devtmpfs", "overlay", "squashfs", "proc", "sysfs", "devfs", "autofs", "efivarfs", "ramfs"];
    const SYSTEM_MOUNTS: [&str; 7] = ["/System/Volumes/", "/private/var/vm", "/boot", "/snap/", "/proc", "/sys", "/dev"];
    if read_only || SYSTEM_FS.contains(&file_system.to_ascii_lowercase().as_str()) {
        return false;
    }
    if mount_point.starts_with("/run/") && !mount_point.starts_with("/run/media/") {
        return false;
    }
    !SYSTEM_MOUNTS.iter().any(|m| mount_point.starts_with(m))
}

/// Every drive worth offering, plugged-in ones first, then by name.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn list() -> Vec<Drive> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let mut out: Vec<Drive> = disks
        .list()
        .iter()
        .filter_map(|d| {
            let mount_point = d.mount_point().to_string_lossy().into_owned();
            let file_system = d.file_system().to_string_lossy().into_owned();
            worth_listing(&mount_point, &file_system, d.is_read_only()).then(|| Drive {
                name: d.name().to_string_lossy().into_owned(),
                mount_point,
                file_system,
                total_bytes: d.total_space(),
                free_bytes: d.available_space(),
                removable: d.is_removable(),
            })
        })
        .collect();
    out.sort_by(|a, b| b.removable.cmp(&a.removable).then_with(|| a.name.cmp(&b.name)));
    out.dedup_by(|a, b| a.mount_point == b.mount_point);
    out
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn list() -> Vec<Drive> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_and_read_only_volumes_are_left_out() {
        assert!(worth_listing("/Volumes/T7", "apfs", false));
        assert!(worth_listing("/run/media/sam/CARD", "exfat", false));
        assert!(worth_listing("D:\\", "NTFS", false));
        assert!(worth_listing("/", "ext4", false));
        assert!(!worth_listing("/Volumes/Installer", "hfs", true));
        assert!(!worth_listing("/System/Volumes/VM", "apfs", false));
        assert!(!worth_listing("/dev/shm", "tmpfs", false));
        assert!(!worth_listing("/run/user/1000", "ext4", false));
        assert!(!worth_listing("/snap/core/1", "squashfs", false));
    }

    #[test]
    fn listing_the_real_drives_never_panics() {
        let _ = list();
    }
}
