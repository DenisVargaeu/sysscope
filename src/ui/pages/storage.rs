use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;

use crate::models::storage::{BlockDeviceInfo, MountInfo};
use crate::models::system::SystemSnapshot;
use crate::system::format::{format_bytes, format_bytes_compact};
use crate::ui::widgets::metric_card::{card_box, eyebrow_label, StatTile};
use crate::ui::widgets::usage_bar::UsageBar;

#[derive(Clone)]
struct MountRowWidgets {
    mount_point: String,
    bar: UsageBar,
    detail_lbl: gtk4::Label,
}

/// Storage page displaying aggregate capacity, mounted filesystems, and detected block devices.
#[derive(Clone)]
pub struct StoragePage {
    root: gtk4::ScrolledWindow,
    total_tile: StatTile,
    used_tile: StatTile,
    avail_tile: StatTile,
    devices_tile: StatTile,

    mounts_box: gtk4::Box,
    mount_rows: Rc<RefCell<Vec<MountRowWidgets>>>,

    devices_box: gtk4::Box,
    last_device_names: Rc<RefCell<Vec<String>>>,
}

impl StoragePage {
    pub fn new() -> Self {
        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        content.set_margin_top(14);
        content.set_margin_bottom(18);
        content.set_margin_start(16);
        content.set_margin_end(16);

        // ---- KPI Summary Row ----
        let kpi_grid = gtk4::Grid::builder()
            .column_spacing(10)
            .row_spacing(10)
            .column_homogeneous(true)
            .build();

        let total_tile = StatTile::new("Total Capacity", "—", "Mounted filesystems");
        let used_tile = StatTile::new("Used Space", "—", "0.0% allocated");
        let avail_tile = StatTile::new("Available", "—", "Free for user");
        let devices_tile = StatTile::new("Block Devices", "0", "Physical drives");

        kpi_grid.attach(&total_tile.container, 0, 0, 1, 1);
        kpi_grid.attach(&used_tile.container, 1, 0, 1, 1);
        kpi_grid.attach(&avail_tile.container, 2, 0, 1, 1);
        kpi_grid.attach(&devices_tile.container, 3, 0, 1, 1);
        content.append(&kpi_grid);

        // ---- Mounted Filesystems Section ----
        let mounts_card = card_box(10);
        mounts_card.append(&eyebrow_label("Mounted Filesystems"));
        let mounts_box = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
        mounts_card.append(&mounts_box);
        content.append(&mounts_card);

        // ---- Detected Block Devices Section ----
        let devices_card = card_box(10);
        devices_card.append(&eyebrow_label("Detected Storage Devices"));
        let devices_box = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        devices_card.append(&devices_box);
        content.append(&devices_card);

        let root = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .hexpand(true)
            .child(&content)
            .build();

        Self {
            root,
            total_tile,
            used_tile,
            avail_tile,
            devices_tile,
            mounts_box,
            mount_rows: Rc::new(RefCell::new(Vec::new())),
            devices_box,
            last_device_names: Rc::new(RefCell::new(Vec::new())),
        }
    }

    pub fn widget(&self) -> &gtk4::ScrolledWindow {
        &self.root
    }

    pub fn update(&self, snap: &SystemSnapshot) {
        let st = &snap.storage;
        let pct = st.used_percent();

        self.total_tile.set(
            &format_bytes_compact(st.total_bytes),
            &format!("{} mount points", st.mounts.len()),
        );
        self.used_tile.set(
            &format_bytes_compact(st.used_bytes),
            &format!("{:.1}% used", pct),
        );
        self.avail_tile.set(
            &format_bytes_compact(st.available_bytes),
            &format!("{:.1}% free", (100.0 - pct).max(0.0)),
        );
        self.devices_tile.set(
            &st.block_devices.len().to_string(),
            "Detected via /sys/block",
        );

        self.reconcile_mounts(&st.mounts);
        self.reconcile_devices(&st.block_devices);
    }

    fn reconcile_mounts(&self, mounts: &[MountInfo]) {
        let mut rows = self.mount_rows.borrow_mut();
        let same_keys = rows.len() == mounts.len()
            && rows
                .iter()
                .zip(mounts.iter())
                .all(|(r, m)| r.mount_point == m.mount_point);

        if !same_keys {
            while let Some(child) = self.mounts_box.first_child() {
                self.mounts_box.remove(&child);
            }
            rows.clear();

            if mounts.is_empty() {
                let empty = gtk4::Label::new(Some("No mounted filesystems detected."));
                empty.set_xalign(0.0);
                empty.add_css_class("sysscope-muted");
                self.mounts_box.append(&empty);
                return;
            }

            for m in mounts {
                let item = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
                item.add_css_class("sysscope-card-subtle");

                let top = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
                let icon = gtk4::Image::from_icon_name("drive-harddisk-symbolic");
                icon.set_pixel_size(16);

                let mp_lbl = gtk4::Label::new(Some(&m.mount_point));
                mp_lbl.set_xalign(0.0);
                mp_lbl.set_hexpand(true);
                mp_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
                mp_lbl.add_css_class("sysscope-section-title");

                let dev_lbl = gtk4::Label::new(Some(&m.device));
                dev_lbl.add_css_class("sysscope-muted");
                dev_lbl.add_css_class("sysscope-mono-sm");

                let fs_pill = gtk4::Label::new(Some(&m.fs_type));
                fs_pill.add_css_class("sysscope-pill");
                fs_pill.add_css_class("sysscope-mono-sm");

                top.append(&icon);
                top.append(&mp_lbl);
                top.append(&dev_lbl);
                top.append(&fs_pill);
                if m.read_only {
                    let ro = gtk4::Label::new(Some("RO"));
                    ro.add_css_class("sysscope-pill-warn");
                    top.append(&ro);
                }

                let bar_color = if m.used_percent() >= 90.0 {
                    None // default red warning accent
                } else if m.used_percent() >= 78.0 {
                    Some("sysscope-bar-amber")
                } else {
                    Some("sysscope-bar-blue")
                };
                let bar = UsageBar::new("Usage", bar_color);

                let detail_lbl = gtk4::Label::new(None);
                detail_lbl.set_xalign(0.0);
                detail_lbl.add_css_class("sysscope-muted");
                detail_lbl.add_css_class("sysscope-mono-sm");

                item.append(&top);
                item.append(&bar.container);
                item.append(&detail_lbl);
                self.mounts_box.append(&item);

                rows.push(MountRowWidgets {
                    mount_point: m.mount_point.clone(),
                    bar,
                    detail_lbl,
                });
            }
        }

        for (row, m) in rows.iter().zip(mounts.iter()) {
            let pct = m.used_percent();
            row.bar.update(pct / 100.0, &format!("{:.1}%", pct));
            row.detail_lbl.set_text(&format!(
                "Used {}  ·  Available {}  ·  Total {}",
                format_bytes(m.used_bytes),
                format_bytes(m.available_bytes),
                format_bytes(m.total_bytes)
            ));
        }
    }

    fn reconcile_devices(&self, devices: &[BlockDeviceInfo]) {
        let names: Vec<String> = devices.iter().map(|d| d.name.clone()).collect();
        let mut last = self.last_device_names.borrow_mut();
        if *last == names && self.devices_box.first_child().is_some() {
            return;
        }
        *last = names;

        while let Some(child) = self.devices_box.first_child() {
            self.devices_box.remove(&child);
        }

        if devices.is_empty() {
            let empty = gtk4::Label::new(Some("No block devices detected under /sys/block."));
            empty.set_xalign(0.0);
            empty.add_css_class("sysscope-muted");
            self.devices_box.append(&empty);
            return;
        }

        for d in devices {
            let row = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
            row.add_css_class("sysscope-card-subtle");

            let hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
            let icon = gtk4::Image::from_icon_name("drive-harddisk-symbolic");
            icon.set_pixel_size(16);

            let title_text = if !d.vendor.is_empty() && !d.model.starts_with(&d.vendor) {
                format!("{} {} (/dev/{})", d.vendor, d.model, d.name)
            } else {
                format!("{} (/dev/{})", d.model, d.name)
            };
            let title = gtk4::Label::new(Some(&title_text));
            title.set_xalign(0.0);
            title.set_hexpand(true);
            title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            title.add_css_class("sysscope-section-title");

            let kind_pill = gtk4::Label::new(Some(d.kind.label()));
            kind_pill.add_css_class("sysscope-pill");

            let size_lbl = gtk4::Label::new(Some(&format_bytes(d.size_bytes)));
            size_lbl.add_css_class("sysscope-mono-sm");

            hdr.append(&icon);
            hdr.append(&title);
            hdr.append(&kind_pill);
            hdr.append(&size_lbl);

            let parts_text = if d.partitions.is_empty() {
                "No partitions detected".to_string()
            } else {
                format!("Partitions: {}", d.partitions.join(", "))
            };
            let parts_lbl = gtk4::Label::new(Some(&parts_text));
            parts_lbl.set_xalign(0.0);
            parts_lbl.add_css_class("sysscope-muted");
            parts_lbl.add_css_class("sysscope-mono-sm");

            row.append(&hdr);
            row.append(&parts_lbl);
            self.devices_box.append(&row);
        }
    }
}
