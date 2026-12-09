use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::monitor::start_monitor;
use crate::system::format::{format_bytes_compact, format_freq_mhz, format_rate, format_uptime};
use crate::system::sysinfo::collect_static_info;
use crate::ui::pages::cpu::CpuPage;
use crate::ui::pages::dashboard::DashboardPage;
use crate::ui::pages::memory::MemoryPage;
use crate::ui::pages::network::NetworkPage;
use crate::ui::pages::processes::ProcessesPage;
use crate::ui::pages::storage::StoragePage;
use crate::ui::pages::system_info::SystemInfoPage;
use crate::ui::theme::{apply_theme, sync_window_theme_class, toggle_theme, ThemeMode};

struct NavItem {
    id: &'static str,
    title: &'static str,
    icon: &'static str,
}

const NAV_ITEMS: &[NavItem] = &[
    NavItem {
        id: "dashboard",
        title: "Overview",
        icon: "view-grid-symbolic",
    },
    NavItem {
        id: "cpu",
        title: "CPU",
        icon: "computer-symbolic",
    },
    NavItem {
        id: "memory",
        title: "Memory",
        icon: "media-flash-symbolic",
    },
    NavItem {
        id: "processes",
        title: "Processes",
        icon: "system-run-symbolic",
    },
    NavItem {
        id: "storage",
        title: "Storage",
        icon: "drive-harddisk-symbolic",
    },
    NavItem {
        id: "network",
        title: "Network",
        icon: "network-transmit-receive-symbolic",
    },
    NavItem {
        id: "system",
        title: "System",
        icon: "dialog-information-symbolic",
    },
];

/// Build the primary SysScope Cockpit window with a floating top segmented pill dock
/// and a persistent bottom hardware telemetry status rail.
pub fn build_main_window(app: &adw::Application) -> adw::ApplicationWindow {
    let static_info = collect_static_info();

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("SysScope")
        .default_width(1220)
        .default_height(780)
        .width_request(860)
        .height_request(560)
        .build();
    window.add_css_class("sysscope-window");

    // Default to refined obsidian dark theme; user can toggle Light anytime.
    apply_theme(ThemeMode::Dark, &window);
    {
        let win_weak = window.downgrade();
        adw::StyleManager::default().connect_dark_notify(move |mgr| {
            if let Some(w) = win_weak.upgrade() {
                sync_window_theme_class(&w, mgr.is_dark());
            }
        });
    }

    // Start off-thread Linux telemetry worker (never blocks GTK main thread).
    let (monitor_handle, snap_rx) = start_monitor(Duration::from_secs(1));
    let monitor_handle = Rc::new(monitor_handle);

    let toast_overlay = adw::ToastOverlay::new();

    // ---- Pages ----
    let dashboard_page = DashboardPage::new(&static_info);
    let cpu_page = CpuPage::new(&static_info);
    let memory_page = MemoryPage::new();
    let force_refresh_cb: Rc<dyn Fn()> = {
        let mh = monitor_handle.clone();
        Rc::new(move || mh.force_refresh())
    };
    let processes_page = ProcessesPage::new(&window, &toast_overlay, force_refresh_cb);
    let storage_page = StoragePage::new();
    let network_page = NetworkPage::new();
    let system_info_page = SystemInfoPage::new(&static_info, &toast_overlay);

    let stack = gtk4::Stack::builder()
        .transition_type(gtk4::StackTransitionType::Crossfade)
        .transition_duration(150)
        .vexpand(true)
        .hexpand(true)
        .build();

    stack.add_named(dashboard_page.widget(), Some("dashboard"));
    stack.add_named(cpu_page.widget(), Some("cpu"));
    stack.add_named(memory_page.widget(), Some("memory"));
    stack.add_named(processes_page.widget(), Some("processes"));
    stack.add_named(storage_page.widget(), Some("storage"));
    stack.add_named(network_page.widget(), Some("network"));
    stack.add_named(system_info_page.widget(), Some("system"));

    // =========================================================================
    // TOP HEADERBAR: Brand Mark | Floating Segmented Pill Dock | Quick Controls
    // =========================================================================
    let header_bar = adw::HeaderBar::new();
    header_bar.add_css_class("sysscope-headerbar");

    // Left: Crisp Brand Badge + Version Pill
    let brand_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    brand_box.set_valign(gtk4::Align::Center);
    brand_box.set_margin_start(4);
    let pulse_dot = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    pulse_dot.set_valign(gtk4::Align::Center);
    pulse_dot.add_css_class("sysscope-brand-dot");
    let brand_lbl = gtk4::Label::new(Some("SYSSCOPE"));
    brand_lbl.add_css_class("sysscope-brand-title");
    let ver_pill = gtk4::Label::new(Some(&crate::version::badge()));
    ver_pill.add_css_class("sysscope-pill");
    ver_pill.add_css_class("sysscope-mono-sm");
    ver_pill.set_tooltip_text(Some(&format!("SysScope {}", crate::version::detailed())));
    brand_box.append(&pulse_dot);
    brand_box.append(&brand_lbl);
    brand_box.append(&ver_pill);
    header_bar.pack_start(&brand_box);

    // Center: Floating Segmented Pill Navigation Dock
    let nav_dock = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
    nav_dock.add_css_class("sysscope-nav-dock");
    nav_dock.set_valign(gtk4::Align::Center);

    let mut group_leader: Option<gtk4::ToggleButton> = None;
    for (idx, item) in NAV_ITEMS.iter().enumerate() {
        let btn_content = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let icon = gtk4::Image::from_icon_name(item.icon);
        icon.set_pixel_size(14);
        let lbl = gtk4::Label::new(Some(item.title));
        btn_content.append(&icon);
        btn_content.append(&lbl);

        let btn = gtk4::ToggleButton::new();
        btn.set_child(Some(&btn_content));
        btn.add_css_class("sysscope-nav-btn");
        btn.set_tooltip_text(Some(item.title));

        if let Some(leader) = &group_leader {
            btn.set_group(Some(leader));
        } else {
            btn.set_active(true);
            group_leader = Some(btn.clone());
        }

        let stack_ref = stack.clone();
        let proc_ref = processes_page.clone();
        let target_id = item.id;
        btn.connect_toggled(move |b| {
            if b.is_active() {
                stack_ref.set_visible_child_name(target_id);
                if target_id == "processes" {
                    proc_ref.on_activated();
                }
            }
        });

        if idx == 0 {
            stack.set_visible_child_name(item.id);
        }
        nav_dock.append(&btn);
    }
    header_bar.set_title_widget(Some(&nav_dock));

    // Right: Compact Polling Rate, Pause/Resume, Refresh, Theme Toggle
    let intervals = gtk4::StringList::new(&["0.5s", "1.0s", "2.0s", "5.0s"]);
    let interval_dd = gtk4::DropDown::new(Some(intervals), gtk4::Expression::NONE);
    interval_dd.set_selected(1);
    interval_dd.set_valign(gtk4::Align::Center);
    interval_dd.set_tooltip_text(Some("Telemetry polling interval"));
    {
        let mh = monitor_handle.clone();
        interval_dd.connect_selected_notify(move |dd| {
            let dur = match dd.selected() {
                0 => Duration::from_millis(500),
                1 => Duration::from_secs(1),
                2 => Duration::from_secs(2),
                _ => Duration::from_secs(5),
            };
            mh.set_interval(dur);
        });
    }

    let paused = Rc::new(Cell::new(false));
    let pause_btn = gtk4::Button::builder()
        .icon_name("media-playback-pause-symbolic")
        .tooltip_text("Pause live monitoring")
        .build();
    pause_btn.add_css_class("flat");

    let refresh_btn = gtk4::Button::builder()
        .icon_name("view-refresh-symbolic")
        .tooltip_text("Refresh telemetry now")
        .build();
    refresh_btn.add_css_class("flat");
    {
        let mh = monitor_handle.clone();
        refresh_btn.connect_clicked(move |_| mh.force_refresh());
    }

    let theme_btn = gtk4::Button::builder()
        .icon_name("weather-clear-symbolic")
        .tooltip_text("Switch to Light theme")
        .build();
    theme_btn.add_css_class("flat");
    {
        let win_ref = window.clone();
        theme_btn.connect_clicked(move |btn| {
            let new_mode = toggle_theme(&win_ref);
            match new_mode {
                ThemeMode::Dark => {
                    btn.set_icon_name("weather-clear-symbolic");
                    btn.set_tooltip_text(Some("Switch to Light theme"));
                }
                ThemeMode::Light => {
                    btn.set_icon_name("weather-clear-night-symbolic");
                    btn.set_tooltip_text(Some("Switch to Dark theme"));
                }
            }
        });
    }

    header_bar.pack_end(&theme_btn);
    header_bar.pack_end(&refresh_btn);
    header_bar.pack_end(&pause_btn);
    header_bar.pack_end(&interval_dd);

    // =========================================================================
    // PERSISTENT BOTTOM HARDWARE TELEMETRY RAIL
    // =========================================================================
    let status_rail = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    status_rail.add_css_class("sysscope-status-rail");

    let live_dot = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    live_dot.set_valign(gtk4::Align::Center);
    live_dot.add_css_class("sysscope-status-dot-up");

    let rail_state_lbl = gtk4::Label::new(Some("LIVE"));
    let rail_cpu_lbl = gtk4::Label::new(Some("CPU 0.0%"));
    let rail_mem_lbl = gtk4::Label::new(Some("RAM —"));
    let rail_net_lbl = gtk4::Label::new(Some("NET ↓ 0 B/s ↑ 0 B/s"));

    let rail_spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    rail_spacer.set_hexpand(true);

    let rail_host_lbl = gtk4::Label::new(Some(&format!(
        "{} · {}",
        static_info.hostname, static_info.kernel_version
    )));
    rail_host_lbl.add_css_class("sysscope-muted");

    let rail_uptime_lbl = gtk4::Label::new(Some("UP —"));

    let make_sep = || {
        let s = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        s.set_valign(gtk4::Align::Center);
        s.add_css_class("sysscope-rail-sep");
        s
    };

    status_rail.append(&live_dot);
    status_rail.append(&rail_state_lbl);
    status_rail.append(&make_sep());
    status_rail.append(&rail_cpu_lbl);
    status_rail.append(&make_sep());
    status_rail.append(&rail_mem_lbl);
    status_rail.append(&make_sep());
    status_rail.append(&rail_net_lbl);
    status_rail.append(&rail_spacer);
    status_rail.append(&rail_host_lbl);
    status_rail.append(&make_sep());
    status_rail.append(&rail_uptime_lbl);

    // Wire pause button -> also updates bottom LIVE/PAUSED indicator
    {
        let paused_ref = paused.clone();
        let mh = monitor_handle.clone();
        let toast = toast_overlay.clone();
        let dot_ref = live_dot.clone();
        let state_lbl = rail_state_lbl.clone();
        pause_btn.connect_clicked(move |btn| {
            let next = !paused_ref.get();
            paused_ref.set(next);
            mh.set_paused(next);
            if next {
                btn.set_icon_name("media-playback-start-symbolic");
                btn.set_tooltip_text(Some("Resume live monitoring"));
                dot_ref.remove_css_class("sysscope-status-dot-up");
                dot_ref.add_css_class("sysscope-status-dot-down");
                state_lbl.set_text("PAUSED");
                toast.add_toast(adw::Toast::new("Live monitoring paused"));
            } else {
                btn.set_icon_name("media-playback-pause-symbolic");
                btn.set_tooltip_text(Some("Pause live monitoring"));
                dot_ref.remove_css_class("sysscope-status-dot-down");
                dot_ref.add_css_class("sysscope-status-dot-up");
                state_lbl.set_text("LIVE");
                mh.force_refresh();
                toast.add_toast(adw::Toast::new("Live monitoring resumed"));
            }
        });
    }

    // ---- Assemble Window Content ----
    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.add_css_class("sysscope-content-pane");
    toolbar_view.add_top_bar(&header_bar);
    toolbar_view.set_content(Some(&stack));
    toolbar_view.add_bottom_bar(&status_rail);

    toast_overlay.set_child(Some(&toolbar_view));
    window.set_content(Some(&toast_overlay));

    // Consume background telemetry snapshots on the GLib main loop without blocking.
    glib::MainContext::default().spawn_local(async move {
        while let Ok(snapshot) = snap_rx.recv().await {
            // Update bottom persistent telemetry rail
            let freq_bit = snapshot
                .cpu
                .avg_freq_mhz
                .map(|f| format!(" · {}", format_freq_mhz(f)))
                .unwrap_or_default();
            let temp_bit = snapshot
                .cpu
                .temperature_c
                .map(|t| format!(" · {t:.0}°C"))
                .unwrap_or_default();
            rail_cpu_lbl.set_text(&format!(
                "CPU {:.1}%{}{}",
                snapshot.cpu.total_usage, freq_bit, temp_bit
            ));
            rail_mem_lbl.set_text(&format!(
                "RAM {} / {}",
                format_bytes_compact(snapshot.memory.used_bytes),
                format_bytes_compact(snapshot.memory.total_bytes)
            ));
            rail_net_lbl.set_text(&format!(
                "NET ↓ {}  ↑ {}",
                format_rate(snapshot.network.total_rx_bytes_per_sec),
                format_rate(snapshot.network.total_tx_bytes_per_sec)
            ));
            rail_uptime_lbl.set_text(&format!(
                "UP {} · {} procs",
                format_uptime(snapshot.uptime_secs),
                snapshot.processes.len()
            ));

            // Dispatch to all pages
            dashboard_page.update(&snapshot);
            cpu_page.update(&snapshot);
            memory_page.update(&snapshot);
            processes_page.update(&snapshot);
            storage_page.update(&snapshot);
            network_page.update(&snapshot);
            system_info_page.update(&snapshot);
        }
    });

    // Ensure background polling thread terminates cleanly when the window closes.
    {
        let mh = monitor_handle.clone();
        window.connect_close_request(move |_| {
            mh.shutdown();
            glib::Propagation::Proceed
        });
    }

    window
}
