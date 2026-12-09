use std::collections::HashSet;
use std::ffi::CString;
use std::fs;
use std::mem::MaybeUninit;
use std::path::Path;

use crate::models::storage::{BlockDeviceInfo, DeviceKind, MountInfo, StorageSnapshot};

/// Filesystem types that represent real or user-meaningful storage rather than kernel pseudo-FS.
const REAL_FS_TYPES: &[&str] = &[
    "ext2", "ext3", "ext4", "btrfs", "xfs", "zfs", "f2fs", "jfs", "reiserfs", "nilfs2",
    "bcachefs", "vfat", "fat32", "msdos", "exfat", "ntfs", "ntfs3", "fuseblk", "hfsplus",
    "apfs", "nfs", "nfs4", "cifs", "smb3", "fuse.sshfs", "sshfs", "fuse.rclone",
];

/// Collect block devices from `/sys/block` and mounted filesystems from `/proc/mounts` + `statvfs`.
pub fn collect_storage() -> StorageSnapshot {
    let block_devices = collect_block_devices();
    let mounts = collect_mounts();

    // Aggregate total/used/available without double-counting bind mounts or btrfs subvolumes
    // sharing the same backing device.
    let mut seen_devices: HashSet<String> = HashSet::new();
    let mut total_bytes = 0u64;
    let mut used_bytes = 0u64;
    let mut available_bytes = 0u64;

    for m in &mounts {
        if seen_devices.insert(m.device.clone()) {
            total_bytes = total_bytes.saturating_add(m.total_bytes);
            used_bytes = used_bytes.saturating_add(m.used_bytes);
            available_bytes = available_bytes.saturating_add(m.available_bytes);
        }
    }

    StorageSnapshot {
        block_devices,
        mounts,
        total_bytes,
        used_bytes,
        available_bytes,
    }
}

fn collect_block_devices() -> Vec<BlockDeviceInfo> {
    let mut devices = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/block") else {
        return devices;
    };

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("zram") {
            continue;
        }

        let dir = entry.path();
        let sectors: u64 = read_trimmed(&dir.join("size"))
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        if sectors == 0 {
            continue;
        }
        let size_bytes = sectors.saturating_mul(512);

        let removable = read_trimmed(&dir.join("removable")).as_deref() == Some("1");
        let rotational = read_trimmed(&dir.join("queue/rotational")).as_deref() == Some("1");

        let model = read_trimmed(&dir.join("device/model")).unwrap_or_else(|| "Generic Drive".to_string());
        let vendor = read_trimmed(&dir.join("device/vendor")).unwrap_or_default();

        let kind = if name.starts_with("nvme") {
            DeviceKind::Nvme
        } else if removable {
            DeviceKind::Removable
        } else if name.starts_with("vd") || name.starts_with("xvd") || name.starts_with("dm-") {
            DeviceKind::Virtual
        } else if rotational {
            DeviceKind::Hdd
        } else {
            DeviceKind::Ssd
        };

        let mut partitions = Vec::new();
        if let Ok(children) = fs::read_dir(&dir) {
            for child in children.flatten() {
                let cname = child.file_name().to_string_lossy().into_owned();
                if cname.starts_with(&name) && child.path().join("partition").exists() {
                    partitions.push(cname);
                }
            }
        }
        partitions.sort();

        devices.push(BlockDeviceInfo {
            name,
            model,
            vendor,
            size_bytes,
            kind,
            removable,
            partitions,
        });
    }

    devices.sort_by(|a, b| a.name.cmp(&b.name));
    devices
}

fn collect_mounts() -> Vec<MountInfo> {
    let mut mounts = Vec::new();
    let Ok(content) = fs::read_to_string("/proc/mounts") else {
        return mounts;
    };

    let mut seen_mount_points: HashSet<String> = HashSet::new();

    for line in content.lines() {
        let mut parts = line.split_whitespace();
        let Some(device) = parts.next() else { continue };
        let Some(raw_mount) = parts.next() else { continue };
        let Some(fs_type) = parts.next() else { continue };
        let options = parts.next().unwrap_or("");

        if !REAL_FS_TYPES.contains(&fs_type) {
            continue;
        }

        let mount_point = unescape_mount_path(raw_mount);
        if !seen_mount_points.insert(mount_point.clone()) {
            continue;
        }

        // Skip internal container/snap bind mounts if empty or pseudo.
        if mount_point.starts_with("/snap/") || mount_point.starts_with("/var/lib/docker/") {
            continue;
        }

        let Some((total_bytes, used_bytes, available_bytes)) = query_statvfs(&mount_point) else {
            continue;
        };
        if total_bytes == 0 {
            continue;
        }

        let read_only = options.split(',').any(|o| o == "ro");

        mounts.push(MountInfo {
            device: device.to_string(),
            mount_point,
            fs_type: fs_type.to_string(),
            total_bytes,
            used_bytes,
            available_bytes,
            read_only,
        });
    }

    mounts.sort_by(|a, b| {
        if a.mount_point == "/" {
            std::cmp::Ordering::Less
        } else if b.mount_point == "/" {
            std::cmp::Ordering::Greater
        } else {
            a.mount_point.cmp(&b.mount_point)
        }
    });

    mounts
}

fn query_statvfs(path: &str) -> Option<(u64, u64, u64)> {
    let c_path = CString::new(path).ok()?;
    let mut stat = MaybeUninit::<libc::statvfs>::uninit();
    let res = unsafe { libc::statvfs(c_path.as_ptr(), stat.as_mut_ptr()) };
    if res != 0 {
        return None;
    }
    let st = unsafe { stat.assume_init() };
    let frag = st.f_frsize as u64;
    let total = (st.f_blocks as u64).saturating_mul(frag);
    let free = (st.f_bfree as u64).saturating_mul(frag);
    let avail = (st.f_bavail as u64).saturating_mul(frag);
    let used = total.saturating_sub(free);
    Some((total, used, avail))
}

fn unescape_mount_path(raw: &str) -> String {
    raw.replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\012", "\n")
        .replace("\\134", "\\")
}

fn read_trimmed(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
