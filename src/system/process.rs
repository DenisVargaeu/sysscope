use std::collections::HashMap;
use std::ffi::CStr;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::MetadataExt;

use crate::models::process::{ProcessInfo, ProcessSignal, ProcessState};

/// High-throughput Linux process collector with zero-allocation `/proc/<pid>/stat` parsing,
/// reusable I/O buffers, and `(pid, starttime)` command-line caching to minimize syscalls.
pub struct ProcessCollector {
    prev_proc_ticks: HashMap<i32, u64>,
    next_proc_ticks: HashMap<i32, u64>,
    /// Cache of `cmdline` keyed by `(pid, starttime_jiffies)` to avoid hundreds of redundant
    /// `/proc/<pid>/cmdline` syscalls per tick for long-lived processes.
    cmdline_cache: HashMap<(i32, u64), String>,
    uid_cache: HashMap<u32, String>,
    page_size: u64,
    prev_total_cpu_ticks: u64,
    stat_buf: String,
    io_buf: String,
    cmd_buf: Vec<u8>,
    path_buf: String,
}

impl ProcessCollector {
    pub fn new() -> Self {
        let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        let page_size = if page_size > 0 { page_size as u64 } else { 4096 };
        Self {
            prev_proc_ticks: HashMap::with_capacity(512),
            next_proc_ticks: HashMap::with_capacity(512),
            cmdline_cache: HashMap::with_capacity(512),
            uid_cache: HashMap::with_capacity(32),
            page_size,
            prev_total_cpu_ticks: 0,
            stat_buf: String::with_capacity(1024),
            io_buf: String::with_capacity(512),
            cmd_buf: Vec::with_capacity(512),
            path_buf: String::with_capacity(64),
        }
    }

    /// Scan `/proc` and compute live CPU and memory usage for all visible processes.
    pub fn sample(&mut self, total_cpu_ticks: u64, total_memory_bytes: u64) -> Vec<ProcessInfo> {
        let delta_total = total_cpu_ticks.saturating_sub(self.prev_total_cpu_ticks);
        self.next_proc_ticks.clear();
        let mut processes: Vec<ProcessInfo> = Vec::with_capacity(self.prev_proc_ticks.len().max(256));

        let Ok(entries) = fs::read_dir("/proc") else {
            return processes;
        };

        for entry in entries.flatten() {
            let fname = entry.file_name();
            let Some(name_str) = fname.to_str() else {
                continue;
            };
            // Fast ASCII digit pre-check avoids unnecessary parse work on non-PID `/proc` entries.
            if !name_str.as_bytes().iter().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let Ok(pid) = name_str.parse::<i32>() else {
                continue;
            };

            // Read `/proc/<pid>/stat` and fetch UID from its metadata in one shot.
            self.path_buf.clear();
            let _ = write!(&mut self.path_buf, "/proc/{pid}/stat");
            let Ok(mut stat_file) = File::open(&self.path_buf) else {
                continue;
            };
            let uid = match stat_file.metadata() {
                Ok(m) => m.uid(),
                Err(_) => continue,
            };

            self.stat_buf.clear();
            if stat_file.read_to_string(&mut self.stat_buf).is_err() {
                continue;
            }

            let Some(open_paren) = self.stat_buf.find('(') else {
                continue;
            };
            let Some(close_paren) = self.stat_buf.rfind(')') else {
                continue;
            };
            if close_paren <= open_paren || close_paren + 2 > self.stat_buf.len() {
                continue;
            }

            // Parse fields after `)` in a single zero-allocation iterator pass.
            let rest = &self.stat_buf[close_paren + 2..];
            let mut it = rest.split_whitespace();
            let state_char = match it.next().and_then(|s| s.chars().next()) {
                Some(c) => c,
                None => continue,
            };
            let ppid: i32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            // Skip fields 2..=10 (9 fields) to reach field 11 (utime)
            let utime: u64 = it.nth(9).and_then(|s| s.parse().ok()).unwrap_or(0);
            let stime: u64 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            // Skip cutime(13), cstime(14), priority(15) -> nice(16)
            let nice: i32 = it.nth(3).and_then(|s| s.parse().ok()).unwrap_or(0);
            let threads: u32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(1);
            // Skip itrealvalue(18) -> starttime(19)
            let starttime: u64 = it.nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
            let vsize: u64 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let rss_pages: i64 = match it.next().and_then(|s| s.parse().ok()) {
                Some(v) => v,
                None => continue,
            };

            let comm = self.stat_buf[open_paren + 1..close_paren].to_string();
            let proc_ticks = utime.saturating_add(stime);
            self.next_proc_ticks.insert(pid, proc_ticks);

            let cpu_percent = if delta_total > 0 {
                if let Some(&prev) = self.prev_proc_ticks.get(&pid) {
                    let delta_proc = proc_ticks.saturating_sub(prev);
                    ((delta_proc as f64 / delta_total as f64) * 100.0).clamp(0.0, 100.0)
                } else {
                    0.0
                }
            } else {
                0.0
            };

            let memory_bytes = if rss_pages > 0 {
                (rss_pages as u64).saturating_mul(self.page_size)
            } else {
                0
            };
            let memory_percent = if total_memory_bytes > 0 {
                (memory_bytes as f64 / total_memory_bytes as f64 * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            };

            let cmdline = self.get_or_read_cmdline(pid, starttime, &comm);
            let (read_bytes, write_bytes) = self.read_proc_io(pid);
            let user = self.resolve_username(uid);

            processes.push(ProcessInfo {
                pid,
                ppid,
                name: comm,
                cmdline,
                user,
                uid,
                state: ProcessState::from_char(state_char),
                cpu_percent,
                memory_bytes,
                memory_percent,
                virtual_bytes: vsize,
                threads,
                nice,
                read_bytes,
                write_bytes,
            });
        }

        // Evict exited PIDs from the cmdline cache so memory stays bounded.
        let active = &self.next_proc_ticks;
        self.cmdline_cache.retain(|(pid, _), _| active.contains_key(pid));

        std::mem::swap(&mut self.prev_proc_ticks, &mut self.next_proc_ticks);
        self.prev_total_cpu_ticks = total_cpu_ticks;
        processes
    }

    fn get_or_read_cmdline(&mut self, pid: i32, starttime: u64, fallback_comm: &str) -> String {
        if let Some(cached) = self.cmdline_cache.get(&(pid, starttime)) {
            return cached.clone();
        }

        self.path_buf.clear();
        let _ = write!(&mut self.path_buf, "/proc/{pid}/cmdline");
        self.cmd_buf.clear();

        let cmd = if let Ok(mut file) = File::open(&self.path_buf) {
            if file.read_to_end(&mut self.cmd_buf).is_ok() && !self.cmd_buf.is_empty() {
                while self.cmd_buf.last() == Some(&0) {
                    self.cmd_buf.pop();
                }
                if !self.cmd_buf.is_empty() {
                    let mut s = String::with_capacity(self.cmd_buf.len());
                    for &b in &self.cmd_buf {
                        if b == 0 {
                            s.push(' ');
                        } else if b.is_ascii_graphic() || b == b' ' {
                            s.push(b as char);
                        }
                    }
                    if !s.is_empty() {
                        s
                    } else {
                        format!("[{fallback_comm}]")
                    }
                } else {
                    format!("[{fallback_comm}]")
                }
            } else {
                format!("[{fallback_comm}]")
            }
        } else {
            format!("[{fallback_comm}]")
        };

        self.cmdline_cache.insert((pid, starttime), cmd.clone());
        cmd
    }

    fn read_proc_io(&mut self, pid: i32) -> (Option<u64>, Option<u64>) {
        self.path_buf.clear();
        let _ = write!(&mut self.path_buf, "/proc/{pid}/io");
        let Ok(mut file) = File::open(&self.path_buf) else {
            return (None, None);
        };
        self.io_buf.clear();
        if file.read_to_string(&mut self.io_buf).is_err() {
            return (None, None);
        }
        let mut read_b = None;
        let mut write_b = None;
        for line in self.io_buf.lines() {
            if let Some(v) = line.strip_prefix("read_bytes:") {
                read_b = v.trim().parse().ok();
            } else if let Some(v) = line.strip_prefix("write_bytes:") {
                write_b = v.trim().parse().ok();
            }
        }
        (read_b, write_b)
    }

    fn resolve_username(&mut self, uid: u32) -> String {
        if let Some(name) = self.uid_cache.get(&uid) {
            return name.clone();
        }
        let name = unsafe {
            let pw = libc::getpwuid(uid as libc::uid_t);
            if !pw.is_null() && !(*pw).pw_name.is_null() {
                CStr::from_ptr((*pw).pw_name)
                    .to_string_lossy()
                    .into_owned()
            } else {
                uid.to_string()
            }
        };
        self.uid_cache.insert(uid, name.clone());
        name
    }
}

/// Safely send a POSIX signal to a running process, preventing signals to PID 1 or SysScope itself.
pub fn send_process_signal(pid: i32, signal: ProcessSignal) -> Result<(), String> {
    if pid <= 1 {
        return Err("Refusing to signal system init process (PID <= 1).".to_string());
    }
    let self_pid = std::process::id() as i32;
    if pid == self_pid {
        return Err("Refusing to signal SysScope itself.".to_string());
    }

    let ret = unsafe { libc::kill(pid as libc::pid_t, signal.as_libc_sig()) };
    if ret == 0 {
        Ok(())
    } else {
        let err = std::io::Error::last_os_error();
        let msg = match err.raw_os_error() {
            Some(libc::EPERM) => {
                "Permission denied — this process is owned by another user or requires elevated privileges.".to_string()
            }
            Some(libc::ESRCH) => "Process no longer exists.".to_string(),
            _ => format!("Failed to send signal: {err}"),
        };
        Err(msg)
    }
}
