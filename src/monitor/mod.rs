use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

use crate::models::system::SystemSnapshot;
use crate::system::cpu::CpuCollector;
use crate::system::memory::MemoryCollector;
use crate::system::network::NetworkCollector;
use crate::system::process::ProcessCollector;
use crate::system::storage::collect_storage;
use crate::system::sysinfo::read_uptime_secs;

/// Commands sent from the UI to the background system monitor thread.
#[derive(Debug, Clone)]
pub enum MonitorCommand {
    SetInterval(Duration),
    SetPaused(bool),
    ForceRefresh,
    Shutdown,
}

/// Handle to the background monitoring thread.
pub struct MonitorHandle {
    cmd_tx: mpsc::Sender<MonitorCommand>,
}

impl MonitorHandle {
    pub fn set_interval(&self, interval: Duration) {
        let _ = self.cmd_tx.send(MonitorCommand::SetInterval(interval));
    }

    pub fn set_paused(&self, paused: bool) {
        let _ = self.cmd_tx.send(MonitorCommand::SetPaused(paused));
    }

    pub fn force_refresh(&self) {
        let _ = self.cmd_tx.send(MonitorCommand::ForceRefresh);
    }

    pub fn shutdown(&self) {
        let _ = self.cmd_tx.send(MonitorCommand::Shutdown);
    }
}

impl Drop for MonitorHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Start the asynchronous background polling thread.
///
/// All `/proc`, `/sys`, and `statvfs` I/O executes off the GTK main thread.
/// Snapshots are pushed into a bounded `async_channel` consumed by the GTK main loop.
pub fn start_monitor(
    initial_interval: Duration,
) -> (MonitorHandle, async_channel::Receiver<SystemSnapshot>) {
    let (snap_tx, snap_rx) = async_channel::bounded::<SystemSnapshot>(2);
    let (cmd_tx, cmd_rx) = mpsc::channel::<MonitorCommand>();

    let _ = thread::Builder::new()
        .name("sysscope-monitor".to_string())
        .spawn(move || {
            let mut cpu = CpuCollector::new();
            let mut memory = MemoryCollector::new();
            let mut processes = ProcessCollector::new();
            let mut network = NetworkCollector::new();

            // Prime delta-based collectors (CPU, processes, network) so the first UI frame
            // immediately reflects real utilization rather than zeroed baselines.
            let _ = cpu.sample();
            let mem0 = memory.sample();
            let _ = processes.sample(cpu.last_total_ticks(), mem0.total_bytes);
            let _ = network.sample();

            thread::sleep(Duration::from_millis(180));

            let mut interval = initial_interval;
            let mut paused = false;
            let mut tick_count: u64 = 0;
            let mut cached_storage = Arc::new(collect_storage());

            loop {
                if !paused {
                    let cpu_snap = cpu.sample();
                    let mem_snap = memory.sample();
                    let proc_snap = processes.sample(cpu.last_total_ticks(), mem_snap.total_bytes);
                    let net_snap = network.sample();

                    // Refresh block devices and mounts every 5 ticks (or on explicit refresh).
                    if tick_count % 5 == 0 {
                        cached_storage = Arc::new(collect_storage());
                    }
                    tick_count = tick_count.wrapping_add(1);

                    let snapshot = SystemSnapshot {
                        uptime_secs: read_uptime_secs(),
                        cpu: cpu_snap,
                        memory: mem_snap,
                        processes: proc_snap,
                        storage: Arc::clone(&cached_storage),
                        network: net_snap,
                    };

                    // Drop stale frame if UI is temporarily busy, never blocking the worker.
                    if snap_tx.is_closed() {
                        break;
                    }
                    let _ = snap_tx.try_send(snapshot);
                }

                // Wait for the polling interval or wake immediately on a control command.
                let wait = if paused {
                    Duration::from_millis(250)
                } else {
                    interval
                };

                match cmd_rx.recv_timeout(wait) {
                    Ok(MonitorCommand::SetInterval(new_iv)) => {
                        interval = new_iv.max(Duration::from_millis(250));
                    }
                    Ok(MonitorCommand::SetPaused(p)) => {
                        paused = p;
                    }
                    Ok(MonitorCommand::ForceRefresh) => {
                        tick_count = 0; // Forces immediate storage refresh too.
                    }
                    Ok(MonitorCommand::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                        break;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
        });

    (MonitorHandle { cmd_tx }, snap_rx)
}
