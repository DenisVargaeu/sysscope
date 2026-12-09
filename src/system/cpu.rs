use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::models::cpu::{CoreSnapshot, CpuSnapshot, CpuStaticInfo};

/// Raw jiffies parsed from a `cpu` / `cpuN` line in `/proc/stat`.
#[derive(Debug, Clone, Copy, Default)]
struct CpuTimes {
    user: u64,
    nice: u64,
    system: u64,
    idle: u64,
    iowait: u64,
    irq: u64,
    softirq: u64,
    steal: u64,
}

impl CpuTimes {
    fn total(self) -> u64 {
        self.user
            .saturating_add(self.nice)
            .saturating_add(self.system)
            .saturating_add(self.idle)
            .saturating_add(self.iowait)
            .saturating_add(self.irq)
            .saturating_add(self.softirq)
            .saturating_add(self.steal)
    }

    fn active(self) -> u64 {
        self.total()
            .saturating_sub(self.idle)
            .saturating_sub(self.iowait)
    }
}

/// Discovered sysfs temperature sensor path and label.
#[derive(Debug, Clone)]
struct TempSensor {
    path: PathBuf,
    source: String,
}

/// Stateful CPU metrics collector backed by `/proc/stat`, `/proc/loadavg`, `cpufreq`, and `hwmon`.
/// Caches sysfs paths and reuses read buffers to keep per-tick overhead minimal.
pub struct CpuCollector {
    prev_total: Option<CpuTimes>,
    prev_cores: Vec<CpuTimes>,
    cur_cores: Vec<CpuTimes>,
    freq_paths: Vec<Option<PathBuf>>,
    temp_sensor: Option<TempSensor>,
    buf: String,
    small_buf: String,
    last_total_ticks: u64,
}

impl CpuCollector {
    pub fn new() -> Self {
        let logical = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(16);
        let freq_paths = (0..logical)
            .map(|i| {
                let p = PathBuf::from(format!(
                    "/sys/devices/system/cpu/cpu{i}/cpufreq/scaling_cur_freq"
                ));
                p.exists().then_some(p)
            })
            .collect();

        Self {
            prev_total: None,
            prev_cores: Vec::with_capacity(logical),
            cur_cores: Vec::with_capacity(logical),
            freq_paths,
            temp_sensor: discover_cpu_temp_sensor(),
            buf: String::with_capacity(8192),
            small_buf: String::with_capacity(64),
            last_total_ticks: 0,
        }
    }

    /// Total CPU ticks from the most recent `/proc/stat` sample (used for process CPU%).
    pub fn last_total_ticks(&self) -> u64 {
        self.last_total_ticks
    }

    /// Collect static CPU metadata once at startup.
    pub fn read_static_info() -> CpuStaticInfo {
        let mut model_name = String::new();
        let mut vendor = String::new();
        let mut cache_size = None;
        let mut logical_cores = 0usize;
        let mut physical_ids: HashSet<(String, String)> = HashSet::new();
        let mut current_phys_id = String::new();
        let mut current_core_id = String::new();
        let mut cpu_cores_field: Option<usize> = None;

        if let Ok(content) = fs::read_to_string("/proc/cpuinfo") {
            for line in content.lines() {
                if line.trim().is_empty() {
                    if !current_core_id.is_empty() {
                        physical_ids.insert((current_phys_id.clone(), current_core_id.clone()));
                    }
                    current_phys_id.clear();
                    current_core_id.clear();
                    continue;
                }
                if let Some((key, val)) = line.split_once(':') {
                    let key = key.trim();
                    let val = val.trim();
                    match key {
                        "processor" => logical_cores += 1,
                        "model name" | "Hardware" | "Processor" if model_name.is_empty() => {
                            model_name = val.to_string();
                        }
                        "vendor_id" if vendor.is_empty() => {
                            vendor = val.to_string();
                        }
                        "cache size" if cache_size.is_none() => {
                            cache_size = Some(val.to_string());
                        }
                        "physical id" => current_phys_id = val.to_string(),
                        "core id" => current_core_id = val.to_string(),
                        "cpu cores" if cpu_cores_field.is_none() => {
                            cpu_cores_field = val.parse().ok();
                        }
                        _ => {}
                    }
                }
            }
            if !current_core_id.is_empty() {
                physical_ids.insert((current_phys_id, current_core_id));
            }
        }

        if logical_cores == 0 {
            logical_cores = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1);
        }

        let physical_cores = if !physical_ids.is_empty() {
            physical_ids.len()
        } else {
            cpu_cores_field.unwrap_or(logical_cores)
        };

        if model_name.is_empty() {
            model_name = format!("{} Processor", std::env::consts::ARCH);
        }

        let min_freq_mhz = read_khz_as_mhz_path(Path::new(
            "/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_min_freq",
        ));
        let max_freq_mhz = read_khz_as_mhz_path(Path::new(
            "/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq",
        ));

        CpuStaticInfo {
            model_name,
            vendor,
            architecture: std::env::consts::ARCH.to_string(),
            physical_cores,
            logical_cores,
            cache_size,
            min_freq_mhz,
            max_freq_mhz,
        }
    }

    /// Sample live CPU utilization, per-core frequencies, load average, and temperature.
    pub fn sample(&mut self) -> CpuSnapshot {
        self.buf.clear();
        self.cur_cores.clear();
        let mut total_times = CpuTimes::default();
        let mut procs_running = 0u32;

        if let Ok(mut file) = File::open("/proc/stat") {
            let _ = file.read_to_string(&mut self.buf);
            for line in self.buf.lines() {
                if let Some(rest) = line.strip_prefix("cpu ") {
                    total_times = parse_cpu_times(rest);
                } else if line.starts_with("cpu") {
                    if let Some((tag, rest)) = line.split_once(' ') {
                        if tag[3..].as_bytes().iter().all(|b| b.is_ascii_digit()) {
                            self.cur_cores.push(parse_cpu_times(rest));
                        }
                    }
                } else if let Some(rest) = line.strip_prefix("procs_running ") {
                    procs_running = rest.trim().parse().unwrap_or(0);
                }
            }
        }

        self.last_total_ticks = total_times.total();

        let (total_usage, user_percent, system_percent, iowait_percent) =
            if let Some(prev) = self.prev_total {
                compute_percentages(prev, total_times)
            } else {
                (0.0, 0.0, 0.0, 0.0)
            };

        let core_count = self.cur_cores.len();
        let mut cores = Vec::with_capacity(core_count);
        let mut freq_sum = 0.0;
        let mut freq_count = 0usize;

        for idx in 0..core_count {
            let cur = self.cur_cores[idx];
            let usage = self
                .prev_cores
                .get(idx)
                .map(|prev| compute_percentages(*prev, cur).0)
                .unwrap_or(0.0);

            let freq_mhz = self
                .freq_paths
                .get(idx)
                .and_then(|opt| opt.as_deref())
                .and_then(|p| read_khz_into(&mut self.small_buf, p));

            if let Some(f) = freq_mhz {
                freq_sum += f;
                freq_count += 1;
            }

            cores.push(CoreSnapshot {
                id: idx,
                usage_percent: usage,
                freq_mhz,
            });
        }

        let avg_freq_mhz = if freq_count > 0 {
            Some(freq_sum / freq_count as f64)
        } else {
            read_cpuinfo_fallback_freq()
        };

        self.prev_total = Some(total_times);
        std::mem::swap(&mut self.prev_cores, &mut self.cur_cores);

        let (load_avg, running_from_load, total_tasks) = read_loadavg(&mut self.small_buf);
        if procs_running == 0 {
            procs_running = running_from_load;
        }

        let (temperature_c, temp_source) = match &self.temp_sensor {
            Some(sensor) => (
                read_temp_into(&mut self.small_buf, &sensor.path),
                Some(sensor.source.clone()),
            ),
            None => (None, None),
        };

        CpuSnapshot {
            total_usage,
            user_percent,
            system_percent,
            iowait_percent,
            cores,
            avg_freq_mhz,
            temperature_c,
            temp_source,
            load_avg,
            processes_running: procs_running,
            processes_total: total_tasks,
        }
    }
}

fn parse_cpu_times(rest: &str) -> CpuTimes {
    let mut parts = rest.split_whitespace().filter_map(|s| s.parse::<u64>().ok());
    CpuTimes {
        user: parts.next().unwrap_or(0),
        nice: parts.next().unwrap_or(0),
        system: parts.next().unwrap_or(0),
        idle: parts.next().unwrap_or(0),
        iowait: parts.next().unwrap_or(0),
        irq: parts.next().unwrap_or(0),
        softirq: parts.next().unwrap_or(0),
        steal: parts.next().unwrap_or(0),
    }
}

fn compute_percentages(prev: CpuTimes, cur: CpuTimes) -> (f64, f64, f64, f64) {
    let total_delta = cur.total().saturating_sub(prev.total());
    if total_delta == 0 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let denom = total_delta as f64;
    let active_delta = cur.active().saturating_sub(prev.active()) as f64;
    let user_delta = cur
        .user
        .saturating_add(cur.nice)
        .saturating_sub(prev.user.saturating_add(prev.nice)) as f64;
    let sys_delta = cur
        .system
        .saturating_add(cur.irq)
        .saturating_add(cur.softirq)
        .saturating_sub(
            prev.system
                .saturating_add(prev.irq)
                .saturating_add(prev.softirq),
        ) as f64;
    let iowait_delta = cur.iowait.saturating_sub(prev.iowait) as f64;

    (
        (active_delta / denom * 100.0).clamp(0.0, 100.0),
        (user_delta / denom * 100.0).clamp(0.0, 100.0),
        (sys_delta / denom * 100.0).clamp(0.0, 100.0),
        (iowait_delta / denom * 100.0).clamp(0.0, 100.0),
    )
}

fn read_khz_into(buf: &mut String, path: &Path) -> Option<f64> {
    buf.clear();
    let mut file = File::open(path).ok()?;
    file.read_to_string(buf).ok()?;
    let khz: f64 = buf.trim().parse().ok()?;
    (khz > 0.0).then_some(khz / 1000.0)
}

fn read_khz_as_mhz_path(path: &Path) -> Option<f64> {
    let mut buf = String::with_capacity(32);
    read_khz_into(&mut buf, path)
}

fn read_cpuinfo_fallback_freq() -> Option<f64> {
    let content = fs::read_to_string("/proc/cpuinfo").ok()?;
    let mut sum = 0.0;
    let mut count = 0usize;
    for line in content.lines() {
        if let Some((key, val)) = line.split_once(':') {
            if key.trim() == "cpu MHz" {
                if let Ok(mhz) = val.trim().parse::<f64>() {
                    sum += mhz;
                    count += 1;
                }
            }
        }
    }
    if count > 0 {
        Some(sum / count as f64)
    } else {
        None
    }
}

fn read_loadavg(buf: &mut String) -> ([f64; 3], u32, u32) {
    buf.clear();
    let Ok(mut file) = File::open("/proc/loadavg") else {
        return ([0.0; 3], 0, 0);
    };
    if file.read_to_string(buf).is_err() {
        return ([0.0; 3], 0, 0);
    }
    let mut parts = buf.split_whitespace();
    let l1 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let l5 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let l15 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let (running, total) = parts
        .next()
        .and_then(|s| s.split_once('/'))
        .map(|(r, t)| (r.parse().unwrap_or(0), t.parse().unwrap_or(0)))
        .unwrap_or((0, 0));
    ([l1, l5, l15], running, total)
}

fn read_temp_into(buf: &mut String, path: &Path) -> Option<f64> {
    buf.clear();
    let mut file = File::open(path).ok()?;
    file.read_to_string(buf).ok()?;
    let val: f64 = buf.trim().parse().ok()?;
    let c = if val > 200.0 { val / 1000.0 } else { val };
    (0.0..=150.0).contains(&c).then_some(c)
}

fn read_temp_c(path: &Path) -> Option<f64> {
    let mut buf = String::with_capacity(32);
    read_temp_into(&mut buf, path)
}

/// Locate the most accurate CPU temperature sensor under `/sys/class/hwmon` or `/sys/class/thermal`.
fn discover_cpu_temp_sensor() -> Option<TempSensor> {
    const PRIORITY_DRIVERS: &[&str] = &[
        "coretemp",
        "k10temp",
        "zenpower",
        "cpu_thermal",
        "x86_pkg_temp",
        "acpitz",
        "thinkpad",
        "dell_smm",
    ];

    let mut best: Option<(usize, TempSensor)> = None;

    if let Ok(entries) = fs::read_dir("/sys/class/hwmon") {
        for entry in entries.flatten() {
            let dir = entry.path();
            let Ok(name_raw) = fs::read_to_string(dir.join("name")) else {
                continue;
            };
            let driver = name_raw.trim();
            let Some(prio) = PRIORITY_DRIVERS.iter().position(|&d| d == driver) else {
                continue;
            };

            if let Some(input_path) = pick_best_hwmon_temp(&dir) {
                if read_temp_c(&input_path).is_some() {
                    let replace = best.as_ref().is_none_or(|(bp, _)| prio < *bp);
                    if replace {
                        best = Some((
                            prio,
                            TempSensor {
                                path: input_path,
                                source: driver.to_string(),
                            },
                        ));
                    }
                }
            }
        }
    }

    if let Some((_, sensor)) = best {
        return Some(sensor);
    }

    // Fallback to `/sys/class/thermal/thermal_zone*`
    if let Ok(entries) = fs::read_dir("/sys/class/thermal") {
        for entry in entries.flatten() {
            let dir = entry.path();
            let fname = entry.file_name();
            if !fname.to_string_lossy().starts_with("thermal_zone") {
                continue;
            }
            let ztype = fs::read_to_string(dir.join("type"))
                .unwrap_or_default()
                .trim()
                .to_string();
            let temp_path = dir.join("temp");
            if read_temp_c(&temp_path).is_some()
                && (ztype.contains("pkg")
                    || ztype.contains("CPU")
                    || ztype.contains("cpu")
                    || ztype == "acpitz")
            {
                return Some(TempSensor {
                    path: temp_path,
                    source: ztype,
                });
            }
        }
    }

    None
}

fn pick_best_hwmon_temp(dir: &Path) -> Option<PathBuf> {
    let mut fallback: Option<PathBuf> = None;
    for idx in 1..=12 {
        let input = dir.join(format!("temp{idx}_input"));
        if !input.exists() {
            continue;
        }
        if fallback.is_none() {
            fallback = Some(input.clone());
        }
        let label_path = dir.join(format!("temp{idx}_label"));
        if let Ok(label) = fs::read_to_string(label_path) {
            let l = label.trim().to_ascii_lowercase();
            if l.contains("package") || l == "tctl" || l == "tdie" || l.contains("cpu") {
                return Some(input);
            }
        }
    }
    fallback
}
