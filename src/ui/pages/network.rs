use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;

use crate::models::network::NetworkInterfaceInfo;
use crate::models::system::SystemSnapshot;
use crate::system::format::{format_bytes, format_rate};
use crate::ui::widgets::live_graph::{LiveGraph, Rgb, ScaleMode};
use crate::ui::widgets::metric_card::{card_box, eyebrow_label, legend_item, StatTile};

#[derive(Clone)]
struct InterfaceCardWidgets {
    name: String,
    status_dot: gtk4::Box,
    status_lbl: gtk4::Label,
    rates_lbl: gtk4::Label,
    totals_lbl: gtk4::Label,
    addrs_lbl: gtk4::Label,
}

/// Network monitoring page with interface selector, live Rx/Tx graph, and per-interface telemetry.
#[derive(Clone)]
pub struct NetworkPage {
    root: gtk4::ScrolledWindow,
    iface_dropdown: gtk4::DropDown,
    known_ifaces: Rc<RefCell<Vec<String>>>,
    selected_iface: Rc<RefCell<Option<String>>>, // None => All active non-loopback interfaces

    rx_speed_tile: StatTile,
    tx_speed_tile: StatTile,
    rx_total_tile: StatTile,
    tx_total_tile: StatTile,

    graph: LiveGraph,
    ifaces_box: gtk4::Box,
    iface_cards: Rc<RefCell<Vec<InterfaceCardWidgets>>>,
}

impl NetworkPage {
    pub fn new() -> Self {
        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        content.set_margin_top(14);
        content.set_margin_bottom(18);
        content.set_margin_start(16);
        content.set_margin_end(16);

        let known_ifaces: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let selected_iface: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

        // ---- Top Selector Row ----
        let selector_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        let scope_lbl = eyebrow_label("Monitored Interface");
        scope_lbl.set_hexpand(true);
        scope_lbl.set_valign(gtk4::Align::Center);

        let initial_model = gtk4::StringList::new(&["All Interfaces (Aggregate)"]);
        let iface_dropdown = gtk4::DropDown::new(Some(initial_model), gtk4::Expression::NONE);
        selector_bar.append(&scope_lbl);
        selector_bar.append(&iface_dropdown);
        content.append(&selector_bar);

        // ---- KPI Tiles ----
        let kpi_grid = gtk4::Grid::builder()
            .column_spacing(10)
            .row_spacing(10)
            .column_homogeneous(true)
            .build();

        let rx_speed_tile = StatTile::new("Download Speed", "0 B/s", "Current ingress");
        let tx_speed_tile = StatTile::new("Upload Speed", "0 B/s", "Current egress");
        let rx_total_tile = StatTile::new("Total Received", "0 B", "Since boot");
        let tx_total_tile = StatTile::new("Total Transmitted", "0 B", "Since boot");

        kpi_grid.attach(&rx_speed_tile.container, 0, 0, 1, 1);
        kpi_grid.attach(&tx_speed_tile.container, 1, 0, 1, 1);
        kpi_grid.attach(&rx_total_tile.container, 2, 0, 1, 1);
        kpi_grid.attach(&tx_total_tile.container, 3, 0, 1, 1);
        content.append(&kpi_grid);

        // ---- Live Network Graph ----
        let graph_card = card_box(10);
        let hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let title = eyebrow_label("Live Traffic (60s)");
        title.set_hexpand(true);

        let legend = gtk4::Box::new(gtk4::Orientation::Horizontal, 14);
        legend.append(&legend_item("sysscope-swatch-rx", "Download (RX)"));
        legend.append(&legend_item("sysscope-swatch-tx", "Upload (TX)"));

        hdr.append(&title);
        hdr.append(&legend);
        graph_card.append(&hdr);

        let graph = LiveGraph::new(
            60,
            175,
            Rgb::TEAL,
            Some(Rgb::AMBER),
            ScaleMode::AutoRate {
                min_max: 64.0 * 1024.0,
            },
        );
        graph_card.append(graph.widget());
        content.append(&graph_card);

        // ---- Interfaces List ----
        let ifaces_card = card_box(10);
        ifaces_card.append(&eyebrow_label("Network Interfaces"));
        let ifaces_box = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        ifaces_card.append(&ifaces_box);
        content.append(&ifaces_card);

        // Wire dropdown selection changes -> switch active chart target
        {
            let sel_ref = selected_iface.clone();
            let known_ref = known_ifaces.clone();
            let graph_ref = graph.clone();
            iface_dropdown.connect_selected_notify(move |dd| {
                let idx = dd.selected() as usize;
                let next = if idx == 0 {
                    None
                } else {
                    known_ref.borrow().get(idx - 1).cloned()
                };
                let changed = *sel_ref.borrow() != next;
                if changed {
                    *sel_ref.borrow_mut() = next;
                    graph_ref.reset();
                }
            });
        }

        let root = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .hexpand(true)
            .child(&content)
            .build();

        Self {
            root,
            iface_dropdown,
            known_ifaces,
            selected_iface,
            rx_speed_tile,
            tx_speed_tile,
            rx_total_tile,
            tx_total_tile,
            graph,
            ifaces_box,
            iface_cards: Rc::new(RefCell::new(Vec::new())),
        }
    }

    pub fn widget(&self) -> &gtk4::ScrolledWindow {
        &self.root
    }

    pub fn update(&self, snap: &SystemSnapshot) {
        let net = &snap.network;

        // Keep dropdown synchronized with discovered interfaces.
        let names: Vec<String> = net.interfaces.iter().map(|i| i.name.clone()).collect();
        if *self.known_ifaces.borrow() != names {
            *self.known_ifaces.borrow_mut() = names.clone();
            let mut items: Vec<String> = Vec::with_capacity(names.len() + 1);
            items.push("All Interfaces (Aggregate)".to_string());
            for iface in &net.interfaces {
                items.push(format!("{} ({})", iface.name, iface.kind.label()));
            }
            let refs: Vec<&str> = items.iter().map(|s| s.as_str()).collect();
            let model = gtk4::StringList::new(&refs);
            self.iface_dropdown.set_model(Some(&model));

            let desired_idx = self
                .selected_iface
                .borrow()
                .as_deref()
                .and_then(|sel| names.iter().position(|n| n == sel))
                .map(|i| (i + 1) as u32)
                .unwrap_or(0);
            self.iface_dropdown.set_selected(desired_idx);
        }

        // Compute active metrics (either aggregate or selected interface).
        let selected_name = self.selected_iface.borrow().clone();
        let (rx_rate, tx_rate, rx_total, tx_total, scope_desc) = match selected_name
            .as_deref()
            .and_then(|n| net.interfaces.iter().find(|i| i.name == n))
        {
            Some(iface) => (
                iface.rx_bytes_per_sec,
                iface.tx_bytes_per_sec,
                iface.rx_bytes,
                iface.tx_bytes,
                iface.name.clone(),
            ),
            None => (
                net.total_rx_bytes_per_sec,
                net.total_tx_bytes_per_sec,
                net.total_rx_bytes,
                net.total_tx_bytes,
                "All non-loopback".to_string(),
            ),
        };

        self.rx_speed_tile
            .set(&format_rate(rx_rate), &format!("RX · {scope_desc}"));
        self.tx_speed_tile
            .set(&format_rate(tx_rate), &format!("TX · {scope_desc}"));
        self.rx_total_tile
            .set(&format_bytes(rx_total), "Cumulative download");
        self.tx_total_tile
            .set(&format_bytes(tx_total), "Cumulative upload");

        self.graph.push_pair(rx_rate, tx_rate);

        self.reconcile_interface_cards(&net.interfaces);
    }

    fn reconcile_interface_cards(&self, interfaces: &[NetworkInterfaceInfo]) {
        let mut cards = self.iface_cards.borrow_mut();
        let same_set = cards.len() == interfaces.len()
            && cards
                .iter()
                .zip(interfaces.iter())
                .all(|(c, i)| c.name == i.name);

        if !same_set {
            while let Some(child) = self.ifaces_box.first_child() {
                self.ifaces_box.remove(&child);
            }
            cards.clear();

            for iface in interfaces {
                let card = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
                card.add_css_class("sysscope-card-subtle");

                let top = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
                let icon = gtk4::Image::from_icon_name(iface.kind.icon_name());
                icon.set_pixel_size(16);

                let name_lbl = gtk4::Label::new(Some(&iface.name));
                name_lbl.set_xalign(0.0);
                name_lbl.add_css_class("sysscope-section-title");
                name_lbl.add_css_class("sysscope-mono");

                let kind_pill = gtk4::Label::new(Some(iface.kind.label()));
                kind_pill.add_css_class("sysscope-pill");

                let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                spacer.set_hexpand(true);

                let status_dot = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                status_dot.set_valign(gtk4::Align::Center);
                let status_lbl = gtk4::Label::new(None);
                status_lbl.add_css_class("sysscope-mono-sm");

                top.append(&icon);
                top.append(&name_lbl);
                top.append(&kind_pill);
                top.append(&spacer);
                top.append(&status_dot);
                top.append(&status_lbl);

                let rates_lbl = gtk4::Label::new(None);
                rates_lbl.set_xalign(0.0);
                rates_lbl.add_css_class("sysscope-mono-sm");

                let totals_lbl = gtk4::Label::new(None);
                totals_lbl.set_xalign(0.0);
                totals_lbl.add_css_class("sysscope-muted");
                totals_lbl.add_css_class("sysscope-mono-sm");

                let addrs_lbl = gtk4::Label::new(None);
                addrs_lbl.set_xalign(0.0);
                addrs_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                addrs_lbl.set_selectable(true);
                addrs_lbl.add_css_class("sysscope-muted");
                addrs_lbl.add_css_class("sysscope-mono-sm");

                card.append(&top);
                card.append(&rates_lbl);
                card.append(&totals_lbl);
                card.append(&addrs_lbl);
                self.ifaces_box.append(&card);

                cards.push(InterfaceCardWidgets {
                    name: iface.name.clone(),
                    status_dot,
                    status_lbl,
                    rates_lbl,
                    totals_lbl,
                    addrs_lbl,
                });
            }
        }

        for (w, iface) in cards.iter().zip(interfaces.iter()) {
            if iface.is_up {
                w.status_dot.add_css_class("sysscope-status-dot-up");
                w.status_dot.remove_css_class("sysscope-status-dot-down");
            } else {
                w.status_dot.add_css_class("sysscope-status-dot-down");
                w.status_dot.remove_css_class("sysscope-status-dot-up");
            }

            let speed_part = iface
                .speed_mbps
                .map(|s| format!(" · {s} Mb/s"))
                .unwrap_or_default();
            w.status_lbl
                .set_text(&format!("{}{}", iface.operstate.to_uppercase(), speed_part));

            w.rates_lbl.set_text(&format!(
                "↓ {}    ↑ {}",
                format_rate(iface.rx_bytes_per_sec),
                format_rate(iface.tx_bytes_per_sec)
            ));

            w.totals_lbl.set_text(&format!(
                "RX {} ({} pkts, {} err)  ·  TX {} ({} pkts, {} err)",
                format_bytes(iface.rx_bytes),
                iface.rx_packets,
                iface.rx_errors,
                format_bytes(iface.tx_bytes),
                iface.tx_packets,
                iface.tx_errors
            ));

            let mut meta_parts: Vec<String> = Vec::new();
            if !iface.ipv4_addrs.is_empty() {
                meta_parts.push(format!("IPv4 {}", iface.ipv4_addrs.join(", ")));
            }
            if let Some(ip6) = iface.ipv6_addrs.first() {
                meta_parts.push(format!("IPv6 {ip6}"));
            }
            if let Some(mac) = &iface.mac_address {
                meta_parts.push(format!("MAC {mac}"));
            }
            if let Some(mtu) = iface.mtu {
                meta_parts.push(format!("MTU {mtu}"));
            }
            w.addrs_lbl.set_text(&if meta_parts.is_empty() {
                "No IP address assigned".to_string()
            } else {
                meta_parts.join("  ·  ")
            });
        }
    }
}
