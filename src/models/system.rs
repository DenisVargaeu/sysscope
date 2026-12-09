use std::sync::Arc;

use crate::models::cpu::{CpuSnapshot, CpuStaticInfo};
use crate::models::memory::MemorySnapshot;
use crate::models::network::NetworkSnapshot;
use crate::models::process::ProcessInfo;
use crate::models::storage::StorageSnapshot;

/// Information about a detected GPU device.
#[derive(Debug, Clone)]
pub struct GpuInfo {
    pub name: String,
    pub vendor: String,
    pub driver: Option<String>,
    pub pci_slot: Option<String>,
}

/// Static hardware and operating system metadata collected at startup.
#[derive(Debug, Clone, Default)]
pub struct SystemStaticInfo {
    pub hostname: String,
    pub os_name: String,
    pub os_pretty_name: String,
    pub kernel_version: String,
    pub architecture: String,
    pub cpu: CpuStaticInfo,
    pub gpus: Vec<GpuInfo>,
    pub board_vendor: Option<String>,
    pub board_name: Option<String>,
    pub product_name: Option<String>,
    pub bios_version: Option<String>,
    pub total_memory_bytes: u64,
}

/// Complete live telemetry snapshot produced by the background monitor worker.
#[derive(Debug, Clone, Default)]
pub struct SystemSnapshot {
    pub uptime_secs: u64,
    pub cpu: CpuSnapshot,
    pub memory: MemorySnapshot,
    pub processes: Vec<ProcessInfo>,
    pub storage: Arc<StorageSnapshot>,
    pub network: NetworkSnapshot,
}
