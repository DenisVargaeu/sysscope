use gtk4::gdk;
use gtk4::prelude::*;
use libadwaita as adw;

use crate::models::system::{SystemSnapshot, SystemStaticInfo};
use crate::system::format::{format_bytes, format_freq_mhz, format_uptime};
use crate::ui::widgets::metric_card::{card_box, eyebrow_label, kv_row};

/// System & hardware overview page with OS, kernel, CPU, GPU, motherboard/BIOS, and live uptime.
#[derive(Clone)]
pub struct SystemInfoPage {
    root: gtk4::ScrolledWindow,
    uptime_val: gtk4::Label,
}

impl SystemInfoPage {
    pub fn new(static_info: &SystemStaticInfo, toast_overlay: &adw::ToastOverlay) -> Self {
        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        content.set_margin_top(14);
        content.set_margin_bottom(18);
        content.set_margin_start(16);
        content.set_margin_end(16);

        // ---- Hero Identity Card ----
        let hero = card_box(8);
        let hero_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        let hero_text = gtk4::Box::new(gtk4::Orientation::Vertical, 3);
        hero_text.set_hexpand(true);

        hero_text.append(&eyebrow_label("Linux Workstation"));

        let os_heading = gtk4::Label::new(Some(&static_info.os_pretty_name));
        os_heading.set_xalign(0.0);
        os_heading.add_css_class("sysscope-metric-value");
        hero_text.append(&os_heading);

        let sub = gtk4::Label::new(Some(&format!(
            "{}  ·  Kernel {}  ·  {}",
            static_info.hostname, static_info.kernel_version, static_info.architecture
        )));
        sub.set_xalign(0.0);
        sub.add_css_class("sysscope-muted");
        sub.add_css_class("sysscope-mono-sm");
        hero_text.append(&sub);

        let copy_btn = gtk4::Button::builder()
            .icon_name("edit-copy-symbolic")
            .label("Copy Summary")
            .valign(gtk4::Align::Center)
            .build();

        let summary_text = build_clipboard_summary(static_info);
        let toast_clone = toast_overlay.clone();
        copy_btn.connect_clicked(move |_| {
            if let Some(display) = gdk::Display::default() {
                display.clipboard().set_text(&summary_text);
                toast_clone.add_toast(adw::Toast::new("System summary copied to clipboard"));
            }
        });

        hero_row.append(&hero_text);
        hero_row.append(&copy_btn);
        hero.append(&hero_row);
        content.append(&hero);

        // ---- 2-Column Info Grid ----
        let grid = gtk4::Grid::builder()
            .column_spacing(12)
            .row_spacing(12)
            .column_homogeneous(true)
            .build();

        // Operating System Card
        let os_card = card_box(8);
        os_card.append(&eyebrow_label("Operating System"));
        let uptime_val = gtk4::Label::new(Some("—"));
        os_card.append(&kv_row("SysScope", &gtk4::Label::new(Some(&crate::version::detailed()))));
        os_card.append(&kv_row("Distribution", &gtk4::Label::new(Some(&static_info.os_pretty_name))));
        os_card.append(&kv_row("Kernel", &gtk4::Label::new(Some(&static_info.kernel_version))));
        os_card.append(&kv_row("Hostname", &gtk4::Label::new(Some(&static_info.hostname))));
        os_card.append(&kv_row("Architecture", &gtk4::Label::new(Some(&static_info.architecture))));
        os_card.append(&kv_row("Uptime", &uptime_val));

        // Processor Card
        let cpu_card = card_box(8);
        cpu_card.append(&eyebrow_label("Processor"));
        let cpu = &static_info.cpu;
        cpu_card.append(&kv_row("Model", &gtk4::Label::new(Some(&cpu.model_name))));
        if !cpu.vendor.is_empty() {
            cpu_card.append(&kv_row("Vendor", &gtk4::Label::new(Some(&cpu.vendor))));
        }
        cpu_card.append(&kv_row(
            "Cores / Threads",
            &gtk4::Label::new(Some(&format!("{} / {}", cpu.physical_cores, cpu.logical_cores))),
        ));
        if let Some(cache) = &cpu.cache_size {
            cpu_card.append(&kv_row("Cache", &gtk4::Label::new(Some(cache))));
        }
        if let Some(max_f) = cpu.max_freq_mhz {
            cpu_card.append(&kv_row("Max Clock", &gtk4::Label::new(Some(&format_freq_mhz(max_f)))));
        }

        // Graphics Card(s)
        let gpu_card = card_box(8);
        gpu_card.append(&eyebrow_label("Graphics"));
        if static_info.gpus.is_empty() {
            let none_lbl = gtk4::Label::new(Some("No GPU information exposed via DRM/PCI."));
            none_lbl.set_xalign(0.0);
            none_lbl.add_css_class("sysscope-muted");
            gpu_card.append(&none_lbl);
        } else {
            for (idx, gpu) in static_info.gpus.iter().enumerate() {
                if idx > 0 {
                    let div = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    div.add_css_class("sysscope-divider");
                    gpu_card.append(&div);
                }
                let label = if static_info.gpus.len() > 1 {
                    format!("GPU {}", idx + 1)
                } else {
                    "Device".to_string()
                };
                gpu_card.append(&kv_row(&label, &gtk4::Label::new(Some(&gpu.name))));
                gpu_card.append(&kv_row("Vendor", &gtk4::Label::new(Some(&gpu.vendor))));
                if let Some(drv) = &gpu.driver {
                    gpu_card.append(&kv_row("Kernel Driver", &gtk4::Label::new(Some(drv))));
                }
                if let Some(slot) = &gpu.pci_slot {
                    gpu_card.append(&kv_row("PCI Address", &gtk4::Label::new(Some(slot))));
                }
            }
        }

        // Hardware & Firmware Card
        let hw_card = card_box(8);
        hw_card.append(&eyebrow_label("Hardware & Firmware"));
        hw_card.append(&kv_row(
            "Total Memory",
            &gtk4::Label::new(Some(&format_bytes(static_info.total_memory_bytes))),
        ));
        if let Some(prod) = &static_info.product_name {
            hw_card.append(&kv_row("System Model", &gtk4::Label::new(Some(prod))));
        }
        if let Some(vendor) = &static_info.board_vendor {
            hw_card.append(&kv_row("Board Vendor", &gtk4::Label::new(Some(vendor))));
        }
        if let Some(board) = &static_info.board_name {
            hw_card.append(&kv_row("Motherboard", &gtk4::Label::new(Some(board))));
        }
        if let Some(bios) = &static_info.bios_version {
            hw_card.append(&kv_row("BIOS / UEFI", &gtk4::Label::new(Some(bios))));
        }

        grid.attach(&os_card, 0, 0, 1, 1);
        grid.attach(&cpu_card, 1, 0, 1, 1);
        grid.attach(&gpu_card, 0, 1, 1, 1);
        grid.attach(&hw_card, 1, 1, 1, 1);
        content.append(&grid);

        let root = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .hexpand(true)
            .child(&content)
            .build();

        Self { root, uptime_val }
    }

    pub fn widget(&self) -> &gtk4::ScrolledWindow {
        &self.root
    }

    pub fn update(&self, snap: &SystemSnapshot) {
        self.uptime_val.set_text(&format_uptime(snap.uptime_secs));
    }
}

fn build_clipboard_summary(info: &SystemStaticInfo) -> String {
    let mut lines = vec![
        format!("SysScope: {}", crate::version::detailed()),
        format!("OS: {}", info.os_pretty_name),
        format!("Kernel: {}", info.kernel_version),
        format!("Hostname: {}", info.hostname),
        format!("Architecture: {}", info.architecture),
        format!(
            "CPU: {} ({}C/{}T)",
            info.cpu.model_name, info.cpu.physical_cores, info.cpu.logical_cores
        ),
        format!("Memory: {}", format_bytes(info.total_memory_bytes)),
    ];
    for (idx, gpu) in info.gpus.iter().enumerate() {
        let drv = gpu
            .driver
            .as_deref()
            .map(|d| format!(" [driver: {d}]"))
            .unwrap_or_default();
        lines.push(format!("GPU {}: {}{}", idx + 1, gpu.name, drv));
    }
    if let Some(board) = &info.board_name {
        lines.push(format!("Motherboard: {board}"));
    }
    lines.join("\n")
}
