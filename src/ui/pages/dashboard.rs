use gtk4::prelude::*;

use crate::models::system::{SystemSnapshot, SystemStaticInfo};
use crate::system::format::{
    format_bytes, format_bytes_compact, format_freq_mhz, format_rate, format_uptime,
};
use crate::ui::widgets::core_heatmap::CoreHeatmap;
use crate::ui::widgets::live_graph::{LiveGraph, Rgb, ScaleMode};
use crate::ui::widgets::metric_card::{card_box, eyebrow_label, kv_row, legend_item};
use crate::ui::widgets::ring_gauge::RingGauge;
use crate::ui::widgets::usage_bar::UsageBar;

#[derive(Clone)]
struct TopProcRow {
    name_lbl: gtk4::Label,
    stats_lbl: gtk4::Label,
    bar: gtk4::ProgressBar,
}

/// Asymmetric 12-column Bento Cockpit Dashboard featuring live CPU & Network oscilloscopes,
/// real-time per-core spectrum heatmap, dual Cairo radial dials, top processes, and vitals.
#[derive(Clone)]
pub struct DashboardPage {
    root: gtk4::ScrolledWindow,

    // Hero CPU oscilloscope + core spectrum
    cpu_hero_val: gtk4::Label,
    cpu_freq_pill: gtk4::Label,
    cpu_temp_pill: gtk4::Label,
    cpu_breakdown: gtk4::Label,
    cpu_graph: LiveGraph,
    core_heatmap: CoreHeatmap,

    // Network oscilloscope
    net_rx_pill: gtk4::Label,
    net_tx_pill: gtk4::Label,
    net_totals_lbl: gtk4::Label,
    net_graph: LiveGraph,

    // Precision radial dials
    mem_dial: RingGauge,
    mem_meta_lbl: gtk4::Label,
    disk_dial: RingGauge,
    disk_meta_lbl: gtk4::Label,

    // Swap + Top processes + Hardware pulse
    swap_bar: UsageBar,
    top_procs: Vec<TopProcRow>,
    uptime_val: gtk4::Label,
    load_val: gtk4::Label,
    tasks_val: gtk4::Label,
}

impl DashboardPage {
    pub fn new(static_info: &SystemStaticInfo) -> Self {
        let bento = gtk4::Grid::builder()
            .column_spacing(14)
            .row_spacing(14)
            .column_homogeneous(true)
            .margin_top(14)
            .margin_bottom(16)
            .margin_start(16)
            .margin_end(16)
            .build();

        // =====================================================================
        // LEFT COLUMN (7 / 12 cols): Hero CPU Oscilloscope + Network Oscilloscope
        // =====================================================================
        let left_col = gtk4::Box::new(gtk4::Orientation::Vertical, 14);
        left_col.set_hexpand(true);

        // ---- Hero CPU Cockpit Card ----
        let cpu_card = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
        cpu_card.add_css_class("sysscope-card-hero");
        cpu_card.set_hexpand(true);

        let cpu_top = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        let cpu_title_col = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        cpu_title_col.set_hexpand(true);
        cpu_title_col.append(&eyebrow_label("CPU Telemetry"));

        let cpu_model_lbl = gtk4::Label::new(Some(&static_info.cpu.model_name));
        cpu_model_lbl.set_xalign(0.0);
        cpu_model_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        cpu_model_lbl.add_css_class("sysscope-muted");
        cpu_title_col.append(&cpu_model_lbl);

        let cpu_pills = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        cpu_pills.set_valign(gtk4::Align::Start);

        let cpu_freq_pill = gtk4::Label::new(Some("—"));
        cpu_freq_pill.add_css_class("sysscope-pill");
        cpu_freq_pill.add_css_class("sysscope-mono-sm");

        let cpu_temp_pill = gtk4::Label::new(Some("—"));
        cpu_temp_pill.add_css_class("sysscope-pill-accent");
        cpu_temp_pill.add_css_class("sysscope-mono-sm");

        cpu_pills.append(&cpu_freq_pill);
        cpu_pills.append(&cpu_temp_pill);

        cpu_top.append(&cpu_title_col);
        cpu_top.append(&cpu_pills);
        cpu_card.append(&cpu_top);

        let cpu_readout_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        let cpu_hero_val = gtk4::Label::new(Some("0.0%"));
        cpu_hero_val.set_xalign(0.0);
        cpu_hero_val.add_css_class("sysscope-hero-value");

        let cpu_breakdown = gtk4::Label::new(Some("User 0.0%  ·  Sys 0.0%  ·  I/O 0.0%"));
        cpu_breakdown.set_xalign(1.0);
        cpu_breakdown.set_hexpand(true);
        cpu_breakdown.set_valign(gtk4::Align::End);
        cpu_breakdown.add_css_class("sysscope-muted");
        cpu_breakdown.add_css_class("sysscope-mono-sm");

        cpu_readout_row.append(&cpu_hero_val);
        cpu_readout_row.append(&cpu_breakdown);
        cpu_card.append(&cpu_readout_row);

        let cpu_graph = LiveGraph::new(
            60,
            175,
            Rgb::CPU_RED,
            None,
            ScaleMode::Fixed {
                max: 100.0,
                suffix: "%",
            },
        );
        cpu_card.append(cpu_graph.widget());

        // Per-core real-time spectrum strip right inside the Hero CPU card
        let spectrum_hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let spectrum_lbl = eyebrow_label("Core Load Spectrum");
        spectrum_lbl.set_hexpand(true);
        let threads_lbl = gtk4::Label::new(Some(&format!(
            "{}C / {}T",
            static_info.cpu.physical_cores, static_info.cpu.logical_cores
        )));
        threads_lbl.add_css_class("sysscope-muted");
        threads_lbl.add_css_class("sysscope-mono-sm");
        spectrum_hdr.append(&spectrum_lbl);
        spectrum_hdr.append(&threads_lbl);
        cpu_card.append(&spectrum_hdr);

        let core_heatmap = CoreHeatmap::new(46);
        cpu_card.append(core_heatmap.widget());

        left_col.append(&cpu_card);

        // ---- Network Oscilloscope Card ----
        let net_card = card_box(10);
        let net_top = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let net_left = gtk4::Box::new(gtk4::Orientation::Vertical, 3);
        net_left.set_hexpand(true);
        net_left.append(&eyebrow_label("Network Oscilloscope"));

        let net_legend = gtk4::Box::new(gtk4::Orientation::Horizontal, 14);
        net_legend.append(&legend_item("sysscope-swatch-rx", "Download"));
        net_legend.append(&legend_item("sysscope-swatch-tx", "Upload"));
        net_left.append(&net_legend);

        let net_pills = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        net_pills.set_valign(gtk4::Align::Center);
        let net_rx_pill = gtk4::Label::new(Some("↓ 0 B/s"));
        net_rx_pill.add_css_class("sysscope-pill");
        net_rx_pill.add_css_class("sysscope-mono-sm");
        let net_tx_pill = gtk4::Label::new(Some("↑ 0 B/s"));
        net_tx_pill.add_css_class("sysscope-pill");
        net_tx_pill.add_css_class("sysscope-mono-sm");
        net_pills.append(&net_rx_pill);
        net_pills.append(&net_tx_pill);

        net_top.append(&net_left);
        net_top.append(&net_pills);
        net_card.append(&net_top);

        let net_graph = LiveGraph::new(
            60,
            135,
            Rgb::TEAL,
            Some(Rgb::AMBER),
            ScaleMode::AutoRate {
                min_max: 64.0 * 1024.0,
            },
        );
        net_card.append(net_graph.widget());

        let net_totals_lbl = gtk4::Label::new(Some("Session RX 0 B  ·  TX 0 B"));
        net_totals_lbl.set_xalign(0.0);
        net_totals_lbl.add_css_class("sysscope-muted");
        net_totals_lbl.add_css_class("sysscope-mono-sm");
        net_card.append(&net_totals_lbl);

        left_col.append(&net_card);

        // =====================================================================
        // RIGHT COLUMN (5 / 12 cols): Dual Radial Dials + Top Processes + Pulse
        // =====================================================================
        let right_col = gtk4::Box::new(gtk4::Orientation::Vertical, 14);
        right_col.set_hexpand(true);

        // ---- Dual Radial Dial Row (Memory + Storage) ----
        let dials_grid = gtk4::Grid::builder()
            .column_spacing(12)
            .column_homogeneous(true)
            .build();

        let mem_card = card_box(6);
        mem_card.append(&eyebrow_label("Memory"));
        let mem_dial = RingGauge::new(138, Rgb::TEAL, "RAM");
        mem_card.append(mem_dial.widget());
        let mem_meta_lbl = gtk4::Label::new(Some("— / —"));
        mem_meta_lbl.set_halign(gtk4::Align::Center);
        mem_meta_lbl.add_css_class("sysscope-muted");
        mem_meta_lbl.add_css_class("sysscope-mono-sm");
        mem_card.append(&mem_meta_lbl);

        let disk_card = card_box(6);
        disk_card.append(&eyebrow_label("Storage"));
        let disk_dial = RingGauge::new(138, Rgb::BLUE, "DISK");
        disk_card.append(disk_dial.widget());
        let disk_meta_lbl = gtk4::Label::new(Some("— / —"));
        disk_meta_lbl.set_halign(gtk4::Align::Center);
        disk_meta_lbl.add_css_class("sysscope-muted");
        disk_meta_lbl.add_css_class("sysscope-mono-sm");
        disk_card.append(&disk_meta_lbl);

        dials_grid.attach(&mem_card, 0, 0, 1, 1);
        dials_grid.attach(&disk_card, 1, 0, 1, 1);
        right_col.append(&dials_grid);

        // ---- Top 4 Active Processes Card ----
        let procs_card = card_box(8);
        procs_card.append(&eyebrow_label("Top Processes (Live)"));

        let mut top_procs = Vec::with_capacity(4);
        for _ in 0..4 {
            let item = gtk4::Box::new(gtk4::Orientation::Vertical, 3);
            let row_hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
            let name_lbl = gtk4::Label::new(Some("—"));
            name_lbl.set_xalign(0.0);
            name_lbl.set_hexpand(true);
            name_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);

            let stats_lbl = gtk4::Label::new(Some("0.0% · 0 B"));
            stats_lbl.set_xalign(1.0);
            stats_lbl.add_css_class("sysscope-muted");
            stats_lbl.add_css_class("sysscope-mono-sm");

            row_hdr.append(&name_lbl);
            row_hdr.append(&stats_lbl);

            let bar = gtk4::ProgressBar::new();
            bar.add_css_class("sysscope-bar");
            bar.add_css_class("sysscope-bar-teal");

            item.append(&row_hdr);
            item.append(&bar);
            procs_card.append(&item);

            top_procs.push(TopProcRow {
                name_lbl,
                stats_lbl,
                bar,
            });
        }
        right_col.append(&procs_card);

        // ---- System Pulse & Swap Card ----
        let pulse_card = card_box(8);
        pulse_card.append(&eyebrow_label("System Pulse"));

        let swap_bar = UsageBar::new("Swap Space", Some("sysscope-bar-violet"));
        pulse_card.append(&swap_bar.container);

        let div = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        div.add_css_class("sysscope-divider");
        pulse_card.append(&div);

        let uptime_val = gtk4::Label::new(Some("—"));
        let load_val = gtk4::Label::new(Some("0.00  0.00  0.00"));
        let tasks_val = gtk4::Label::new(Some("—"));
        let gpu_text = static_info
            .gpus
            .first()
            .map(|g| g.name.as_str())
            .unwrap_or("Integrated / Not detected");
        let gpu_val = gtk4::Label::new(Some(gpu_text));
        let os_val = gtk4::Label::new(Some(&format!(
            "{} · {}",
            static_info.os_name, static_info.kernel_version
        )));

        pulse_card.append(&kv_row("Uptime", &uptime_val));
        pulse_card.append(&kv_row("Load Avg", &load_val));
        pulse_card.append(&kv_row("Processes", &tasks_val));
        pulse_card.append(&kv_row("GPU", &gpu_val));
        pulse_card.append(&kv_row("OS / Kernel", &os_val));
        right_col.append(&pulse_card);

        // Assemble asymmetric 7 + 5 Bento Grid
        bento.attach(&left_col, 0, 0, 7, 1);
        bento.attach(&right_col, 7, 0, 5, 1);

        let root = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .hexpand(true)
            .child(&bento)
            .build();

        Self {
            root,
            cpu_hero_val,
            cpu_freq_pill,
            cpu_temp_pill,
            cpu_breakdown,
            cpu_graph,
            core_heatmap,
            net_rx_pill,
            net_tx_pill,
            net_totals_lbl,
            net_graph,
            mem_dial,
            mem_meta_lbl,
            disk_dial,
            disk_meta_lbl,
            swap_bar,
            top_procs,
            uptime_val,
            load_val,
            tasks_val,
        }
    }

    pub fn widget(&self) -> &gtk4::ScrolledWindow {
        &self.root
    }

    pub fn update(&self, snap: &SystemSnapshot) {
        // CPU hero, oscilloscope & live core spectrum
        let cpu = &snap.cpu;
        self.cpu_hero_val.set_text(&format!("{:.1}%", cpu.total_usage));
        self.cpu_breakdown.set_text(&format!(
            "User {:.1}%  ·  Sys {:.1}%  ·  I/O {:.1}%",
            cpu.user_percent, cpu.system_percent, cpu.iowait_percent
        ));
        match cpu.avg_freq_mhz {
            Some(f) => self.cpu_freq_pill.set_text(&format_freq_mhz(f)),
            None => self.cpu_freq_pill.set_text("—"),
        }
        match cpu.temperature_c {
            Some(t) => {
                self.cpu_temp_pill.set_visible(true);
                self.cpu_temp_pill.set_text(&format!("{t:.1}°C"));
            }
            None => self.cpu_temp_pill.set_visible(false),
        }
        self.cpu_graph.push(cpu.total_usage);

        let core_usages: Vec<f64> = cpu.cores.iter().map(|c| c.usage_percent).collect();
        self.core_heatmap.update(&core_usages);

        // Network oscilloscope
        let net = &snap.network;
        self.net_rx_pill
            .set_text(&format!("↓ {}", format_rate(net.total_rx_bytes_per_sec)));
        self.net_tx_pill
            .set_text(&format!("↑ {}", format_rate(net.total_tx_bytes_per_sec)));
        self.net_totals_lbl.set_text(&format!(
            "Total RX {}  ·  Total TX {}",
            format_bytes(net.total_rx_bytes),
            format_bytes(net.total_tx_bytes)
        ));
        self.net_graph
            .push_pair(net.total_rx_bytes_per_sec, net.total_tx_bytes_per_sec);

        // Memory radial dial + Swap bar
        let mem = &snap.memory;
        let mem_pct = mem.used_percent();
        self.mem_dial.update(
            mem_pct / 100.0,
            &format!("{:.0}%", mem_pct),
            &format_bytes_compact(mem.used_bytes),
        );
        self.mem_meta_lbl.set_text(&format!(
            "{} / {}",
            format_bytes_compact(mem.used_bytes),
            format_bytes_compact(mem.total_bytes)
        ));

        if mem.swap_total_bytes > 0 {
            let sw_pct = mem.swap_percent();
            self.swap_bar.update(
                sw_pct / 100.0,
                &format!(
                    "{} / {} ({:.0}%)",
                    format_bytes_compact(mem.swap_used_bytes),
                    format_bytes_compact(mem.swap_total_bytes),
                    sw_pct
                ),
            );
        } else {
            self.swap_bar.update(0.0, "Disabled");
        }

        // Storage radial dial (adaptive color when disk fills up)
        let st = &snap.storage;
        let st_pct = st.used_percent();
        if st_pct >= 90.0 {
            self.disk_dial.set_color(Rgb::CPU_RED);
        } else if st_pct >= 78.0 {
            self.disk_dial.set_color(Rgb::AMBER);
        } else {
            self.disk_dial.set_color(Rgb::BLUE);
        }
        self.disk_dial.update(
            st_pct / 100.0,
            &format!("{:.0}%", st_pct),
            &format_bytes_compact(st.used_bytes),
        );
        self.disk_meta_lbl.set_text(&format!(
            "{} / {}",
            format_bytes_compact(st.used_bytes),
            format_bytes_compact(st.total_bytes)
        ));

        // Top 4 processes by CPU (with memory tie-breaker)
        let mut top_indices: Vec<usize> = (0..snap.processes.len()).collect();
        top_indices.sort_by(|&a, &b| {
            let pa = &snap.processes[a];
            let pb = &snap.processes[b];
            pb.cpu_percent
                .total_cmp(&pa.cpu_percent)
                .then_with(|| pb.memory_bytes.cmp(&pa.memory_bytes))
        });

        for (slot, row) in self.top_procs.iter().enumerate() {
            if let Some(&idx) = top_indices.get(slot) {
                let p = &snap.processes[idx];
                row.name_lbl.set_text(&p.name);
                row.stats_lbl.set_text(&format!(
                    "{:.1}% · {}",
                    p.cpu_percent,
                    format_bytes_compact(p.memory_bytes)
                ));
                row.bar
                    .set_fraction((p.cpu_percent / 100.0).clamp(0.02, 1.0));
            } else {
                row.name_lbl.set_text("—");
                row.stats_lbl.set_text("—");
                row.bar.set_fraction(0.0);
            }
        }

        // System pulse
        self.uptime_val.set_text(&format_uptime(snap.uptime_secs));
        self.load_val.set_text(&format!(
            "{:.2}  {:.2}  {:.2}",
            cpu.load_avg[0], cpu.load_avg[1], cpu.load_avg[2]
        ));
        self.tasks_val.set_text(&format!(
            "{} total ({} running)",
            snap.processes.len(),
            cpu.processes_running
        ));
    }
}
