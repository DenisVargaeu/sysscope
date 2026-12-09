use std::collections::VecDeque;
use std::time::{Duration, Instant};

use ratatui::widgets::TableState;

use crate::models::process::{ProcessInfo, ProcessSignal, ProcessSortBy};
use crate::models::system::{SystemSnapshot, SystemStaticInfo};

pub const HISTORY_LEN: usize = 120;

pub const POLL_INTERVALS_MS: &[u64] = &[500, 1000, 2000, 5000];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuiTab {
    Overview,
    Cpu,
    Memory,
    Processes,
    Storage,
    Network,
    System,
}

impl TuiTab {
    pub const ALL: [Self; 7] = [
        Self::Overview,
        Self::Cpu,
        Self::Memory,
        Self::Processes,
        Self::Storage,
        Self::Network,
        Self::System,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Overview => "1 Overview",
            Self::Cpu => "2 CPU",
            Self::Memory => "3 Memory",
            Self::Processes => "4 Processes",
            Self::Storage => "5 Storage",
            Self::Network => "6 Network",
            Self::System => "7 System",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&t| t == self).unwrap_or(0)
    }

    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone)]
pub struct PendingSignal {
    pub pid: i32,
    pub name: String,
    pub user: String,
    pub signal: ProcessSignal,
}

pub struct TuiState {
    pub tab: TuiTab,
    pub static_info: SystemStaticInfo,
    pub snapshot: SystemSnapshot,

    // Rolling histories for live sparklines
    pub cpu_hist: VecDeque<u64>,
    pub mem_hist: VecDeque<u64>,
    pub swap_hist: VecDeque<u64>,
    pub rx_hist: VecDeque<u64>,
    pub tx_hist: VecDeque<u64>,

    // Polling & controls
    pub paused: bool,
    pub poll_idx: usize,

    // Process table state
    pub proc_table_state: TableState,
    pub proc_filter: String,
    pub searching: bool,
    pub proc_sort: ProcessSortBy,
    pub proc_desc: bool,
    pub selected_pid: Option<i32>,
    pub filtered_procs: Vec<ProcessInfo>,
    pub pending_signal: Option<PendingSignal>,

    // Ephemeral toast banner
    pub status_msg: Option<(String, Instant)>,
}

impl TuiState {
    pub fn new(static_info: SystemStaticInfo) -> Self {
        let mut table_state = TableState::default();
        table_state.select(Some(0));

        Self {
            tab: TuiTab::Overview,
            static_info,
            snapshot: SystemSnapshot::default(),
            cpu_hist: VecDeque::from(vec![0; HISTORY_LEN]),
            mem_hist: VecDeque::from(vec![0; HISTORY_LEN]),
            swap_hist: VecDeque::from(vec![0; HISTORY_LEN]),
            rx_hist: VecDeque::from(vec![0; HISTORY_LEN]),
            tx_hist: VecDeque::from(vec![0; HISTORY_LEN]),
            paused: false,
            poll_idx: 1, // 1.0s default
            proc_table_state: table_state,
            proc_filter: String::new(),
            searching: false,
            proc_sort: ProcessSortBy::Cpu,
            proc_desc: true,
            selected_pid: None,
            filtered_procs: Vec::new(),
            pending_signal: None,
            status_msg: None,
        }
    }

    pub fn poll_duration(&self) -> Duration {
        Duration::from_millis(POLL_INTERVALS_MS[self.poll_idx])
    }

    pub fn poll_label(&self) -> String {
        let ms = POLL_INTERVALS_MS[self.poll_idx];
        format!("{:.1}s", ms as f64 / 1000.0)
    }

    pub fn push_snapshot(&mut self, snap: SystemSnapshot) {
        push_ring(&mut self.cpu_hist, snap.cpu.total_usage.round() as u64);
        push_ring(&mut self.mem_hist, snap.memory.used_percent().round() as u64);
        push_ring(&mut self.swap_hist, snap.memory.swap_percent().round() as u64);
        push_ring(&mut self.rx_hist, snap.network.total_rx_bytes_per_sec.round() as u64);
        push_ring(&mut self.tx_hist, snap.network.total_tx_bytes_per_sec.round() as u64);

        self.snapshot = snap;
        self.refresh_filtered_procs();
    }

    pub fn refresh_filtered_procs(&mut self) {
        let q = self.proc_filter.trim().to_ascii_lowercase();
        let mut list: Vec<ProcessInfo> = if q.is_empty() {
            self.snapshot.processes.clone()
        } else {
            self.snapshot
                .processes
                .iter()
                .filter(|p| {
                    p.name.to_ascii_lowercase().contains(&q)
                        || p.user.to_ascii_lowercase().contains(&q)
                        || p.cmdline.to_ascii_lowercase().contains(&q)
                        || p.pid.to_string().contains(&q)
                })
                .cloned()
                .collect()
        };

        list.sort_by(|a, b| {
            let ord = match self.proc_sort {
                ProcessSortBy::Cpu => a
                    .cpu_percent
                    .total_cmp(&b.cpu_percent)
                    .then_with(|| a.memory_bytes.cmp(&b.memory_bytes)),
                ProcessSortBy::Memory => a
                    .memory_bytes
                    .cmp(&b.memory_bytes)
                    .then_with(|| a.cpu_percent.total_cmp(&b.cpu_percent)),
                ProcessSortBy::Pid => a.pid.cmp(&b.pid),
                ProcessSortBy::Name => a
                    .name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase()),
            };
            if self.proc_desc {
                ord.reverse()
            } else {
                ord
            }
        });

        // Preserve selected PID across live refreshes if still present.
        if list.is_empty() {
            self.proc_table_state.select(None);
            self.selected_pid = None;
        } else if let Some(pid) = self.selected_pid {
            if let Some(pos) = list.iter().position(|p| p.pid == pid) {
                self.proc_table_state.select(Some(pos));
            } else {
                let idx = self
                    .proc_table_state
                    .selected()
                    .unwrap_or(0)
                    .min(list.len() - 1);
                self.proc_table_state.select(Some(idx));
                self.selected_pid = Some(list[idx].pid);
            }
        } else {
            self.proc_table_state.select(Some(0));
            self.selected_pid = Some(list[0].pid);
        }

        self.filtered_procs = list;
    }

    pub fn select_proc_delta(&mut self, delta: isize) {
        if self.filtered_procs.is_empty() {
            return;
        }
        let len = self.filtered_procs.len() as isize;
        let cur = self.proc_table_state.selected().unwrap_or(0) as isize;
        let next = (cur + delta).clamp(0, len - 1) as usize;
        self.proc_table_state.select(Some(next));
        self.selected_pid = Some(self.filtered_procs[next].pid);
    }

    pub fn select_proc_first(&mut self) {
        if !self.filtered_procs.is_empty() {
            self.proc_table_state.select(Some(0));
            self.selected_pid = Some(self.filtered_procs[0].pid);
        }
    }

    pub fn select_proc_last(&mut self) {
        if !self.filtered_procs.is_empty() {
            let last = self.filtered_procs.len() - 1;
            self.proc_table_state.select(Some(last));
            self.selected_pid = Some(self.filtered_procs[last].pid);
        }
    }

    pub fn selected_process(&self) -> Option<&ProcessInfo> {
        let idx = self.proc_table_state.selected()?;
        self.filtered_procs.get(idx)
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status_msg = Some((msg.into(), Instant::now()));
    }

    pub fn active_status(&self) -> Option<&str> {
        let (msg, ts) = self.status_msg.as_ref()?;
        if ts.elapsed() < Duration::from_secs(4) {
            Some(msg.as_str())
        } else {
            None
        }
    }
}

fn push_ring(ring: &mut VecDeque<u64>, val: u64) {
    if ring.len() >= HISTORY_LEN {
        ring.pop_front();
    }
    ring.push_back(val);
}
