use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::monitor::start_monitor;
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
        title: "Dashboard",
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
        title: "System Info",
        icon: "dialog-information-symbolic",
    },
];

/// Build and present the primary SysScope window with sidebar navigation and live background telemetry.
pub fn build_main_window(app: &adw::Application) -> adw::ApplicationWindow {
    let static_info = collect_static_info();

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("SysScope")
        .default_width(1140)
        .default_height(740)
        .width_request(760)
        .height_request(520)
        .build();
    window.add_css_class("sysscope-window");

    // Default to refined dark Nothing OS / MD3 aesthetic; user can switch to Light anytime.
    apply_theme(ThemeMode::Dark, &window);
    {
        let win_weak = window.downgrade();
        adw::StyleManager::default().connect_dark_notify(move |mgr| {
            if let Some(w) = win_weak.upgrade() {
                sync_window_theme_class(&w, mgr.is_dark());
            }
        });
    }

    // Start off-thread Linux system telemetry worker (never blocks GTK main thread).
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
        .transition_duration(140)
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

    // ---- Sidebar Pane ----
    let sidebar_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    sidebar_box.add_css_class("sysscope-sidebar-pane");

    let sidebar_header = adw::HeaderBar::builder()
        .show_end_title_buttons(false)
        .show_start_title_buttons(false)
        .build();
    sidebar_header.add_css_class("flat");

    let brand_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    brand_box.set_valign(gtk4::Align::Center);
    let pulse_dot = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    pulse_dot.set_valign(gtk4::Align::Center);
    pulse_dot.add_css_class("sysscope-brand-dot");
    let brand_lbl = gtk4::Label::new(Some("SYSSCOPE"));
    brand_lbl.add_css_class("sysscope-brand-title");
    brand_box.append(&pulse_dot);
    brand_box.append(&brand_lbl);
    sidebar_header.set_title_widget(Some(&brand_box));
    sidebar_box.append(&sidebar_header);

    let nav_list = gtk4::ListBox::new();
    nav_list.set_selection_mode(gtk4::SelectionMode::Single);
    nav_list.add_css_class("sysscope-nav-list");
    nav_list.set_vexpand(true);

    for item in NAV_ITEMS {
        let row_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        let icon = gtk4::Image::from_icon_name(item.icon);
        icon.set_pixel_size(16);
        let lbl = gtk4::Label::new(Some(item.title));
        lbl.set_xalign(0.0);
        row_box.append(&icon);
        row_box.append(&lbl);

        let row = gtk4::ListBoxRow::new();
        row.set_child(Some(&row_box));
        nav_list.append(&row);
    }

    let nav_scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vexpand(true)
        .child(&nav_list)
        .build();
    sidebar_box.append(&nav_scroll);

    // Sidebar Footer: Polling Rate Selector + Hostname
    let footer = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    footer.set_margin_start(12);
    footer.set_margin_end(12);
    footer.set_margin_top(8);
    footer.set_margin_bottom(12);

    let footer_div = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    footer_div.add_css_class("sysscope-divider");
    footer.append(&footer_div);

    let poll_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    poll_row.set_margin_top(4);
    let poll_lbl = gtk4::Label::new(Some("POLL"));
    poll_lbl.add_css_class("sysscope-eyebrow");
    poll_lbl.set_hexpand(true);
    poll_lbl.set_xalign(0.0);
    poll_lbl.set_valign(gtk4::Align::Center);

    let intervals = gtk4::StringList::new(&["0.5s", "1.0s", "2.0s", "5.0s"]);
    let interval_dd = gtk4::DropDown::new(Some(intervals), gtk4::Expression::NONE);
    interval_dd.set_selected(1);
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

    poll_row.append(&poll_lbl);
    poll_row.append(&interval_dd);
    footer.append(&poll_row);

    let host_lbl = gtk4::Label::new(Some(&format!(
        "{} · {}",
        static_info.hostname, static_info.architecture
    )));
    host_lbl.set_xalign(0.0);
    host_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    host_lbl.add_css_class("sysscope-muted");
    host_lbl.add_css_class("sysscope-mono-sm");
    footer.append(&host_lbl);

    sidebar_box.append(&footer);

    // ---- Main Content Pane ----
    let content_toolbar = adw::ToolbarView::new();
    content_toolbar.add_css_class("sysscope-content-pane");

    let header_bar = adw::HeaderBar::new();
    header_bar.add_css_class("sysscope-headerbar");

    let window_title = adw::WindowTitle::new("Dashboard", &static_info.hostname);
    header_bar.set_title_widget(Some(&window_title));

    // Pause / Resume live updates button
    let paused = Rc::new(Cell::new(false));
    let pause_btn = gtk4::Button::builder()
        .icon_name("media-playback-pause-symbolic")
        .tooltip_text("Pause live monitoring")
        .build();
    pause_btn.add_css_class("flat");
    {
        let paused_ref = paused.clone();
        let mh = monitor_handle.clone();
        let toast = toast_overlay.clone();
        pause_btn.connect_clicked(move |btn| {
            let next = !paused_ref.get();
            paused_ref.set(next);
            mh.set_paused(next);
            if next {
                btn.set_icon_name("media-playback-start-symbolic");
                btn.set_tooltip_text(Some("Resume live monitoring"));
                toast.add_toast(adw::Toast::new("Live monitoring paused"));
            } else {
                btn.set_icon_name("media-playback-pause-symbolic");
                btn.set_tooltip_text(Some("Pause live monitoring"));
                mh.force_refresh();
                toast.add_toast(adw::Toast::new("Live monitoring resumed"));
            }
        });
    }

    // Immediate Refresh button
    let refresh_btn = gtk4::Button::builder()
        .icon_name("view-refresh-symbolic")
        .tooltip_text("Refresh telemetry now")
        .build();
    refresh_btn.add_css_class("flat");
    {
        let mh = monitor_handle.clone();
        refresh_btn.connect_clicked(move |_| {
            mh.force_refresh();
        });
    }

    // Dark / Light Theme Switcher button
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

    content_toolbar.add_top_bar(&header_bar);
    content_toolbar.set_content(Some(&stack));

    // ---- NavigationSplitView (Responsive Native Sidebar) ----
    let sidebar_page = adw::NavigationPage::builder()
        .title("SysScope")
        .child(&sidebar_box)
        .build();
    let content_page = adw::NavigationPage::builder()
        .title("Dashboard")
        .child(&content_toolbar)
        .build();

    let split_view = adw::NavigationSplitView::builder()
        .sidebar(&sidebar_page)
        .content(&content_page)
        .min_sidebar_width(210.0)
        .max_sidebar_width(250.0)
        .sidebar_width_fraction(0.22)
        .build();

    // Responsive breakpoint: collapse sidebar smoothly on narrower windows.
    let breakpoint = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        820.0,
        adw::LengthUnit::Sp,
    ));
    breakpoint.add_setter(&split_view, "collapsed", Some(&true.to_value()));
    window.add_breakpoint(breakpoint);

    // Wire sidebar selection -> stack page switch
    {
        let stack_ref = stack.clone();
        let title_ref = window_title.clone();
        let split_ref = split_view.clone();
        let proc_ref = processes_page.clone();
        nav_list.connect_row_selected(move |_, row| {
            if let Some(row) = row {
                let idx = row.index() as usize;
                if let Some(item) = NAV_ITEMS.get(idx) {
                    stack_ref.set_visible_child_name(item.id);
                    title_ref.set_title(item.title);
                    if item.id == "processes" {
                        proc_ref.on_activated();
                    }
                    if split_ref.is_collapsed() {
                        split_ref.set_show_content(true);
                    }
                }
            }
        });
    }
    if let Some(first_row) = nav_list.row_at_index(0) {
        nav_list.select_row(Some(&first_row));
    }

    toast_overlay.set_child(Some(&split_view));
    window.set_content(Some(&toast_overlay));

    // Consume background telemetry snapshots on the GLib main loop without blocking.
    glib::MainContext::default().spawn_local(async move {
        while let Ok(snapshot) = snap_rx.recv().await {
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
