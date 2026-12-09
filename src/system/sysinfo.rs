use std::fs;
use std::path::Path;
use std::process::Command;

use crate::models::system::{GpuInfo, SystemStaticInfo};
use crate::system::cpu::CpuCollector;
use crate::system::memory::MemoryCollector;

/// Collect static OS, kernel, motherboard, CPU, and GPU details once at startup.
pub fn collect_static_info() -> SystemStaticInfo {
    let (os_name, os_pretty_name) = read_os_release();
    let hostname = read_trimmed(Path::new("/proc/sys/kernel/hostname"))
        .or_else(|| read_trimmed(Path::new("/etc/hostname")))
        .unwrap_or_else(|| "localhost".to_string());
    let kernel_version = read_trimmed(Path::new("/proc/sys/kernel/osrelease"))
        .unwrap_or_else(|| "Linux".to_string());
    let architecture = std::env::consts::ARCH.to_string();
    let cpu = CpuCollector::read_static_info();
    let gpus = detect_gpus();

    let dmi = Path::new("/sys/devices/virtual/dmi/id");
    let board_vendor = read_clean_dmi(&dmi.join("board_vendor"))
        .or_else(|| read_clean_dmi(&dmi.join("sys_vendor")));
    let board_name = read_clean_dmi(&dmi.join("board_name"));
    let product_name = read_clean_dmi(&dmi.join("product_name"));
    let bios_version = read_clean_dmi(&dmi.join("bios_version"));

    let mut mem = MemoryCollector::new();
    let total_memory_bytes = mem.sample().total_bytes;

    SystemStaticInfo {
        hostname,
        os_name,
        os_pretty_name,
        kernel_version,
        architecture,
        cpu,
        gpus,
        board_vendor,
        board_name,
        product_name,
        bios_version,
        total_memory_bytes,
    }
}

/// Read system uptime in whole seconds from `/proc/uptime`.
pub fn read_uptime_secs() -> u64 {
    fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
        .map(|v| v.max(0.0) as u64)
        .unwrap_or(0)
}

fn read_os_release() -> (String, String) {
    let content = fs::read_to_string("/etc/os-release")
        .or_else(|_| fs::read_to_string("/usr/lib/os-release"))
        .unwrap_or_default();

    let mut name = String::new();
    let mut pretty = String::new();

    for line in content.lines() {
        if let Some((k, v)) = line.split_once('=') {
            let val = v.trim().trim_matches('"').to_string();
            match k.trim() {
                "NAME" => name = val,
                "PRETTY_NAME" => pretty = val,
                _ => {}
            }
        }
    }

    if name.is_empty() {
        name = "Linux".to_string();
    }
    if pretty.is_empty() {
        pretty = name.clone();
    }
    (name, pretty)
}

fn detect_gpus() -> Vec<GpuInfo> {
    // First try `/sys/class/drm/card*` for PCI slot + driver + vendor ID, enriched by `lspci` if present.
    let lspci_map = query_lspci_gpus();
    let mut gpus = Vec::new();

    if let Ok(entries) = fs::read_dir("/sys/class/drm") {
        let mut cards: Vec<_> = entries
            .flatten()
            .filter(|e| {
                let n = e.file_name().to_string_lossy().into_owned();
                n.starts_with("card") && !n.contains('-')
            })
            .collect();
        cards.sort_by_key(|e| e.file_name());

        for entry in cards {
            let dev_path = entry.path().join("device");
            if !dev_path.exists() {
                continue;
            }
            let uevent = fs::read_to_string(dev_path.join("uevent")).unwrap_or_default();
            let mut driver = None;
            let mut pci_slot = None;

            for line in uevent.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    match k {
                        "DRIVER" => driver = Some(v.trim().to_string()),
                        "PCI_SLOT_NAME" => pci_slot = Some(v.trim().to_string()),
                        _ => {}
                    }
                }
            }

            let vendor_id = read_trimmed(&dev_path.join("vendor")).unwrap_or_default();
            let device_id = read_trimmed(&dev_path.join("device")).unwrap_or_default();
            let vendor = vendor_from_pci_id(&vendor_id);

            let name = pci_slot
                .as_deref()
                .and_then(|slot| lookup_lspci_name(&lspci_map, slot))
                .unwrap_or_else(|| {
                    if !device_id.is_empty() {
                        format!("{vendor} GPU ({device_id})")
                    } else {
                        format!("{vendor} Graphics")
                    }
                });

            gpus.push(GpuInfo {
                name,
                vendor,
                driver,
                pci_slot,
            });
        }
    }

    // Fallback to raw `lspci` results if `/sys/class/drm` had no PCI entries.
    if gpus.is_empty() {
        for (slot, desc) in lspci_map {
            gpus.push(GpuInfo {
                vendor: guess_vendor_from_name(&desc),
                name: desc,
                driver: None,
                pci_slot: Some(slot),
            });
        }
    }

    gpus
}

fn query_lspci_gpus() -> Vec<(String, String)> {
    let Ok(output) = Command::new("lspci").arg("-D").output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut results = Vec::new();
    for line in stdout.lines() {
        if line.contains("VGA compatible controller:")
            || line.contains("3D controller:")
            || line.contains("Display controller:")
        {
            if let Some((slot, rest)) = line.split_once(' ') {
                if let Some((_, desc)) = rest.split_once(':') {
                    results.push((slot.trim().to_string(), desc.trim().to_string()));
                }
            }
        }
    }
    results
}

fn lookup_lspci_name(map: &[(String, String)], slot: &str) -> Option<String> {
    map.iter()
        .find(|(s, _)| s == slot || s.ends_with(slot))
        .map(|(_, desc)| desc.clone())
}

fn vendor_from_pci_id(id: &str) -> String {
    match id.to_ascii_lowercase().as_str() {
        "0x1002" => "AMD".to_string(),
        "0x10de" => "NVIDIA".to_string(),
        "0x8086" => "Intel".to_string(),
        "0x1af4" => "VirtIO".to_string(),
        "0x15ad" => "VMware".to_string(),
        other if !other.is_empty() => other.to_string(),
        _ => "Unknown".to_string(),
    }
}

fn guess_vendor_from_name(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if lower.contains("amd") || lower.contains("radeon") || lower.contains("ati") {
        "AMD".to_string()
    } else if lower.contains("nvidia") || lower.contains("geforce") || lower.contains("quadro") {
        "NVIDIA".to_string()
    } else if lower.contains("intel") {
        "Intel".to_string()
    } else {
        "Graphics".to_string()
    }
}

fn read_clean_dmi(path: &Path) -> Option<String> {
    let val = read_trimmed(path)?;
    let lower = val.to_ascii_lowercase();
    if lower.contains("to be filled")
        || lower == "default string"
        || lower == "none"
        || lower == "not specified"
    {
        None
    } else {
        Some(val)
    }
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
