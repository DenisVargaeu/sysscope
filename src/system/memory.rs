use std::fs::File;
use std::io::Read;

use crate::models::memory::MemorySnapshot;

/// Parses `/proc/meminfo` with a reusable buffer to avoid per-tick heap allocations.
pub struct MemoryCollector {
    buf: String,
}

impl MemoryCollector {
    pub fn new() -> Self {
        Self {
            buf: String::with_capacity(4096),
        }
    }

    pub fn sample(&mut self) -> MemorySnapshot {
        self.buf.clear();
        let Ok(mut file) = File::open("/proc/meminfo") else {
            return MemorySnapshot::default();
        };
        if file.read_to_string(&mut self.buf).is_err() {
            return MemorySnapshot::default();
        }

        let mut mem_total = 0u64;
        let mut mem_free = 0u64;
        let mut mem_available = 0u64;
        let mut buffers = 0u64;
        let mut cached = 0u64;
        let mut sreclaimable = 0u64;
        let mut shmem = 0u64;
        let mut swap_total = 0u64;
        let mut swap_free = 0u64;
        let mut has_available = false;

        for line in self.buf.lines() {
            let Some((key, rest)) = line.split_once(':') else {
                continue;
            };
            let val_kib: u64 = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let bytes = val_kib.saturating_mul(1024);

            match key {
                "MemTotal" => mem_total = bytes,
                "MemFree" => mem_free = bytes,
                "MemAvailable" => {
                    mem_available = bytes;
                    has_available = true;
                }
                "Buffers" => buffers = bytes,
                "Cached" => cached = bytes,
                "SReclaimable" => sreclaimable = bytes,
                "Shmem" => shmem = bytes,
                "SwapTotal" => swap_total = bytes,
                "SwapFree" => swap_free = bytes,
                _ => {}
            }
        }

        let total_cached = cached.saturating_add(sreclaimable).saturating_sub(shmem);
        let available = if has_available {
            mem_available
        } else {
            mem_free.saturating_add(buffers).saturating_add(total_cached)
        };
        let used = mem_total.saturating_sub(available);
        let swap_used = swap_total.saturating_sub(swap_free);

        MemorySnapshot {
            total_bytes: mem_total,
            used_bytes: used,
            available_bytes: available,
            free_bytes: mem_free,
            cached_bytes: total_cached,
            buffers_bytes: buffers,
            swap_total_bytes: swap_total,
            swap_used_bytes: swap_used,
            swap_free_bytes: swap_free,
        }
    }
}
