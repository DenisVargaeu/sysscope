use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Cell, Clear, Gauge, Paragraph, Row, Sparkline, Table, Tabs, Wrap,
};
use ratatui::Frame;

use crate::models::process::ProcessSortBy;
use crate::system::format::{
    format_bytes, format_bytes_compact, format_freq_mhz, format_rate, format_uptime,
};
use crate::tui::state::{TuiState, TuiTab};

// Nothing OS / Cockpit telemetry color tokens
const C_RED: Color = Color::Rgb(240, 70, 84);
const C_TEAL: Color = Color::Rgb(29, 206, 186);
const C_VIOLET: Color = Color::Rgb(158, 115, 252);
const C_AMBER: Color = Color::Rgb(250, 173, 36);
const C_BLUE: Color = Color::Rgb(77, 150, 254);
const C_GREEN: Color = Color::Rgb(34, 197, 94);
const C_BORDER: Color = Color::Rgb(58, 64, 78);
const C_MUTED: Color = Color::Rgb(136, 144, 160);
const C_TEXT: Color = Color::Rgb(238, 241, 246);
const C_SURFACE: Color = Color::Rgb(24, 27, 36);

pub fn draw(frame: &mut Frame, state: &mut TuiState) {
    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Top cockpit nav bar
            Constraint::Min(10),   // Active page body
            Constraint::Length(1), // Persistent bottom telemetry + keybind rail
        ])
        .split(area);

    draw_header(frame, chunks[0], state);

    match state.tab {
        TuiTab::Overview => draw_overview(frame, chunks[1], state),
        TuiTab::Cpu => draw_cpu(frame, chunks[1], state),
        TuiTab::Memory => draw_memory(frame, chunks[1], state),
        TuiTab::Processes => draw_processes(frame, chunks[1], state),
        TuiTab::Storage => draw_storage(frame, chunks[1], state),
        TuiTab::Network => draw_network(frame, chunks[1], state),
        TuiTab::System => draw_system(frame, chunks[1], state),
    }

    draw_footer_rail(frame, chunks[2], state);

    // Confirmation modal overlay for process signaling
    if state.pending_signal.is_some() {
        draw_signal_modal(frame, area, state);
    }
}

fn draw_header(frame: &mut Frame, area: Rect, state: &TuiState) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(22), // Brand + version
            Constraint::Min(40),    // Tabs
            Constraint::Length(18), // LIVE + Poll badge
        ])
        .split(area);

    let brand = Paragraph::new(Line::from(vec![
        Span::styled("● ", Style::default().fg(C_RED).add_modifier(Modifier::BOLD)),
        Span::styled(
            "SYSSCOPE ",
            Style::default().fg(C_TEXT).add_modifier(Modifier::BOLD),
        ),
        Span::styled(crate::version::badge(), Style::default().fg(C_MUTED)),
    ]))
    .block(panel_block(""));
    frame.render_widget(brand, cols[0]);

    let titles: Vec<Line> = TuiTab::ALL
        .iter()
        .map(|t| Line::from(format!(" {} ", t.title())))
        .collect();
    let tabs = Tabs::new(titles)
        .select(state.tab.index())
        .block(panel_block(""))
        .style(Style::default().fg(C_MUTED))
        .highlight_style(
            Style::default()
                .fg(C_TEXT)
                .bg(C_SURFACE)
                .add_modifier(Modifier::BOLD),
        )
        .divider("│");
    frame.render_widget(tabs, cols[1]);

    let (dot_col, mode_lbl) = if state.paused {
        (C_AMBER, "PAUSED")
    } else {
        (C_GREEN, "LIVE")
    };
    let status = Paragraph::new(Line::from(vec![
        Span::styled("● ", Style::default().fg(dot_col)),
        Span::styled(
            mode_lbl,
            Style::default().fg(dot_col).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" · {}", state.poll_label()),
            Style::default().fg(C_MUTED),
        ),
    ]))
    .alignment(Alignment::Right)
    .block(panel_block(""));
    frame.render_widget(status, cols[2]);
}

fn draw_overview(frame: &mut Frame, area: Rect, state: &TuiState) {
    // Asymmetric 58% / 42% Bento split matching the GTK4 Cockpit layout
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(area);

    // ---- LEFT: Hero CPU Oscilloscope + Core Load Bars + Network Oscilloscope ----
    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(56),
            Constraint::Percentage(44),
        ])
        .split(cols[0]);

    let cpu_block = hero_block(&format!(
        " CPU TELEMETRY · {:.1}% · {} {} ",
        state.snapshot.cpu.total_usage,
        state
            .snapshot
            .cpu
            .avg_freq_mhz
            .map(format_freq_mhz)
            .unwrap_or_else(|| "—".to_string()),
        state
            .snapshot
            .cpu
            .temperature_c
            .map(|t| format!("· {t:.1}°C"))
            .unwrap_or_default()
    ));
    let cpu_inner = cpu_block.inner(left[0]);
    frame.render_widget(cpu_block, left[0]);

    let cpu_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(4),    // Live sparkline
            Constraint::Length(1), // Breakdown
            Constraint::Length(4), // Core spectrum summary
        ])
        .split(cpu_inner);

    let cpu_data: Vec<u64> = state.cpu_hist.iter().copied().collect();
    let cpu_spark = Sparkline::default()
        .data(&cpu_data)
        .max(100)
        .style(Style::default().fg(C_RED));
    frame.render_widget(cpu_spark, cpu_rows[0]);

    let cpu_split = Paragraph::new(Line::from(vec![
        Span::styled("User ", Style::default().fg(C_MUTED)),
        Span::styled(
            format!("{:.1}%", state.snapshot.cpu.user_percent),
            Style::default().fg(C_TEXT).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ·  Sys ", Style::default().fg(C_MUTED)),
        Span::styled(
            format!("{:.1}%", state.snapshot.cpu.system_percent),
            Style::default().fg(C_AMBER),
        ),
        Span::styled("  ·  I/O ", Style::default().fg(C_MUTED)),
        Span::styled(
            format!("{:.1}%", state.snapshot.cpu.iowait_percent),
            Style::default().fg(C_TEAL),
        ),
        Span::styled("  ·  Load ", Style::default().fg(C_MUTED)),
        Span::styled(
            format!(
                "{:.2} {:.2} {:.2}",
                state.snapshot.cpu.load_avg[0],
                state.snapshot.cpu.load_avg[1],
                state.snapshot.cpu.load_avg[2]
            ),
            Style::default().fg(C_TEXT),
        ),
    ]));
    frame.render_widget(cpu_split, cpu_rows[1]);

    // Compact multi-column core bars right on Overview
    draw_core_strip(frame, cpu_rows[2], &state.snapshot.cpu.cores);

    // Network Oscilloscope
    let net = &state.snapshot.network;
    let net_block = panel_block(&format!(
        " NETWORK · ↓ {} · ↑ {} ",
        format_rate(net.total_rx_bytes_per_sec),
        format_rate(net.total_tx_bytes_per_sec)
    ));
    let net_inner = net_block.inner(left[1]);
    frame.render_widget(net_block, left[1]);

    let net_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(46),
            Constraint::Percentage(46),
            Constraint::Length(1),
        ])
        .split(net_inner);

    let rx_data: Vec<u64> = state.rx_hist.iter().copied().collect();
    let tx_data: Vec<u64> = state.tx_hist.iter().copied().collect();
    let net_peak = rx_data
        .iter()
        .chain(tx_data.iter())
        .copied()
        .max()
        .unwrap_or(1)
        .max(1024);

    frame.render_widget(
        Sparkline::default()
            .data(&rx_data)
            .max(net_peak)
            .style(Style::default().fg(C_TEAL)),
        net_rows[0],
    );
    frame.render_widget(
        Sparkline::default()
            .data(&tx_data)
            .max(net_peak)
            .style(Style::default().fg(C_AMBER)),
        net_rows[1],
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("■ RX Total ", Style::default().fg(C_TEAL)),
            Span::styled(format_bytes(net.total_rx_bytes), Style::default().fg(C_TEXT)),
            Span::styled("   ■ TX Total ", Style::default().fg(C_AMBER)),
            Span::styled(format_bytes(net.total_tx_bytes), Style::default().fg(C_TEXT)),
        ])),
        net_rows[2],
    );

    // ---- RIGHT: Memory & Storage Gauges + Top Processes + System Pulse ----
    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(8),  // Memory + Swap + Storage gauges
            Constraint::Min(7),     // Top processes
            Constraint::Length(7),  // System Pulse
        ])
        .split(cols[1]);

    // Gauges card
    let vitals_block = panel_block(" MEMORY & STORAGE ");
    let vitals_inner = vitals_block.inner(right[0]);
    frame.render_widget(vitals_block, right[0]);

    let g_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Length(2),
            Constraint::Length(2),
        ])
        .split(vitals_inner);

    let m = &state.snapshot.memory;
    let ram_pct = m.used_percent();
    frame.render_widget(
        Gauge::default()
            .gauge_style(Style::default().fg(C_TEAL).bg(C_SURFACE))
            .ratio((ram_pct / 100.0).clamp(0.0, 1.0))
            .label(format!(
                "RAM  {} / {} ({:.1}%)",
                format_bytes_compact(m.used_bytes),
                format_bytes_compact(m.total_bytes),
                ram_pct
            )),
        g_rows[0],
    );

    let swap_pct = m.swap_percent();
    let swap_lbl = if m.swap_total_bytes > 0 {
        format!(
            "SWAP {} / {} ({:.1}%)",
            format_bytes_compact(m.swap_used_bytes),
            format_bytes_compact(m.swap_total_bytes),
            swap_pct
        )
    } else {
        "SWAP Disabled".to_string()
    };
    frame.render_widget(
        Gauge::default()
            .gauge_style(Style::default().fg(C_VIOLET).bg(C_SURFACE))
            .ratio((swap_pct / 100.0).clamp(0.0, 1.0))
            .label(swap_lbl),
        g_rows[1],
    );

    let st = &state.snapshot.storage;
    let st_pct = st.used_percent();
    let st_col = if st_pct >= 90.0 {
        C_RED
    } else if st_pct >= 78.0 {
        C_AMBER
    } else {
        C_BLUE
    };
    frame.render_widget(
        Gauge::default()
            .gauge_style(Style::default().fg(st_col).bg(C_SURFACE))
            .ratio((st_pct / 100.0).clamp(0.0, 1.0))
            .label(format!(
                "DISK {} / {} ({:.1}%)",
                format_bytes_compact(st.used_bytes),
                format_bytes_compact(st.total_bytes),
                st_pct
            )),
        g_rows[2],
    );

    // Top Processes Card
    let mut top: Vec<_> = state.snapshot.processes.iter().collect();
    top.sort_by(|a, b| {
        b.cpu_percent
            .total_cmp(&a.cpu_percent)
            .then_with(|| b.memory_bytes.cmp(&a.memory_bytes))
    });
    let rows: Vec<Row> = top
        .into_iter()
        .take(6)
        .map(|p| {
            Row::new(vec![
                Cell::from(p.pid.to_string()).style(Style::default().fg(C_MUTED)),
                Cell::from(p.name.clone()).style(Style::default().fg(C_TEXT)),
                Cell::from(format!("{:.1}%", p.cpu_percent)).style(Style::default().fg(C_RED)),
                Cell::from(format_bytes_compact(p.memory_bytes))
                    .style(Style::default().fg(C_TEAL)),
            ])
        })
        .collect();

    let top_table = Table::new(
        rows,
        [
            Constraint::Length(7),
            Constraint::Min(12),
            Constraint::Length(7),
            Constraint::Length(9),
        ],
    )
    .header(
        Row::new(["PID", "PROCESS", "CPU%", "MEM"])
            .style(Style::default().fg(C_MUTED).add_modifier(Modifier::BOLD)),
    )
    .block(panel_block(" TOP PROCESSES "));
    frame.render_widget(top_table, right[1]);

    // System Pulse Card
    let gpu = state
        .static_info
        .gpus
        .first()
        .map(|g| g.name.as_str())
        .unwrap_or("Not detected");
    let pulse = Paragraph::new(vec![
        kv_line("Host    ", &format!("{} ({})", state.static_info.hostname, state.static_info.architecture)),
        kv_line("OS      ", &format!("{} · {}", state.static_info.os_name, state.static_info.kernel_version)),
        kv_line("Uptime  ", &format_uptime(state.snapshot.uptime_secs)),
        kv_line("CPU     ", &state.static_info.cpu.model_name),
        kv_line("GPU     ", gpu),
    ])
    .block(panel_block(" SYSTEM PULSE "));
    frame.render_widget(pulse, right[2]);
}

fn draw_cpu(frame: &mut Frame, area: Rect, state: &TuiState) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(10), // Overall sparkline + specs
            Constraint::Min(8),     // Per-core detailed table
        ])
        .split(area);

    let top_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(65), Constraint::Percentage(35)])
        .split(rows[0]);

    let cpu = &state.snapshot.cpu;
    let spark_block = hero_block(&format!(
        " CPU HISTORY · {:.1}% (User {:.1}% · Sys {:.1}% · I/O {:.1}%) ",
        cpu.total_usage, cpu.user_percent, cpu.system_percent, cpu.iowait_percent
    ));
    let cpu_data: Vec<u64> = state.cpu_hist.iter().copied().collect();
    frame.render_widget(
        Sparkline::default()
            .data(&cpu_data)
            .max(100)
            .style(Style::default().fg(C_RED))
            .block(spark_block),
        top_cols[0],
    );

    let info = &state.static_info.cpu;
    let temp_str = match (cpu.temperature_c, &cpu.temp_source) {
        (Some(t), Some(s)) => format!("{t:.1}°C ({s})"),
        (Some(t), None) => format!("{t:.1}°C"),
        (None, _) => "Unavailable".to_string(),
    };
    let spec_lines = vec![
        kv_line("Model  ", &info.model_name),
        kv_line("Cores  ", &format!("{}C / {}T ({})", info.physical_cores, info.logical_cores, info.architecture)),
        kv_line("Clock  ", &cpu.avg_freq_mhz.map(format_freq_mhz).unwrap_or_else(|| "N/A".to_string())),
        kv_line("Temp   ", &temp_str),
        kv_line("Cache  ", info.cache_size.as_deref().unwrap_or("N/A")),
        kv_line("Load   ", &format!("{:.2}  {:.2}  {:.2}", cpu.load_avg[0], cpu.load_avg[1], cpu.load_avg[2])),
    ];
    frame.render_widget(
        Paragraph::new(spec_lines).block(panel_block(" SPECIFICATIONS ")),
        top_cols[1],
    );

    // Per-core table with live bar graphics
    let core_rows: Vec<Row> = cpu
        .cores
        .iter()
        .map(|c| {
            let color = if c.usage_percent >= 75.0 {
                C_RED
            } else if c.usage_percent >= 40.0 {
                C_AMBER
            } else {
                C_TEAL
            };
            Row::new(vec![
                Cell::from(format!("Core {:02}", c.id)).style(Style::default().fg(C_MUTED)),
                Cell::from(format!("{:5.1}%", c.usage_percent))
                    .style(Style::default().fg(color).add_modifier(Modifier::BOLD)),
                Cell::from(ascii_bar(c.usage_percent / 100.0, 28)).style(Style::default().fg(color)),
                Cell::from(
                    c.freq_mhz
                        .map(format_freq_mhz)
                        .unwrap_or_else(|| "—".to_string()),
                )
                .style(Style::default().fg(C_TEXT)),
            ])
        })
        .collect();

    let table = Table::new(
        core_rows,
        [
            Constraint::Length(10),
            Constraint::Length(9),
            Constraint::Min(30),
            Constraint::Length(12),
        ],
    )
    .header(
        Row::new(["CORE", "USAGE", "LOAD BAR", "CLOCK"])
            .style(Style::default().fg(C_MUTED).add_modifier(Modifier::BOLD)),
    )
    .block(panel_block(" PER-CORE TELEMETRY "));
    frame.render_widget(table, rows[1]);
}

fn draw_memory(frame: &mut Frame, area: Rect, state: &TuiState) {
    let m = &state.snapshot.memory;
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(9),
            Constraint::Min(10),
        ])
        .split(area);

    let top = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(rows[0]);

    let mem_data: Vec<u64> = state.mem_hist.iter().copied().collect();
    frame.render_widget(
        Sparkline::default()
            .data(&mem_data)
            .max(100)
            .style(Style::default().fg(C_TEAL))
            .block(panel_block(&format!(
                " RAM HISTORY · {:.1}% ({}) ",
                m.used_percent(),
                format_bytes(m.used_bytes)
            ))),
        top[0],
    );

    let swap_data: Vec<u64> = state.swap_hist.iter().copied().collect();
    frame.render_widget(
        Sparkline::default()
            .data(&swap_data)
            .max(100)
            .style(Style::default().fg(C_VIOLET))
            .block(panel_block(&format!(
                " SWAP HISTORY · {:.1}% ({}) ",
                m.swap_percent(),
                format_bytes(m.swap_used_bytes)
            ))),
        top[1],
    );

    let bottom = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(rows[1]);

    let cache_total = m.cached_bytes.saturating_add(m.buffers_bytes);
    let cache_pct = if m.total_bytes > 0 {
        cache_total as f64 / m.total_bytes as f64 * 100.0
    } else {
        0.0
    };
    let bars_block = panel_block(" UTILIZATION ");
    let bars_inner = bars_block.inner(bottom[0]);
    frame.render_widget(bars_block, bottom[0]);
    let b_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Min(0),
        ])
        .split(bars_inner);

    frame.render_widget(
        Gauge::default()
            .gauge_style(Style::default().fg(C_TEAL).bg(C_SURFACE))
            .ratio((m.used_percent() / 100.0).clamp(0.0, 1.0))
            .label(format!("Used RAM  {} ({:.1}%)", format_bytes(m.used_bytes), m.used_percent())),
        b_rows[0],
    );
    frame.render_widget(
        Gauge::default()
            .gauge_style(Style::default().fg(C_BLUE).bg(C_SURFACE))
            .ratio((cache_pct / 100.0).clamp(0.0, 1.0))
            .label(format!("Cache+Buf {} ({:.1}%)", format_bytes(cache_total), cache_pct)),
        b_rows[1],
    );
    frame.render_widget(
        Gauge::default()
            .gauge_style(Style::default().fg(C_VIOLET).bg(C_SURFACE))
            .ratio((m.swap_percent() / 100.0).clamp(0.0, 1.0))
            .label(format!("Swap Used {} ({:.1}%)", format_bytes(m.swap_used_bytes), m.swap_percent())),
        b_rows[2],
    );

    let details = Paragraph::new(vec![
        kv_line("Total RAM   ", &format_bytes(m.total_bytes)),
        kv_line("Used RAM    ", &format_bytes(m.used_bytes)),
        kv_line("Available   ", &format_bytes(m.available_bytes)),
        kv_line("Free        ", &format_bytes(m.free_bytes)),
        kv_line("Page Cache  ", &format_bytes(m.cached_bytes)),
        kv_line("Buffers     ", &format_bytes(m.buffers_bytes)),
        Line::from(""),
        kv_line("Swap Total  ", &format_bytes(m.swap_total_bytes)),
        kv_line("Swap Used   ", &format_bytes(m.swap_used_bytes)),
        kv_line("Swap Free   ", &format_bytes(m.swap_free_bytes)),
    ])
    .block(panel_block(" /proc/meminfo BREAKDOWN "));
    frame.render_widget(details, bottom[1]);
}

fn draw_processes(frame: &mut Frame, area: Rect, state: &mut TuiState) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Filter + sort bar
            Constraint::Min(8),    // Scrollable table
            Constraint::Length(5), // Selected process inspector
        ])
        .split(area);

    let sort_lbl = match state.proc_sort {
        ProcessSortBy::Cpu => "CPU%",
        ProcessSortBy::Memory => "MEM",
        ProcessSortBy::Pid => "PID",
        ProcessSortBy::Name => "NAME",
    };
    let dir_arrow = if state.proc_desc { "↓" } else { "↑" };
    let search_span = if state.searching {
        Span::styled(
            format!(" /{}_ ", state.proc_filter),
            Style::default().fg(C_AMBER).add_modifier(Modifier::BOLD),
        )
    } else if state.proc_filter.is_empty() {
        Span::styled(" Press / to search ", Style::default().fg(C_MUTED))
    } else {
        Span::styled(
            format!(" Filter: \"{}\" (Esc to clear) ", state.proc_filter),
            Style::default().fg(C_TEAL),
        )
    };

    let bar = Paragraph::new(Line::from(vec![
        search_span,
        Span::styled("  │  Sort: ", Style::default().fg(C_MUTED)),
        Span::styled(
            format!("{sort_lbl} {dir_arrow}"),
            Style::default().fg(C_RED).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            " (c/m/p/n, r rev)  │  Actions: x TERM · K KILL · z STOP · Z CONT",
            Style::default().fg(C_MUTED),
        ),
    ]))
    .block(panel_block(&format!(
        " PROCESSES ({} / {}) ",
        state.filtered_procs.len(),
        state.snapshot.processes.len()
    )));
    frame.render_widget(bar, rows[0]);

    let table_rows: Vec<Row> = state
        .filtered_procs
        .iter()
        .map(|p| {
            Row::new(vec![
                Cell::from(p.pid.to_string()).style(Style::default().fg(C_MUTED)),
                Cell::from(p.name.clone()).style(Style::default().fg(C_TEXT)),
                Cell::from(p.user.clone()).style(Style::default().fg(C_MUTED)),
                Cell::from(p.state.label()).style(Style::default().fg(C_MUTED)),
                Cell::from(format!("{:5.1}%", p.cpu_percent)).style(Style::default().fg(C_RED)),
                Cell::from(format!(
                    "{} ({:.1}%)",
                    format_bytes_compact(p.memory_bytes),
                    p.memory_percent
                ))
                .style(Style::default().fg(C_TEAL)),
                Cell::from(p.threads.to_string()).style(Style::default().fg(C_MUTED)),
            ])
        })
        .collect();

    let table = Table::new(
        table_rows,
        [
            Constraint::Length(8),
            Constraint::Min(18),
            Constraint::Length(12),
            Constraint::Length(11),
            Constraint::Length(8),
            Constraint::Length(18),
            Constraint::Length(5),
        ],
    )
    .header(
        Row::new(["PID", "PROCESS", "USER", "STATE", "CPU%", "MEMORY", "THR"])
            .style(Style::default().fg(C_MUTED).add_modifier(Modifier::BOLD)),
    )
    .row_highlight_style(
        Style::default()
            .bg(C_SURFACE)
            .fg(C_TEXT)
            .add_modifier(Modifier::BOLD),
    )
    .highlight_symbol("▸ ")
    .block(panel_block(""));
    frame.render_stateful_widget(table, rows[1], &mut state.proc_table_state);

    // Selected process inspector
    let inspector_lines = if let Some(p) = state.selected_process() {
        let io_str = match (p.read_bytes, p.write_bytes) {
            (Some(r), Some(w)) => format!("R {} · W {}", format_bytes(r), format_bytes(w)),
            _ => "restricted".to_string(),
        };
        vec![
            Line::from(vec![
                Span::styled(
                    format!("{} (PID {})", p.name, p.pid),
                    Style::default().fg(C_TEXT).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!(
                        "  ·  PPID {}  ·  User {}  ·  Threads {}  ·  Nice {}  ·  Virt {}  ·  I/O {}",
                        p.ppid,
                        p.user,
                        p.threads,
                        p.nice,
                        format_bytes_compact(p.virtual_bytes),
                        io_str
                    ),
                    Style::default().fg(C_MUTED),
                ),
            ]),
            Line::from(vec![
                Span::styled("CMD: ", Style::default().fg(C_TEAL)),
                Span::styled(p.cmdline.clone(), Style::default().fg(C_TEXT)),
            ]),
        ]
    } else {
        vec![Line::from(Span::styled(
            "No process selected.",
            Style::default().fg(C_MUTED),
        ))]
    };

    frame.render_widget(
        Paragraph::new(inspector_lines)
            .wrap(Wrap { trim: true })
            .block(panel_block(" INSPECTOR ")),
        rows[2],
    );
}

fn draw_storage(frame: &mut Frame, area: Rect, state: &TuiState) {
    let st = &state.snapshot.storage;
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(area);

    let mount_rows: Vec<Row> = st
        .mounts
        .iter()
        .map(|m| {
            let pct = m.used_percent();
            let col = if pct >= 90.0 {
                C_RED
            } else if pct >= 78.0 {
                C_AMBER
            } else {
                C_BLUE
            };
            Row::new(vec![
                Cell::from(m.mount_point.clone()).style(Style::default().fg(C_TEXT)),
                Cell::from(m.device.clone()).style(Style::default().fg(C_MUTED)),
                Cell::from(m.fs_type.clone()).style(Style::default().fg(C_TEAL)),
                Cell::from(format_bytes_compact(m.used_bytes)).style(Style::default().fg(C_TEXT)),
                Cell::from(format_bytes_compact(m.available_bytes))
                    .style(Style::default().fg(C_GREEN)),
                Cell::from(format_bytes_compact(m.total_bytes)).style(Style::default().fg(C_MUTED)),
                Cell::from(format!("{} {:4.1}%", ascii_bar(pct / 100.0, 14), pct))
                    .style(Style::default().fg(col)),
            ])
        })
        .collect();

    let mounts_table = Table::new(
        mount_rows,
        [
            Constraint::Min(14),
            Constraint::Length(16),
            Constraint::Length(8),
            Constraint::Length(10),
            Constraint::Length(10),
            Constraint::Length(10),
            Constraint::Length(22),
        ],
    )
    .header(
        Row::new(["MOUNT", "DEVICE", "FS", "USED", "AVAIL", "TOTAL", "USAGE"])
            .style(Style::default().fg(C_MUTED).add_modifier(Modifier::BOLD)),
    )
    .block(panel_block(&format!(
        " MOUNTED FILESYSTEMS ({} / {} · {:.1}%) ",
        format_bytes_compact(st.used_bytes),
        format_bytes_compact(st.total_bytes),
        st.used_percent()
    )));
    frame.render_widget(mounts_table, rows[0]);

    let dev_rows: Vec<Row> = st
        .block_devices
        .iter()
        .map(|d| {
            Row::new(vec![
                Cell::from(format!("/dev/{}", d.name)).style(Style::default().fg(C_TEXT)),
                Cell::from(d.kind.label()).style(Style::default().fg(C_AMBER)),
                Cell::from(format!("{} {}", d.vendor, d.model).trim().to_string())
                    .style(Style::default().fg(C_TEXT)),
                Cell::from(format_bytes(d.size_bytes)).style(Style::default().fg(C_TEAL)),
                Cell::from(if d.partitions.is_empty() {
                    "—".to_string()
                } else {
                    d.partitions.join(", ")
                })
                .style(Style::default().fg(C_MUTED)),
            ])
        })
        .collect();

    let devs_table = Table::new(
        dev_rows,
        [
            Constraint::Length(12),
            Constraint::Length(11),
            Constraint::Min(18),
            Constraint::Length(12),
            Constraint::Min(16),
        ],
    )
    .header(
        Row::new(["DEVICE", "TYPE", "MODEL", "SIZE", "PARTITIONS"])
            .style(Style::default().fg(C_MUTED).add_modifier(Modifier::BOLD)),
    )
    .block(panel_block(" DETECTED BLOCK DEVICES (/sys/block) "));
    frame.render_widget(devs_table, rows[1]);
}

fn draw_network(frame: &mut Frame, area: Rect, state: &TuiState) {
    let net = &state.snapshot.network;
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(9), Constraint::Min(10)])
        .split(area);

    let graphs = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(rows[0]);

    let rx_data: Vec<u64> = state.rx_hist.iter().copied().collect();
    let tx_data: Vec<u64> = state.tx_hist.iter().copied().collect();
    let peak = rx_data
        .iter()
        .chain(tx_data.iter())
        .copied()
        .max()
        .unwrap_or(1)
        .max(1024);

    frame.render_widget(
        Sparkline::default()
            .data(&rx_data)
            .max(peak)
            .style(Style::default().fg(C_TEAL))
            .block(panel_block(&format!(
                " DOWNLOAD · ↓ {} (Total {}) ",
                format_rate(net.total_rx_bytes_per_sec),
                format_bytes(net.total_rx_bytes)
            ))),
        graphs[0],
    );

    frame.render_widget(
        Sparkline::default()
            .data(&tx_data)
            .max(peak)
            .style(Style::default().fg(C_AMBER))
            .block(panel_block(&format!(
                " UPLOAD · ↑ {} (Total {}) ",
                format_rate(net.total_tx_bytes_per_sec),
                format_bytes(net.total_tx_bytes)
            ))),
        graphs[1],
    );

    let iface_rows: Vec<Row> = net
        .interfaces
        .iter()
        .map(|i| {
            let state_col = if i.is_up { C_GREEN } else { C_MUTED };
            let ip = i
                .ipv4_addrs
                .first()
                .or_else(|| i.ipv6_addrs.first())
                .cloned()
                .unwrap_or_else(|| "—".to_string());
            Row::new(vec![
                Cell::from(i.name.clone()).style(Style::default().fg(C_TEXT)),
                Cell::from(i.kind.label()).style(Style::default().fg(C_MUTED)),
                Cell::from(i.operstate.to_uppercase()).style(Style::default().fg(state_col)),
                Cell::from(ip).style(Style::default().fg(C_TEXT)),
                Cell::from(format_rate(i.rx_bytes_per_sec)).style(Style::default().fg(C_TEAL)),
                Cell::from(format_rate(i.tx_bytes_per_sec)).style(Style::default().fg(C_AMBER)),
                Cell::from(format!(
                    "{} / {}",
                    format_bytes_compact(i.rx_bytes),
                    format_bytes_compact(i.tx_bytes)
                ))
                .style(Style::default().fg(C_MUTED)),
            ])
        })
        .collect();

    let table = Table::new(
        iface_rows,
        [
            Constraint::Length(12),
            Constraint::Length(10),
            Constraint::Length(9),
            Constraint::Min(16),
            Constraint::Length(12),
            Constraint::Length(12),
            Constraint::Length(18),
        ],
    )
    .header(
        Row::new(["IFACE", "TYPE", "STATE", "ADDRESS", "RX/s", "TX/s", "TOTAL RX/TX"])
            .style(Style::default().fg(C_MUTED).add_modifier(Modifier::BOLD)),
    )
    .block(panel_block(" NETWORK INTERFACES "));
    frame.render_widget(table, rows[1]);
}

fn draw_system(frame: &mut Frame, area: Rect, state: &TuiState) {
    let info = &state.static_info;
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    let os_lines = vec![
        kv_line("SysScope     ", crate::version::detailed()),
        kv_line("Distribution ", &info.os_pretty_name),
        kv_line("Kernel       ", &info.kernel_version),
        kv_line("Hostname     ", &info.hostname),
        kv_line("Architecture ", &info.architecture),
        kv_line("Uptime       ", &format_uptime(state.snapshot.uptime_secs)),
        Line::from(""),
        kv_line("CPU Model    ", &info.cpu.model_name),
        kv_line("CPU Vendor   ", if info.cpu.vendor.is_empty() { "Unknown" } else { &info.cpu.vendor }),
        kv_line("Topology     ", &format!("{} physical / {} logical", info.cpu.physical_cores, info.cpu.logical_cores)),
        kv_line("Cache        ", info.cpu.cache_size.as_deref().unwrap_or("Not reported")),
    ];
    frame.render_widget(
        Paragraph::new(os_lines)
            .wrap(Wrap { trim: true })
            .block(panel_block(" OPERATING SYSTEM & PROCESSOR ")),
        cols[0],
    );

    let mut hw_lines = vec![
        kv_line("Total Memory ", &format_bytes(info.total_memory_bytes)),
        kv_line("System Model ", info.product_name.as_deref().unwrap_or("Not reported")),
        kv_line("Board Vendor ", info.board_vendor.as_deref().unwrap_or("Not reported")),
        kv_line("Motherboard  ", info.board_name.as_deref().unwrap_or("Not reported")),
        kv_line("BIOS / UEFI  ", info.bios_version.as_deref().unwrap_or("Not reported")),
        Line::from(""),
    ];

    if info.gpus.is_empty() {
        hw_lines.push(kv_line("Graphics     ", "No GPU detected via DRM/PCI"));
    } else {
        for (i, gpu) in info.gpus.iter().enumerate() {
            hw_lines.push(kv_line(&format!("GPU {}        ", i + 1), &gpu.name));
            hw_lines.push(kv_line(
                "  Driver     ",
                gpu.driver.as_deref().unwrap_or("Unknown"),
            ));
            if let Some(slot) = &gpu.pci_slot {
                hw_lines.push(kv_line("  PCI Slot   ", slot));
            }
        }
    }

    frame.render_widget(
        Paragraph::new(hw_lines)
            .wrap(Wrap { trim: true })
            .block(panel_block(" GRAPHICS & HARDWARE ")),
        cols[1],
    );
}

fn draw_footer_rail(frame: &mut Frame, area: Rect, state: &TuiState) {
    let line = if let Some(msg) = state.active_status() {
        Line::from(vec![
            Span::styled(" ● ", Style::default().fg(C_TEAL)),
            Span::styled(msg, Style::default().fg(C_TEXT).add_modifier(Modifier::BOLD)),
        ])
    } else {
        let cpu = state.snapshot.cpu.total_usage;
        let ram = state.snapshot.memory.used_percent();
        Line::from(vec![
            Span::styled(" 1-7", Style::default().fg(C_RED).add_modifier(Modifier::BOLD)),
            Span::styled(" Tabs  ", Style::default().fg(C_MUTED)),
            Span::styled("Space", Style::default().fg(C_RED).add_modifier(Modifier::BOLD)),
            Span::styled(" Pause  ", Style::default().fg(C_MUTED)),
            Span::styled("+/-", Style::default().fg(C_RED).add_modifier(Modifier::BOLD)),
            Span::styled(" Poll  ", Style::default().fg(C_MUTED)),
            Span::styled("q", Style::default().fg(C_RED).add_modifier(Modifier::BOLD)),
            Span::styled(" Quit   │   ", Style::default().fg(C_MUTED)),
            Span::styled(format!("CPU {cpu:.1}%  "), Style::default().fg(C_TEXT)),
            Span::styled(format!("RAM {ram:.1}%  "), Style::default().fg(C_TEAL)),
            Span::styled(
                format!("UP {}", format_uptime(state.snapshot.uptime_secs)),
                Style::default().fg(C_MUTED),
            ),
        ])
    };
    frame.render_widget(Paragraph::new(line), area);
}

fn draw_signal_modal(frame: &mut Frame, area: Rect, state: &TuiState) {
    let Some(pending) = &state.pending_signal else {
        return;
    };
    let popup = centered_rect(56, 9, area);
    frame.render_widget(Clear, popup);

    let text = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("Target: ", Style::default().fg(C_MUTED)),
            Span::styled(
                format!("{} (PID {}, user {})", pending.name, pending.pid, pending.user),
                Style::default().fg(C_TEXT).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            pending.signal.description(),
            Style::default().fg(C_MUTED),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("  [y / Enter] Confirm   ", Style::default().fg(C_RED).add_modifier(Modifier::BOLD)),
            Span::styled("  [n / Esc] Cancel", Style::default().fg(C_TEXT)),
        ]),
    ];

    let modal = Paragraph::new(text)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(C_RED))
                .title(format!(" Confirm {} ", pending.signal.display_name()))
                .title_style(Style::default().fg(C_RED).add_modifier(Modifier::BOLD)),
        );
    frame.render_widget(modal, popup);
}

fn draw_core_strip(frame: &mut Frame, area: Rect, cores: &[crate::models::cpu::CoreSnapshot]) {
    if cores.is_empty() || area.height == 0 {
        return;
    }
    let cols = if cores.len() > 8 { 4 } else { 2 };
    let mut lines: Vec<Line> = Vec::new();
    for chunk in cores.chunks(cols) {
        let mut spans: Vec<Span> = Vec::new();
        for c in chunk {
            let color = if c.usage_percent >= 75.0 {
                C_RED
            } else if c.usage_percent >= 40.0 {
                C_AMBER
            } else {
                C_TEAL
            };
            spans.push(Span::styled(
                format!("C{:02} ", c.id),
                Style::default().fg(C_MUTED),
            ));
            spans.push(Span::styled(
                ascii_bar(c.usage_percent / 100.0, 6),
                Style::default().fg(color),
            ));
            spans.push(Span::styled(
                format!(" {:4.0}%  ", c.usage_percent),
                Style::default().fg(C_TEXT),
            ));
        }
        lines.push(Line::from(spans));
    }
    frame.render_widget(Paragraph::new(lines), area);
}

fn panel_block(title: impl Into<String>) -> Block<'static> {
    let title = title.into();
    let b = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(C_BORDER));
    if title.is_empty() {
        b
    } else {
        b.title(title)
            .title_style(Style::default().fg(C_MUTED).add_modifier(Modifier::BOLD))
    }
}

fn hero_block(title: impl Into<String>) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(C_RED))
        .title(title.into())
        .title_style(Style::default().fg(C_TEXT).add_modifier(Modifier::BOLD))
}

fn kv_line(k: impl Into<String>, v: impl Into<String>) -> Line<'static> {
    Line::from(vec![
        Span::styled(k.into(), Style::default().fg(C_MUTED)),
        Span::styled(v.into(), Style::default().fg(C_TEXT)),
    ])
}

fn ascii_bar(fraction: f64, width: usize) -> String {
    let filled = ((fraction.clamp(0.0, 1.0)) * width as f64).round() as usize;
    let empty = width.saturating_sub(filled);
    format!("{}{}", "█".repeat(filled), "░".repeat(empty))
}

fn centered_rect(percent_x: u16, height: u16, r: Rect) -> Rect {
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Fill(1),
            Constraint::Length(height),
            Constraint::Fill(1),
        ])
        .split(r);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(v[1])[1]
}
