use gtk4::prelude::*;
use libadwaita as adw;

use crate::ui::theme::install_css;
use crate::window::build_main_window;

pub const APP_ID: &str = "io.sysscope.SystemMonitor";

/// Initialize and run the native GTK4 / libadwaita SysScope desktop application.
pub fn run() -> gtk4::glib::ExitCode {
    let app = adw::Application::builder().application_id(APP_ID).build();

    app.connect_startup(|_| {
        install_css();
    });

    app.connect_activate(|app| {
        if let Some(existing) = app.active_window() {
            existing.present();
            return;
        }
        let window = build_main_window(app);
        window.present();
    });

    app.run()
}
