use gtk4::prelude::*;

use crate::models::system::SystemSnapshot;
use crate::system::format::{format_bytes, format_bytes_compact};
use crate::ui::widgets::live_graph::{LiveGraph, Rgb, ScaleMode};
use crate::ui::widgets::metric_card::{card_box, eyebrow_label, kv_row, legend_item};
use crate::ui::widgets::ring_gauge::RingGauge;
use crate::ui::widgets::usage_bar::UsageBar;

/// Bento Memory & Swap page with dual radial gauges, live 60s oscilloscope, and meminfo breakdown.
#[derive(Clone)]
pub struct MemoryPage {
    root: gtk4::ScrolledWindow,
    ram_dial: RingGauge,
    swap_dial: RingGauge,
    graph: LiveGraph,

    ram_bar: UsageBar,
    cache_bar: UsageBar,
    swap_bar: UsageBar,

    total_val: gtk4::Label,
    used_val: gtk4::Label,
    avail_val: gtk4::Label,
    free_val: gtk4::Label,
    cached_val: gtk4::Label,
    buffers_val: gtk4::Label,
    swap_total_val: gtk4::Label,
    swap_used_val: gtk4::Label,
    swap_free_val: gtk4::Label,
}

impl MemoryPage {
    pub fn new() -> Self {
        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 14);
        content.set_margin_top(14);
        content.set_margin_bottom(16);
        content.set_margin_start(16);
        content.set_margin_end(16);

        // ---- Bento Hero Row: 4-col Dual Dials + 8-col Dual-Series Live Oscilloscope ----
        let hero_grid = gtk4::Grid::builder()
            .column_spacing(14)
            .row_spacing(14)
            .column_homogeneous(true)
            .build();

        let dials_card = card_box(10);
        dials_card.append(&eyebrow_label("Live Allocation"));

        let dials_row = gtk4::Grid::builder()
            .column_spacing(8)
            .column_homogeneous(true)
            .build();
        let ram_dial = RingGauge::new(136, Rgb::TEAL, "RAM");
        let swap_dial = RingGauge::new(136, Rgb::VIOLET, "SWAP");
        dials_row.attach(ram_dial.widget(), 0, 0, 1, 1);
        dials_row.attach(swap_dial.widget(), 1, 0, 1, 1);
        dials_card.append(&dials_row);

        let ram_bar = UsageBar::new("Active RAM", Some("sysscope-bar-teal"));
        let cache_bar = UsageBar::new("Page Cache & Buffers", Some("sysscope-bar-blue"));
        let swap_bar = UsageBar::new("Swap Space", Some("sysscope-bar-violet"));
        dials_card.append(&ram_bar.container);
        dials_card.append(&cache_bar.container);
        dials_card.append(&swap_bar.container);

        let graph_card = card_box(10);
        let hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let title = eyebrow_label("Memory & Swap Oscilloscope (60s)");
        title.set_hexpand(true);

        let legend = gtk4::Box::new(gtk4::Orientation::Horizontal, 14);
        legend.append(&legend_item("sysscope-swatch-mem", "RAM"));
        legend.append(&legend_item("sysscope-swatch-swap", "Swap"));

        hdr.append(&title);
        hdr.append(&legend);
        graph_card.append(&hdr);

        let graph = LiveGraph::new(
            60,
            235,
            Rgb::TEAL,
            Some(Rgb::VIOLET),
            ScaleMode::Fixed {
                max: 100.0,
                suffix: "%",
            },
        );
        graph_card.append(graph.widget());

        hero_grid.attach(&dials_card, 0, 0, 5, 1);
        hero_grid.attach(&graph_card, 5, 0, 7, 1);
        content.append(&hero_grid);

        // ---- Detailed `/proc/meminfo` Breakdown (2-column card) ----
        let details_grid = gtk4::Grid::builder()
            .column_spacing(14)
            .row_spacing(14)
            .column_homogeneous(true)
            .build();

        let ram_details = card_box(8);
        ram_details.append(&eyebrow_label("Physical RAM Details"));
        let total_val = gtk4::Label::new(Some("—"));
        let used_val = gtk4::Label::new(Some("—"));
        let avail_val = gtk4::Label::new(Some("—"));
        let free_val = gtk4::Label::new(Some("—"));
        let cached_val = gtk4::Label::new(Some("—"));
        let buffers_val = gtk4::Label::new(Some("—"));

        ram_details.append(&kv_row("Total Physical RAM", &total_val));
        ram_details.append(&kv_row("Used RAM", &used_val));
        ram_details.append(&kv_row("Available RAM", &avail_val));
        ram_details.append(&kv_row("Unallocated Free", &free_val));
        ram_details.append(&kv_row("Page Cache", &cached_val));
        ram_details.append(&kv_row("Kernel Buffers", &buffers_val));

        let swap_details = card_box(8);
        swap_details.append(&eyebrow_label("Swap & Virtual Memory"));
        let swap_total_val = gtk4::Label::new(Some("—"));
        let swap_used_val = gtk4::Label::new(Some("—"));
        let swap_free_val = gtk4::Label::new(Some("—"));

        swap_details.append(&kv_row("Swap Total", &swap_total_val));
        swap_details.append(&kv_row("Swap Used", &swap_used_val));
        swap_details.append(&kv_row("Swap Free", &swap_free_val));

        details_grid.attach(&ram_details, 0, 0, 1, 1);
        details_grid.attach(&swap_details, 1, 0, 1, 1);
        content.append(&details_grid);

        let root = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .hexpand(true)
            .child(&content)
            .build();

        Self {
            root,
            ram_dial,
            swap_dial,
            graph,
            ram_bar,
            cache_bar,
            swap_bar,
            total_val,
            used_val,
            avail_val,
            free_val,
            cached_val,
            buffers_val,
            swap_total_val,
            swap_used_val,
            swap_free_val,
        }
    }

    pub fn widget(&self) -> &gtk4::ScrolledWindow {
        &self.root
    }

    pub fn update(&self, snap: &SystemSnapshot) {
        let m = &snap.memory;
        let used_pct = m.used_percent();
        let swap_pct = m.swap_percent();
        let cache_total = m.cached_bytes.saturating_add(m.buffers_bytes);
        let cache_pct = if m.total_bytes > 0 {
            (cache_total as f64 / m.total_bytes as f64 * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };

        self.ram_dial.update(
            used_pct / 100.0,
            &format!("{:.0}%", used_pct),
            &format_bytes_compact(m.used_bytes),
        );
        if m.swap_total_bytes > 0 {
            self.swap_dial.update(
                swap_pct / 100.0,
                &format!("{:.0}%", swap_pct),
                &format_bytes_compact(m.swap_used_bytes),
            );
        } else {
            self.swap_dial.update(0.0, "OFF", "No swap");
        }

        self.graph.push_pair(used_pct, swap_pct);

        self.ram_bar.update(
            used_pct / 100.0,
            &format!("{} ({:.1}%)", format_bytes(m.used_bytes), used_pct),
        );
        self.cache_bar.update(
            cache_pct / 100.0,
            &format!("{} ({:.1}%)", format_bytes(cache_total), cache_pct),
        );
        if m.swap_total_bytes > 0 {
            self.swap_bar.update(
                swap_pct / 100.0,
                &format!("{} ({:.1}%)", format_bytes(m.swap_used_bytes), swap_pct),
            );
        } else {
            self.swap_bar.update(0.0, "Disabled");
        }

        self.total_val.set_text(&format_bytes(m.total_bytes));
        self.used_val.set_text(&format_bytes(m.used_bytes));
        self.avail_val.set_text(&format_bytes(m.available_bytes));
        self.free_val.set_text(&format_bytes(m.free_bytes));
        self.cached_val.set_text(&format_bytes(m.cached_bytes));
        self.buffers_val.set_text(&format_bytes(m.buffers_bytes));
        self.swap_total_val.set_text(&format_bytes(m.swap_total_bytes));
        self.swap_used_val.set_text(&format_bytes(m.swap_used_bytes));
        self.swap_free_val.set_text(&format_bytes(m.swap_free_bytes));
    }
}
