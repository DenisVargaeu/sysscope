use std::collections::HashMap;
use std::ffi::CStr;
use std::fs::{self, File};
use std::io::Read;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::Path;
use std::time::Instant;

use crate::models::network::{InterfaceKind, NetworkInterfaceInfo, NetworkSnapshot};

#[derive(Debug, Clone, Copy)]
struct PrevCounters {
    rx_bytes: u64,
    tx_bytes: u64,
}

/// Stateful collector for Linux network interfaces, speeds, and IP addresses.
pub struct NetworkCollector {
    prev: HashMap<String, PrevCounters>,
    next_prev: HashMap<String, PrevCounters>,
    last_sample: Option<Instant>,
    buf: String,
}

impl NetworkCollector {
    pub fn new() -> Self {
        Self {
            prev: HashMap::with_capacity(8),
            next_prev: HashMap::with_capacity(8),
            last_sample: None,
            buf: String::with_capacity(4096),
        }
    }

    pub fn sample(&mut self) -> NetworkSnapshot {
        let now = Instant::now();
        let elapsed_secs = self
            .last_sample
            .map(|t| now.duration_since(t).as_secs_f64())
            .unwrap_or(0.0);

        self.buf.clear();
        let Ok(mut file) = File::open("/proc/net/dev") else {
            return NetworkSnapshot::default();
        };
        if file.read_to_string(&mut self.buf).is_err() {
            return NetworkSnapshot::default();
        }

        let ip_map = collect_interface_ips();
        let mut interfaces = Vec::with_capacity(self.prev.len().max(8));
        self.next_prev.clear();

        let mut total_rx_rate = 0.0;
        let mut total_tx_rate = 0.0;
        let mut total_rx_bytes = 0u64;
        let mut total_tx_bytes = 0u64;

        for line in self.buf.lines().skip(2) {
            let Some((iface_part, stats_part)) = line.split_once(':') else {
                continue;
            };
            let name = iface_part.trim().to_string();
            if name.is_empty() {
                continue;
            }

            // Parse `/proc/net/dev` counters in a single zero-allocation iterator pass.
            let mut it = stats_part.split_whitespace().filter_map(|s| s.parse::<u64>().ok());
            let Some(rx_bytes) = it.next() else { continue };
            let Some(rx_packets) = it.next() else { continue };
            let Some(rx_errors) = it.next() else { continue };
            // Skip rx_drop(3), fifo(4), frame(5), compressed(6), multicast(7) -> tx_bytes(8)
            let Some(tx_bytes) = it.nth(5) else { continue };
            let Some(tx_packets) = it.next() else { continue };
            let Some(tx_errors) = it.next() else { continue };

            let (rx_rate, tx_rate) = if elapsed_secs > 0.05 {
                if let Some(prev) = self.prev.get(&name) {
                    let drx = rx_bytes.saturating_sub(prev.rx_bytes) as f64 / elapsed_secs;
                    let dtx = tx_bytes.saturating_sub(prev.tx_bytes) as f64 / elapsed_secs;
                    (drx, dtx)
                } else {
                    (0.0, 0.0)
                }
            } else {
                (0.0, 0.0)
            };

            self.next_prev
                .insert(name.clone(), PrevCounters { rx_bytes, tx_bytes });

            let sys_dir = format!("/sys/class/net/{name}");
            let sys_path = Path::new(&sys_dir);
            let kind = classify_interface(&name, sys_path);
            let operstate = read_trimmed(&sys_path.join("operstate"))
                .unwrap_or_else(|| "unknown".to_string());
            let is_up = operstate == "up" || (kind == InterfaceKind::Loopback && operstate != "down");

            let mac_address = read_trimmed(&sys_path.join("address"))
                .filter(|m| m != "00:00:00:00:00:00");
            let mtu = read_trimmed(&sys_path.join("mtu")).and_then(|s| s.parse().ok());
            let speed_mbps = read_trimmed(&sys_path.join("speed"))
                .and_then(|s| s.parse::<i64>().ok())
                .filter(|&v| v > 0)
                .map(|v| v as u64);

            let (ipv4_addrs, ipv6_addrs) = ip_map.get(&name).cloned().unwrap_or_default();

            if kind != InterfaceKind::Loopback {
                total_rx_rate += rx_rate;
                total_tx_rate += tx_rate;
                total_rx_bytes = total_rx_bytes.saturating_add(rx_bytes);
                total_tx_bytes = total_tx_bytes.saturating_add(tx_bytes);
            }

            interfaces.push(NetworkInterfaceInfo {
                name,
                kind,
                is_up,
                operstate,
                mac_address,
                ipv4_addrs,
                ipv6_addrs,
                mtu,
                speed_mbps,
                rx_bytes,
                tx_bytes,
                rx_packets,
                tx_packets,
                rx_errors,
                tx_errors,
                rx_bytes_per_sec: rx_rate,
                tx_bytes_per_sec: tx_rate,
            });
        }

        // Order: physical active interfaces first, then other active, then inactive, loopback last.
        interfaces.sort_by_key(|i| {
            let group = match (i.kind, i.is_up) {
                (InterfaceKind::Wifi | InterfaceKind::Ethernet, true) => 0,
                (InterfaceKind::Wifi | InterfaceKind::Ethernet, false) => 1,
                (InterfaceKind::Loopback, _) => 4,
                (_, true) => 2,
                (_, false) => 3,
            };
            (group, i.name.clone())
        });

        std::mem::swap(&mut self.prev, &mut self.next_prev);
        self.last_sample = Some(now);

        NetworkSnapshot {
            interfaces,
            total_rx_bytes_per_sec: total_rx_rate,
            total_tx_bytes_per_sec: total_tx_rate,
            total_rx_bytes,
            total_tx_bytes,
        }
    }
}

fn classify_interface(name: &str, sys_path: &Path) -> InterfaceKind {
    if name == "lo" {
        return InterfaceKind::Loopback;
    }
    if sys_path.join("wireless").exists() || sys_path.join("phy80211").exists() {
        return InterfaceKind::Wifi;
    }
    if sys_path.join("bridge").exists()
        || name.starts_with("br")
        || name.starts_with("docker")
        || name.starts_with("virbr")
    {
        return InterfaceKind::Bridge;
    }
    if sys_path.join("device").exists() {
        return InterfaceKind::Ethernet;
    }
    if name.starts_with("veth")
        || name.starts_with("tun")
        || name.starts_with("tap")
        || name.starts_with("wg")
        || name.starts_with("tailscale")
    {
        return InterfaceKind::Virtual;
    }
    InterfaceKind::Other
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

/// Query IPv4 and IPv6 addresses for every interface using `libc::getifaddrs`.
fn collect_interface_ips() -> HashMap<String, (Vec<String>, Vec<String>)> {
    let mut map: HashMap<String, (Vec<String>, Vec<String>)> = HashMap::new();
    let mut ifap: *mut libc::ifaddrs = std::ptr::null_mut();

    let rc = unsafe { libc::getifaddrs(&mut ifap) };
    if rc != 0 || ifap.is_null() {
        return map;
    }

    let mut cur = ifap;
    while !cur.is_null() {
        unsafe {
            let ifa = &*cur;
            if !ifa.ifa_name.is_null() && !ifa.ifa_addr.is_null() {
                let name = CStr::from_ptr(ifa.ifa_name).to_string_lossy().into_owned();
                let family = (*ifa.ifa_addr).sa_family as i32;
                let entry = map.entry(name).or_default();

                if family == libc::AF_INET {
                    let sin = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                    let ip = Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr)).to_string();
                    if !entry.0.contains(&ip) {
                        entry.0.push(ip);
                    }
                } else if family == libc::AF_INET6 {
                    let sin6 = &*(ifa.ifa_addr as *const libc::sockaddr_in6);
                    let ip = Ipv6Addr::from(sin6.sin6_addr.s6_addr).to_string();
                    if !entry.1.contains(&ip) {
                        entry.1.push(ip);
                    }
                }
            }
            cur = (*cur).ifa_next;
        }
    }

    unsafe { libc::freeifaddrs(ifap) };
    map
}
