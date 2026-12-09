mod render;
mod state;

use std::io;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::models::process::{ProcessSignal, ProcessSortBy};
use crate::monitor::{start_monitor, MonitorHandle};
use crate::system::process::send_process_signal;
use crate::system::sysinfo::collect_static_info;
use crate::tui::state::{PendingSignal, TuiState, TuiTab, POLL_INTERVALS_MS};

/// Launch SysScope in native Ratatui terminal UI mode (`sysscope -t` / `sysscope --tui`).
/// Does not initialize GTK or require a graphical display server.
pub fn run() -> io::Result<()> {
    let static_info = collect_static_info();
    let (monitor_handle, snap_rx) = start_monitor(Duration::from_secs(1));

    // Always restore terminal state even if a panic occurs.
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = restore_terminal();
        original_hook(panic_info);
    }));

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    let mut state = TuiState::new(static_info);
    let res = event_loop(&mut terminal, &mut state, &monitor_handle, &snap_rx);

    monitor_handle.shutdown();
    let _ = restore_terminal();
    terminal.show_cursor()?;

    res
}

fn restore_terminal() -> io::Result<()> {
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen)?;
    Ok(())
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    state: &mut TuiState,
    monitor: &MonitorHandle,
    snap_rx: &async_channel::Receiver<crate::models::system::SystemSnapshot>,
) -> io::Result<()> {
    loop {
        // Drain any pending telemetry snapshots without blocking input.
        while let Ok(snap) = snap_rx.try_recv() {
            state.push_snapshot(snap);
        }

        terminal.draw(|f| render::draw(f, state))?;

        if event::poll(Duration::from_millis(75))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                if handle_key(key.code, key.modifiers, state, monitor) {
                    break;
                }
            }
        }
    }
    Ok(())
}

/// Returns `true` when the user requests to exit the TUI.
fn handle_key(
    code: KeyCode,
    modifiers: KeyModifiers,
    state: &mut TuiState,
    monitor: &MonitorHandle,
) -> bool {
    // Ctrl+C always exits immediately.
    if modifiers.contains(KeyModifiers::CONTROL) && matches!(code, KeyCode::Char('c' | 'C')) {
        return true;
    }

    // 1. Confirmation modal captures all keys while open.
    if let Some(pending) = state.pending_signal.clone() {
        match code {
            KeyCode::Char('y' | 'Y') | KeyCode::Enter => {
                state.pending_signal = None;
                match send_process_signal(pending.pid, pending.signal) {
                    Ok(()) => {
                        monitor.force_refresh();
                        state.set_status(format!(
                            "Sent {} to {} (PID {})",
                            pending.signal.display_name(),
                            pending.name,
                            pending.pid
                        ));
                    }
                    Err(e) => {
                        state.set_status(format!("Failed: {e}"));
                    }
                }
            }
            KeyCode::Char('n' | 'N') | KeyCode::Esc => {
                state.pending_signal = None;
                state.set_status("Action cancelled.");
            }
            _ => {}
        }
        return false;
    }

    // 2. Process search input mode.
    if state.searching {
        match code {
            KeyCode::Enter => {
                state.searching = false;
            }
            KeyCode::Esc => {
                state.searching = false;
                state.proc_filter.clear();
                state.refresh_filtered_procs();
            }
            KeyCode::Backspace => {
                state.proc_filter.pop();
                state.refresh_filtered_procs();
            }
            KeyCode::Char(c) => {
                state.proc_filter.push(c);
                state.refresh_filtered_procs();
            }
            _ => {}
        }
        return false;
    }

    // 3. Global navigation & telemetry controls.
    match code {
        KeyCode::Char('q') => return true,
        KeyCode::Char('1') => state.tab = TuiTab::Overview,
        KeyCode::Char('2') => state.tab = TuiTab::Cpu,
        KeyCode::Char('3') => state.tab = TuiTab::Memory,
        KeyCode::Char('4') => state.tab = TuiTab::Processes,
        KeyCode::Char('5') => state.tab = TuiTab::Storage,
        KeyCode::Char('6') => state.tab = TuiTab::Network,
        KeyCode::Char('7') => state.tab = TuiTab::System,
        KeyCode::Tab | KeyCode::Right | KeyCode::Char('l') => state.tab = state.tab.next(),
        KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h') => state.tab = state.tab.prev(),
        KeyCode::Char(' ') => {
            state.paused = !state.paused;
            monitor.set_paused(state.paused);
            if !state.paused {
                monitor.force_refresh();
            }
            state.set_status(if state.paused {
                "Live monitoring paused."
            } else {
                "Live monitoring resumed."
            });
        }
        KeyCode::Char('+' | '=') => {
            if state.poll_idx > 0 {
                state.poll_idx -= 1;
                monitor.set_interval(state.poll_duration());
                state.set_status(format!("Polling interval set to {}", state.poll_label()));
            }
        }
        KeyCode::Char('-') => {
            if state.poll_idx + 1 < POLL_INTERVALS_MS.len() {
                state.poll_idx += 1;
                monitor.set_interval(state.poll_duration());
                state.set_status(format!("Polling interval set to {}", state.poll_label()));
            }
        }
        KeyCode::Char('R') => {
            monitor.force_refresh();
            state.set_status("Telemetry refreshed.");
        }
        _ => {
            // 4. Processes-tab specific controls.
            if state.tab == TuiTab::Processes {
                match code {
                    KeyCode::Down | KeyCode::Char('j') => state.select_proc_delta(1),
                    KeyCode::Up | KeyCode::Char('k') => state.select_proc_delta(-1),
                    KeyCode::PageDown => state.select_proc_delta(12),
                    KeyCode::PageUp => state.select_proc_delta(-12),
                    KeyCode::Home | KeyCode::Char('g') => state.select_proc_first(),
                    KeyCode::End | KeyCode::Char('G') => state.select_proc_last(),
                    KeyCode::Char('/') => {
                        state.searching = true;
                    }
                    KeyCode::Esc if !state.proc_filter.is_empty() => {
                        state.proc_filter.clear();
                        state.refresh_filtered_procs();
                    }
                    KeyCode::Char('c') => {
                        state.proc_sort = ProcessSortBy::Cpu;
                        state.refresh_filtered_procs();
                    }
                    KeyCode::Char('m') => {
                        state.proc_sort = ProcessSortBy::Memory;
                        state.refresh_filtered_procs();
                    }
                    KeyCode::Char('p') => {
                        state.proc_sort = ProcessSortBy::Pid;
                        state.refresh_filtered_procs();
                    }
                    KeyCode::Char('n') => {
                        state.proc_sort = ProcessSortBy::Name;
                        state.refresh_filtered_procs();
                    }
                    KeyCode::Char('r') => {
                        state.proc_desc = !state.proc_desc;
                        state.refresh_filtered_procs();
                    }
                    KeyCode::Char('x') => prompt_signal(state, ProcessSignal::Terminate),
                    KeyCode::Char('K') => prompt_signal(state, ProcessSignal::Kill),
                    KeyCode::Char('z') => prompt_signal(state, ProcessSignal::Stop),
                    KeyCode::Char('Z') => prompt_signal(state, ProcessSignal::Continue),
                    _ => {}
                }
            }
        }
    }

    false
}

fn prompt_signal(state: &mut TuiState, signal: ProcessSignal) {
    if let Some(p) = state.selected_process().cloned() {
        if p.pid <= 1 || p.pid == std::process::id() as i32 {
            state.set_status("Refusing to signal init process or SysScope itself.");
            return;
        }
        state.pending_signal = Some(PendingSignal {
            pid: p.pid,
            name: p.name,
            user: p.user,
            signal,
        });
    }
}
