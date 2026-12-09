/// Hardware classification of a Linux block device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    Nvme,
    Ssd,
    Hdd,
    Removable,
    Virtual,
    Unknown,
}

impl DeviceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Nvme => "NVMe SSD",
            Self::Ssd => "SSD",
            Self::Hdd => "HDD",
            Self::Removable => "Removable",
            Self::Virtual => "Virtual",
            Self::Unknown => "Storage",
        }
    }
}

/// Physical or logical block device discovered under `/sys/block`.
#[derive(Debug, Clone)]
pub struct BlockDeviceInfo {
    pub name: String,
    pub model: String,
    pub vendor: String,
    pub size_bytes: u64,
    pub kind: DeviceKind,
    pub removable: bool,
    pub partitions: Vec<String>,
}

/// Mounted filesystem information gathered from `/proc/mounts` and `statvfs`.
#[derive(Debug, Clone)]
pub struct MountInfo {
    pub device: String,
    pub mount_point: String,
    pub fs_type: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub read_only: bool,
}

impl MountInfo {
    pub fn used_percent(&self) -> f64 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        (self.used_bytes as f64 / self.total_bytes as f64 * 100.0).clamp(0.0, 100.0)
    }
}

/// Combined storage devices and filesystem mount usage snapshot.
#[derive(Debug, Clone, Default)]
pub struct StorageSnapshot {
    pub block_devices: Vec<BlockDeviceInfo>,
    pub mounts: Vec<MountInfo>,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
}

impl StorageSnapshot {
    pub fn used_percent(&self) -> f64 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        (self.used_bytes as f64 / self.total_bytes as f64 * 100.0).clamp(0.0, 100.0)
    }
}
