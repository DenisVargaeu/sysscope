use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;

use crate::models::system::{SystemSnapshot, SystemStaticInfo};
use crate::system::format::format_freq_mhz;
use crate::ui::widgets::live_graph::{LiveGraph, Rgb, ScaleMode};
use crate::ui::widgets::metric_card::{card_box, eyebrow_label, kv_row};
use crate::ui::widgets::ring_gauge::RingGauge;
use crate::ui::widgets::usage_bar::UsageBar;

#[derive(Clone)]
struct CoreCell {
    bar: UsageBar,
    freq_label: gtk4::Label,
}

/// Bento CPU telemetry page with radial CPU dial, live oscilloscope, per-core grid, and specs.
#[derive(Clone)]
pub struct CpuPage {
    root: gtk4::ScrolledWindow,
    cpu_dial: RingGauge,
    freq_val: gtk4::Label,
    temp_val: gtk4::Label,
    load_val: gtk4::Label,
    graph: LiveGraph,
    breakdown_label: gtk4::Label,
    cores_grid: gtk4::Grid,
    core_cells: Rc<RefCell<Vec<CoreCell>>>,
    temp_src_val: gtk4::Label,
}

impl CpuPage {
    pub fn new(static_info: &SystemStaticInfo) -> Self {
        let cpu_info = &static_info.cpu;

        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 14);
        content.set_margin_top(14);
        content.set_margin_bottom(16);
        content.set_margin_start(16);
        content.set_margin_end(16);

        // ---- Bento Hero Row: 4-col Radial Dial Cockpit + 8-col Live Oscilloscope ----
        let hero_grid = gtk4::Grid::builder()
            .column_spacing(14)
            .row_spacing(14)
            .column_homogeneous(true)
            .build();

        let dial_card = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        dial_card.add_css_class("sysscope-card-hero");

        let dial_hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let dial_eye = eyebrow_label("CPU Load");
        dial_eye.set_hexpand(true);
        let cores_pill = gtk4::Label::new(Some(&format!(
            "{}C / {}T",
            cpu_info.physical_cores, cpu_info.logical_cores
        )));
        cores_pill.add_css_class("sysscope-pill-accent");
        cores_pill.add_css_class("sysscope-mono-sm");
        dial_hdr.append(&dial_eye);
        dial_hdr.append(&cores_pill);
        dial_card.append(&dial_hdr);

        let cpu_dial = RingGauge::new(152, Rgb::CPU_RED, &cpu_info.architecture);
        dial_card.append(cpu_dial.widget());

        let freq_val = gtk4::Label::new(Some("—"));
        let temp_val = gtk4::Label::new(Some("N/A"));
        let load_val = gtk4::Label::new(Some("0.00  0.00  0.00"));
        dial_card.append(&kv_row("Clock", &freq_val));
        dial_card.append(&kv_row("Temperature", &temp_val));
        dial_card.append(&kv_row("Load Avg", &load_val));

        // Right 8 cols: Model header + Live 60s Oscilloscope
        let graph_card = card_box(10);
        let top_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let title_col = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        title_col.set_hexpand(true);
        title_col.append(&eyebrow_label("Processor Oscilloscope (60s)"));

        let model_lbl = gtk4::Label::new(Some(&cpu_info.model_name));
        model_lbl.set_xalign(0.0);
        model_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        model_lbl.add_css_class("sysscope-section-title");
        title_col.append(&model_lbl);

        let breakdown_label = gtk4::Label::new(Some("User 0.0% · Sys 0.0% · I/O 0.0%"));
        breakdown_label.set_valign(gtk4::Align::End);
        breakdown_label.add_css_class("sysscope-muted");
        breakdown_label.add_css_class("sysscope-mono-sm");

        top_row.append(&title_col);
        top_row.append(&breakdown_label);
        graph_card.append(&top_row);

        let graph = LiveGraph::new(
            60,
            210,
            Rgb::CPU_RED,
            None,
            ScaleMode::Fixed {
                max: 100.0,
                suffix: "%",
            },
        );
        graph_card.append(graph.widget());

        hero_grid.attach(&dial_card, 0, 0, 4, 1);
        hero_grid.attach(&graph_card, 4, 0, 8, 1);
        content.append(&hero_grid);

        // ---- Per-Core Utilization Grid ----
        let cores_card = card_box(10);
        cores_card.append(&eyebrow_label("Per-Core Telemetry"));

        let cores_grid = gtk4::Grid::builder()
            .column_spacing(12)
            .row_spacing(10)
            .column_homogeneous(true)
            .build();
        cores_card.append(&cores_grid);
        content.append(&cores_card);

        // ---- Hardware Specifications ----
        let spec_card = card_box(6);
        spec_card.append(&eyebrow_label("Hardware Specifications"));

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
            cpu_dial,
            freq_val,
            temp_val,
            load_val,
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

        let sub = cpu
            .avg_freq_mhz
            .map(format_freq_mhz)
            .unwrap_or_else(|| "ACTIVE".to_string());
        self.cpu_dial
            .update(cpu.total_usage / 100.0, &format!("{:.1}%", cpu.total_usage), &sub);

        match cpu.avg_freq_mhz {
            Some(mhz) => self.freq_val.set_text(&format_freq_mhz(mhz)),
            None => self.freq_val.set_text("Unavailable"),
        }

        match (cpu.temperature_c, &cpu.temp_source) {
            (Some(t), Some(src)) => {
                self.temp_val.set_text(&format!("{t:.1}°C"));
                self.temp_src_val.set_text(src);
            }
            (Some(t), None) => {
                self.temp_val.set_text(&format!("{t:.1}°C"));
                self.temp_src_val.set_text("hwmon");
            }
            (None, _) => {
                self.temp_val.set_text("N/A");
                self.temp_src_val.set_text("Unavailable");
            }
        }

        self.load_val.set_text(&format!(
            "{:.2}  {:.2}  {:.2}",
            cpu.load_avg[0], cpu.load_avg[1], cpu.load_avg[2]
        ));

        self.breakdown_label.set_text(&format!(
            "User {:.1}%  ·  Sys {:.1}%  ·  I/O {:.1}%",
            cpu.user_percent, cpu.system_percent, cpu.iowait_percent
        ));
        self.graph.push(cpu.total_usage);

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
