use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;

use crate::models::system::{SystemSnapshot, SystemStaticInfo};
use crate::system::format::format_freq_mhz;
use crate::ui::widgets::live_graph::{LiveGraph, Rgb, ScaleMode};
use crate::ui::widgets::metric_card::{card_box, eyebrow_label, kv_row, StatTile};
use crate::ui::widgets::usage_bar::UsageBar;

#[derive(Clone)]
struct CoreCell {
    bar: UsageBar,
    freq_label: gtk4::Label,
}

/// Detailed CPU telemetry page with overall graph, per-core utilization grid, frequency, and sensors.
#[derive(Clone)]
pub struct CpuPage {
    root: gtk4::ScrolledWindow,
    usage_tile: StatTile,
    freq_tile: StatTile,
    temp_tile: StatTile,
    load_tile: StatTile,
    graph: LiveGraph,
    breakdown_label: gtk4::Label,
    cores_grid: gtk4::Grid,
    core_cells: Rc<RefCell<Vec<CoreCell>>>,
    temp_src_val: gtk4::Label,
}

impl CpuPage {
    pub fn new(static_info: &SystemStaticInfo) -> Self {
        let cpu_info = &static_info.cpu;

        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        content.set_margin_top(14);
        content.set_margin_bottom(18);
        content.set_margin_start(16);
        content.set_margin_end(16);

        // ---- Header Banner Card ----
        let header_card = card_box(6);
        let top_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let model_lbl = gtk4::Label::new(Some(&cpu_info.model_name));
        model_lbl.set_xalign(0.0);
        model_lbl.set_hexpand(true);
        model_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        model_lbl.add_css_class("sysscope-section-title");

        let arch_pill = gtk4::Label::new(Some(&cpu_info.architecture));
        arch_pill.add_css_class("sysscope-pill");
        arch_pill.add_css_class("sysscope-mono-sm");

        let cores_pill = gtk4::Label::new(Some(&format!(
            "{}C / {}T",
            cpu_info.physical_cores, cpu_info.logical_cores
        )));
        cores_pill.add_css_class("sysscope-pill-accent");
        cores_pill.add_css_class("sysscope-mono-sm");

        top_row.append(&model_lbl);
        top_row.append(&arch_pill);
        top_row.append(&cores_pill);
        header_card.append(&eyebrow_label("Processor"));
        header_card.append(&top_row);
        content.append(&header_card);

        // ---- KPI Tiles ----
        let kpi_grid = gtk4::Grid::builder()
            .column_spacing(10)
            .row_spacing(10)
            .column_homogeneous(true)
            .build();

        let usage_tile = StatTile::new("Overall Usage", "0.0%", "User 0.0% · Sys 0.0%");
        let freq_tile = StatTile::new("Frequency", "—", "Current average");
        let temp_tile = StatTile::new("Temperature", "—", "Sensor status");
        let load_tile = StatTile::new("Load Avg (1m)", "0.00", "5m 0.00 · 15m 0.00");

        kpi_grid.attach(&usage_tile.container, 0, 0, 1, 1);
        kpi_grid.attach(&freq_tile.container, 1, 0, 1, 1);
        kpi_grid.attach(&temp_tile.container, 2, 0, 1, 1);
        kpi_grid.attach(&load_tile.container, 3, 0, 1, 1);
        content.append(&kpi_grid);

        // ---- Live Utilization Graph ----
        let graph_card = card_box(10);
        let graph_hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let graph_eyebrow = eyebrow_label("Overall CPU History (60s)");
        graph_eyebrow.set_hexpand(true);
        let breakdown_label = gtk4::Label::new(Some("User 0.0%  ·  System 0.0%  ·  I/O Wait 0.0%"));
        breakdown_label.add_css_class("sysscope-muted");
        breakdown_label.add_css_class("sysscope-mono-sm");
        graph_hdr.append(&graph_eyebrow);
        graph_hdr.append(&breakdown_label);
        graph_card.append(&graph_hdr);

        let graph = LiveGraph::new(
            60,
            170,
            Rgb::CPU_RED,
            None,
            ScaleMode::Fixed {
                max: 100.0,
                suffix: "%",
            },
        );
        graph_card.append(graph.widget());
        content.append(&graph_card);

        // ---- Per-Core Utilization Grid ----
        let cores_card = card_box(10);
        cores_card.append(&eyebrow_label("Per-Core Utilization"));

        let cores_grid = gtk4::Grid::builder()
            .column_spacing(12)
            .row_spacing(10)
            .column_homogeneous(true)
            .build();
        cores_card.append(&cores_grid);
        content.append(&cores_card);

        // ---- Hardware Specifications ----
        let spec_card = card_box(6);
        spec_card.append(&eyebrow_label("Specifications"));

        let vendor_val = gtk4::Label::new(Some(if cpu_info.vendor.is_empty() {
            "Unknown"
        } else {
            &cpu_info.vendor
        }));
        let topology_val = gtk4::Label::new(Some(&format!(
            "{} physical cores, {} logical threads",
            cpu_info.physical_cores, cpu_info.logical_cores
        )));
        let cache_val = gtk4::Label::new(Some(
            cpu_info.cache_size.as_deref().unwrap_or("Not reported"),
        ));
        let freq_range_str = match (cpu_info.min_freq_mhz, cpu_info.max_freq_mhz) {
            (Some(min), Some(max)) => format!("{} – {}", format_freq_mhz(min), format_freq_mhz(max)),
            (None, Some(max)) => format!("Up to {}", format_freq_mhz(max)),
            _ => "Not reported".to_string(),
        };
        let freq_range_val = gtk4::Label::new(Some(&freq_range_str));
        let temp_src_val = gtk4::Label::new(Some("Detecting..."));

        spec_card.append(&kv_row("Vendor", &vendor_val));
        spec_card.append(&kv_row("Architecture", &gtk4::Label::new(Some(&cpu_info.architecture))));
        spec_card.append(&kv_row("Topology", &topology_val));
        spec_card.append(&kv_row("Cache", &cache_val));
        spec_card.append(&kv_row("Frequency Range", &freq_range_val));
        spec_card.append(&kv_row("Thermal Sensor", &temp_src_val));
        content.append(&spec_card);

        let root = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .hexpand(true)
            .child(&content)
            .build();

        Self {
            root,
            usage_tile,
            freq_tile,
            temp_tile,
            load_tile,
            graph,
            breakdown_label,
            cores_grid,
            core_cells: Rc::new(RefCell::new(Vec::new())),
            temp_src_val,
        }
    }

    pub fn widget(&self) -> &gtk4::ScrolledWindow {
        &self.root
    }

    pub fn update(&self, snap: &SystemSnapshot) {
        let cpu = &snap.cpu;

        self.usage_tile.set(
            &format!("{:.1}%", cpu.total_usage),
            &format!("User {:.1}% · Sys {:.1}%", cpu.user_percent, cpu.system_percent),
        );

        match cpu.avg_freq_mhz {
            Some(mhz) => self.freq_tile.set(&format_freq_mhz(mhz), "Average active clock"),
            None => self.freq_tile.set("N/A", "Scaling info unavailable"),
        }

        match (cpu.temperature_c, &cpu.temp_source) {
            (Some(t), Some(src)) => {
                self.temp_tile.set(&format!("{t:.1}°C"), src);
                self.temp_src_val.set_text(src);
            }
            (Some(t), None) => {
                self.temp_tile.set(&format!("{t:.1}°C"), "Thermal sensor");
                self.temp_src_val.set_text("hwmon");
            }
            (None, _) => {
                self.temp_tile.set("N/A", "No CPU sensor exposed");
                self.temp_src_val.set_text("Unavailable");
            }
        }

        self.load_tile.set(
            &format!("{:.2}", cpu.load_avg[0]),
            &format!("5m {:.2} · 15m {:.2}", cpu.load_avg[1], cpu.load_avg[2]),
        );

        self.breakdown_label.set_text(&format!(
            "User {:.1}%  ·  System {:.1}%  ·  I/O Wait {:.1}%",
            cpu.user_percent, cpu.system_percent, cpu.iowait_percent
        ));
        self.graph.push(cpu.total_usage);

        // Lazily initialize per-core cells once we see the exact core count.
        let mut cells = self.core_cells.borrow_mut();
        if cells.len() != cpu.cores.len() {
            while let Some(child) = self.cores_grid.first_child() {
                self.cores_grid.remove(&child);
            }
            cells.clear();

            let cols = if cpu.cores.len() > 8 { 4 } else { 2 };
            for (idx, core) in cpu.cores.iter().enumerate() {
                let cell_box = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
                cell_box.add_css_class("sysscope-card-subtle");

                let bar = UsageBar::new(&format!("Core {}", core.id), None);
                let freq_label = gtk4::Label::new(Some("—"));
                freq_label.set_xalign(0.0);
                freq_label.add_css_class("sysscope-muted");
                freq_label.add_css_class("sysscope-mono-sm");

                cell_box.append(&bar.container);
                cell_box.append(&freq_label);

                let col = (idx % cols) as i32;
                let row = (idx / cols) as i32;
                self.cores_grid.attach(&cell_box, col, row, 1, 1);

                cells.push(CoreCell { bar, freq_label });
            }
        }

        for (cell, core) in cells.iter().zip(cpu.cores.iter()) {
            cell.bar
                .update(core.usage_percent / 100.0, &format!("{:.1}%", core.usage_percent));
            match core.freq_mhz {
                Some(f) => cell.freq_label.set_text(&format_freq_mhz(f)),
                None => cell.freq_label.set_text("—"),
            }
        }
    }
}
