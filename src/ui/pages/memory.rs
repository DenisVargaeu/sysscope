use gtk4::prelude::*;

use crate::models::system::SystemSnapshot;
use crate::system::format::{format_bytes, format_bytes_compact};
use crate::ui::widgets::live_graph::{LiveGraph, Rgb, ScaleMode};
use crate::ui::widgets::metric_card::{card_box, eyebrow_label, kv_row, legend_item, StatTile};
use crate::ui::widgets::usage_bar::UsageBar;

/// Memory and swap monitoring page with live graph and detailed `/proc/meminfo` breakdown.
#[derive(Clone)]
pub struct MemoryPage {
    root: gtk4::ScrolledWindow,
    used_tile: StatTile,
    avail_tile: StatTile,
    cache_tile: StatTile,
    swap_tile: StatTile,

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
        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        content.set_margin_top(14);
        content.set_margin_bottom(18);
        content.set_margin_start(16);
        content.set_margin_end(16);

        // ---- Row 1: KPI Tiles ----
        let kpi_grid = gtk4::Grid::builder()
            .column_spacing(10)
            .row_spacing(10)
            .column_homogeneous(true)
            .build();

        let used_tile = StatTile::new("Used RAM", "—", "0.0% of total");
        let avail_tile = StatTile::new("Available", "—", "Ready for apps");
        let cache_tile = StatTile::new("Cache & Buffers", "—", "Reclaimable");
        let swap_tile = StatTile::new("Swap Used", "—", "Virtual memory");

        kpi_grid.attach(&used_tile.container, 0, 0, 1, 1);
        kpi_grid.attach(&avail_tile.container, 1, 0, 1, 1);
        kpi_grid.attach(&cache_tile.container, 2, 0, 1, 1);
        kpi_grid.attach(&swap_tile.container, 3, 0, 1, 1);
        content.append(&kpi_grid);

        // ---- Row 2: Live Memory & Swap Graph ----
        let graph_card = card_box(10);
        let hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let title = eyebrow_label("Memory & Swap History (60s)");
        title.set_hexpand(true);

        let legend = gtk4::Box::new(gtk4::Orientation::Horizontal, 14);
        legend.append(&legend_item("sysscope-swatch-mem", "RAM"));
        legend.append(&legend_item("sysscope-swatch-swap", "Swap"));

        hdr.append(&title);
        hdr.append(&legend);
        graph_card.append(&hdr);

        let graph = LiveGraph::new(
            60,
            175,
            Rgb::TEAL,
            Some(Rgb::VIOLET),
            ScaleMode::Fixed {
                max: 100.0,
                suffix: "%",
            },
        );
        graph_card.append(graph.widget());
        content.append(&graph_card);

        // ---- Row 3: Utilization Bars + Detailed Breakdown ----
        let lower_grid = gtk4::Grid::builder()
            .column_spacing(12)
            .row_spacing(12)
            .column_homogeneous(true)
            .build();

        let bars_card = card_box(12);
        bars_card.append(&eyebrow_label("Utilization Breakdown"));

        let ram_bar = UsageBar::new("Active / Used RAM", Some("sysscope-bar-teal"));
        let cache_bar = UsageBar::new("Page Cache & Buffers", Some("sysscope-bar-blue"));
        let swap_bar = UsageBar::new("Swap Allocation", Some("sysscope-bar-violet"));

        bars_card.append(&ram_bar.container);
        bars_card.append(&cache_bar.container);
        bars_card.append(&swap_bar.container);

        let details_card = card_box(6);
        details_card.append(&eyebrow_label("Memory Details"));

        let total_val = gtk4::Label::new(Some("—"));
        let used_val = gtk4::Label::new(Some("—"));
        let avail_val = gtk4::Label::new(Some("—"));
        let free_val = gtk4::Label::new(Some("—"));
        let cached_val = gtk4::Label::new(Some("—"));
        let buffers_val = gtk4::Label::new(Some("—"));
        let swap_total_val = gtk4::Label::new(Some("—"));
        let swap_used_val = gtk4::Label::new(Some("—"));
        let swap_free_val = gtk4::Label::new(Some("—"));

        details_card.append(&kv_row("Total Physical RAM", &total_val));
        details_card.append(&kv_row("Used RAM", &used_val));
        details_card.append(&kv_row("Available RAM", &avail_val));
        details_card.append(&kv_row("Unallocated Free", &free_val));
        details_card.append(&kv_row("Page Cache", &cached_val));
        details_card.append(&kv_row("Kernel Buffers", &buffers_val));

        let div = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        div.add_css_class("sysscope-divider");
        details_card.append(&div);

        details_card.append(&kv_row("Swap Total", &swap_total_val));
        details_card.append(&kv_row("Swap Used", &swap_used_val));
        details_card.append(&kv_row("Swap Free", &swap_free_val));

        lower_grid.attach(&bars_card, 0, 0, 1, 1);
        lower_grid.attach(&details_card, 1, 0, 1, 1);
        content.append(&lower_grid);

        let root = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .hexpand(true)
            .child(&content)
            .build();

        Self {
            root,
            used_tile,
            avail_tile,
            cache_tile,
            swap_tile,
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

        self.used_tile.set(
            &format_bytes_compact(m.used_bytes),
            &format!("{:.1}% of {}", used_pct, format_bytes_compact(m.total_bytes)),
        );
        self.avail_tile.set(
            &format_bytes_compact(m.available_bytes),
            &format!("{:.1}% available", 100.0 - used_pct),
        );
        self.cache_tile.set(
            &format_bytes_compact(cache_total),
            &format!("{:.1}% of total RAM", cache_pct),
        );
        if m.swap_total_bytes > 0 {
            self.swap_tile.set(
                &format_bytes_compact(m.swap_used_bytes),
                &format!("{:.1}% of {}", swap_pct, format_bytes_compact(m.swap_total_bytes)),
            );
        } else {
            self.swap_tile.set("Disabled", "No swap configured");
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
