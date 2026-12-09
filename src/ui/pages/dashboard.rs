use gtk4::prelude::*;

use crate::models::system::{SystemSnapshot, SystemStaticInfo};
use crate::system::format::{format_bytes, format_bytes_compact, format_freq_mhz, format_rate, format_uptime};
use crate::ui::widgets::live_graph::{LiveGraph, Rgb, ScaleMode};
use crate::ui::widgets::metric_card::{card_box, eyebrow_label, kv_row, legend_item, StatTile};
use crate::ui::widgets::usage_bar::UsageBar;

/// Overview dashboard showing live CPU, memory, storage, network, uptime, temperature, and hardware summary.
#[derive(Clone)]
pub struct DashboardPage {
    root: gtk4::ScrolledWindow,
    cpu_tile: StatTile,
    mem_tile: StatTile,
    disk_tile: StatTile,
    net_tile: StatTile,

    cpu_graph: LiveGraph,
    cpu_badge: gtk4::Label,
    cpu_breakdown: gtk4::Label,

    net_graph: LiveGraph,
    net_rx_badge: gtk4::Label,
    net_tx_badge: gtk4::Label,

    ram_bar: UsageBar,
    swap_bar: UsageBar,
    mem_cached_val: gtk4::Label,
    mem_avail_val: gtk4::Label,

    uptime_val: gtk4::Label,
    temp_val: gtk4::Label,
    load_val: gtk4::Label,
    tasks_val: gtk4::Label,
}

impl DashboardPage {
    pub fn new(static_info: &SystemStaticInfo) -> Self {
        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        content.set_margin_top(14);
        content.set_margin_bottom(18);
        content.set_margin_start(16);
        content.set_margin_end(16);

        // ---- Row 1: Compact KPI Tiles ----
        let kpi_grid = gtk4::Grid::builder()
            .column_spacing(10)
            .row_spacing(10)
            .column_homogeneous(true)
            .build();

        let cpu_tile = StatTile::new("CPU", "0.0%", "Sampling...");
        let mem_tile = StatTile::new("Memory", "0.0%", "Sampling...");
        let disk_tile = StatTile::new("Storage", "0.0%", "Scanning...");
        let net_tile = StatTile::new("Network", "0 B/s", "↑ 0 B/s");

        kpi_grid.attach(&cpu_tile.container, 0, 0, 1, 1);
        kpi_grid.attach(&mem_tile.container, 1, 0, 1, 1);
        kpi_grid.attach(&disk_tile.container, 2, 0, 1, 1);
        kpi_grid.attach(&net_tile.container, 3, 0, 1, 1);
        content.append(&kpi_grid);

        // ---- Row 2: Live Graphs (CPU + Network) ----
        let charts_grid = gtk4::Grid::builder()
            .column_spacing(12)
            .row_spacing(12)
            .column_homogeneous(true)
            .build();

        // CPU Live Graph Card
        let cpu_card = card_box(10);
        let cpu_hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let cpu_hdr_left = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        cpu_hdr_left.set_hexpand(true);
        cpu_hdr_left.append(&eyebrow_label("CPU Utilization"));
        let cpu_breakdown = gtk4::Label::new(Some("User 0.0%  ·  Sys 0.0%  ·  I/O 0.0%"));
        cpu_breakdown.set_xalign(0.0);
        cpu_breakdown.add_css_class("sysscope-muted");
        cpu_breakdown.add_css_class("sysscope-mono-sm");
        cpu_hdr_left.append(&cpu_breakdown);

        let cpu_badge = gtk4::Label::new(Some("0.0%"));
        cpu_badge.set_valign(gtk4::Align::Center);
        cpu_badge.add_css_class("sysscope-pill-accent");
        cpu_badge.add_css_class("sysscope-mono-sm");

        cpu_hdr.append(&cpu_hdr_left);
        cpu_hdr.append(&cpu_badge);
        cpu_card.append(&cpu_hdr);

        let cpu_graph = LiveGraph::new(
            60,
            150,
            Rgb::CPU_RED,
            None,
            ScaleMode::Fixed {
                max: 100.0,
                suffix: "%",
            },
        );
        cpu_card.append(cpu_graph.widget());

        // Network Live Graph Card
        let net_card = card_box(10);
        let net_hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let net_hdr_left = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        net_hdr_left.set_hexpand(true);
        net_hdr_left.append(&eyebrow_label("Network Throughput"));

        let net_legend = gtk4::Box::new(gtk4::Orientation::Horizontal, 14);
        net_legend.append(&legend_item("sysscope-swatch-rx", "Download"));
        net_legend.append(&legend_item("sysscope-swatch-tx", "Upload"));
        net_hdr_left.append(&net_legend);

        let net_badges = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        net_badges.set_valign(gtk4::Align::Center);
        let net_rx_badge = gtk4::Label::new(Some("↓ 0 B/s"));
        net_rx_badge.add_css_class("sysscope-pill");
        net_rx_badge.add_css_class("sysscope-mono-sm");
        let net_tx_badge = gtk4::Label::new(Some("↑ 0 B/s"));
        net_tx_badge.add_css_class("sysscope-pill");
        net_tx_badge.add_css_class("sysscope-mono-sm");
        net_badges.append(&net_rx_badge);
        net_badges.append(&net_tx_badge);

        net_hdr.append(&net_hdr_left);
        net_hdr.append(&net_badges);
        net_card.append(&net_hdr);

        let net_graph = LiveGraph::new(
            60,
            150,
            Rgb::TEAL,
            Some(Rgb::AMBER),
            ScaleMode::AutoRate { min_max: 64.0 * 1024.0 },
        );
        net_card.append(net_graph.widget());

        charts_grid.attach(&cpu_card, 0, 0, 1, 1);
        charts_grid.attach(&net_card, 1, 0, 1, 1);
        content.append(&charts_grid);

        // ---- Row 3: Memory & Swap + System & Hardware Summary ----
        let bottom_grid = gtk4::Grid::builder()
            .column_spacing(12)
            .row_spacing(12)
            .column_homogeneous(true)
            .build();

        // Memory & Swap Card
        let mem_card = card_box(10);
        mem_card.append(&eyebrow_label("Memory & Swap"));

        let ram_bar = UsageBar::new("Physical RAM", Some("sysscope-bar-teal"));
        let swap_bar = UsageBar::new("Swap Space", Some("sysscope-bar-violet"));
        mem_card.append(&ram_bar.container);
        mem_card.append(&swap_bar.container);

        let divider = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        divider.add_css_class("sysscope-divider");
        mem_card.append(&divider);

        let mem_avail_val = gtk4::Label::new(Some("—"));
        let mem_cached_val = gtk4::Label::new(Some("—"));
        mem_card.append(&kv_row("Available RAM", &mem_avail_val));
        mem_card.append(&kv_row("Page Cache & Buffers", &mem_cached_val));

        // Hardware & Runtime Summary Card
        let sys_card = card_box(8);
        sys_card.append(&eyebrow_label("System & Hardware"));

        let uptime_val = gtk4::Label::new(Some("—"));
        let temp_val = gtk4::Label::new(Some("Unavailable"));
        let load_val = gtk4::Label::new(Some("0.00  0.00  0.00"));
        let tasks_val = gtk4::Label::new(Some("—"));

        let cpu_model_val = gtk4::Label::new(Some(&static_info.cpu.model_name));
        let gpu_label = static_info
            .gpus
            .first()
            .map(|g| g.name.as_str())
            .unwrap_or("Not detected");
        let gpu_val = gtk4::Label::new(Some(gpu_label));
        let os_val = gtk4::Label::new(Some(&format!(
            "{} ({})",
            static_info.os_pretty_name, static_info.kernel_version
        )));

        sys_card.append(&kv_row("Uptime", &uptime_val));
        sys_card.append(&kv_row("CPU Temperature", &temp_val));
        sys_card.append(&kv_row("Load Average", &load_val));
        sys_card.append(&kv_row("Processes", &tasks_val));

        let divider2 = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        divider2.add_css_class("sysscope-divider");
        sys_card.append(&divider2);

        sys_card.append(&kv_row("Processor", &cpu_model_val));
        sys_card.append(&kv_row("Graphics", &gpu_val));
        sys_card.append(&kv_row("System", &os_val));

        bottom_grid.attach(&mem_card, 0, 0, 1, 1);
        bottom_grid.attach(&sys_card, 1, 0, 1, 1);
        content.append(&bottom_grid);

        let root = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .hexpand(true)
            .child(&content)
            .build();

        Self {
            root,
            cpu_tile,
            mem_tile,
            disk_tile,
            net_tile,
            cpu_graph,
            cpu_badge,
            cpu_breakdown,
            net_graph,
            net_rx_badge,
            net_tx_badge,
            ram_bar,
            swap_bar,
            mem_cached_val,
            mem_avail_val,
            uptime_val,
            temp_val,
            load_val,
            tasks_val,
        }
    }

    pub fn widget(&self) -> &gtk4::ScrolledWindow {
        &self.root
    }

    pub fn update(&self, snap: &SystemSnapshot) {
        // CPU tile & chart
        let cpu = &snap.cpu;
        let freq_part = cpu
            .avg_freq_mhz
            .map(format_freq_mhz)
            .unwrap_or_else(|| format!("{} threads", cpu.cores.len()));
        let cpu_sub = match cpu.temperature_c {
            Some(t) => format!("{freq_part}  ·  {t:.1}°C"),
            None => freq_part,
        };
        self.cpu_tile
            .set(&format!("{:.1}%", cpu.total_usage), &cpu_sub);
        self.cpu_badge.set_text(&format!("{:.1}%", cpu.total_usage));
        self.cpu_breakdown.set_text(&format!(
            "User {:.1}%  ·  Sys {:.1}%  ·  I/O {:.1}%",
            cpu.user_percent, cpu.system_percent, cpu.iowait_percent
        ));
        self.cpu_graph.push(cpu.total_usage);

        // Memory tile & bars
        let mem = &snap.memory;
        let mem_pct = mem.used_percent();
        self.mem_tile.set(
            &format!("{:.1}%", mem_pct),
            &format!(
                "{} / {}",
                format_bytes_compact(mem.used_bytes),
                format_bytes_compact(mem.total_bytes)
            ),
        );
        self.ram_bar.update(
            mem_pct / 100.0,
            &format!(
                "{} / {} ({:.1}%)",
                format_bytes(mem.used_bytes),
                format_bytes(mem.total_bytes),
                mem_pct
            ),
        );
        if mem.swap_total_bytes > 0 {
            let sw_pct = mem.swap_percent();
            self.swap_bar.update(
                sw_pct / 100.0,
                &format!(
                    "{} / {} ({:.1}%)",
                    format_bytes(mem.swap_used_bytes),
                    format_bytes(mem.swap_total_bytes),
                    sw_pct
                ),
            );
        } else {
            self.swap_bar.update(0.0, "Not configured");
        }
        self.mem_avail_val.set_text(&format_bytes(mem.available_bytes));
        self.mem_cached_val
            .set_text(&format_bytes(mem.cached_bytes.saturating_add(mem.buffers_bytes)));

        // Storage tile
        let st = &snap.storage;
        let st_pct = st.used_percent();
        self.disk_tile.set(
            &format!("{:.1}%", st_pct),
            &format!(
                "{} / {}",
                format_bytes_compact(st.used_bytes),
                format_bytes_compact(st.total_bytes)
            ),
        );

        // Network tile & chart
        let net = &snap.network;
        let rx_str = format_rate(net.total_rx_bytes_per_sec);
        let tx_str = format_rate(net.total_tx_bytes_per_sec);
        self.net_tile
            .set(&format!("↓ {rx_str}"), &format!("↑ {tx_str}"));
        self.net_rx_badge.set_text(&format!("↓ {rx_str}"));
        self.net_tx_badge.set_text(&format!("↑ {tx_str}"));
        self.net_graph
            .push_pair(net.total_rx_bytes_per_sec, net.total_tx_bytes_per_sec);

        // Runtime & sensor summary
        self.uptime_val.set_text(&format_uptime(snap.uptime_secs));
        match (cpu.temperature_c, &cpu.temp_source) {
            (Some(t), Some(src)) => self.temp_val.set_text(&format!("{t:.1}°C ({src})")),
            (Some(t), None) => self.temp_val.set_text(&format!("{t:.1}°C")),
            (None, _) => self.temp_val.set_text("Not available"),
        }
        self.load_val.set_text(&format!(
            "{:.2}  {:.2}  {:.2}",
            cpu.load_avg[0], cpu.load_avg[1], cpu.load_avg[2]
        ));
        self.tasks_val.set_text(&format!(
            "{} total  ({} running)",
            snap.processes.len(),
            cpu.processes_running
        ));
    }
}
