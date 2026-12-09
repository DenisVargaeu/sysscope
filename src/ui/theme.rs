use gtk4::gdk;
use gtk4::prelude::*;
use libadwaita as adw;

use crate::resources::STYLE_CSS;

/// Application color theme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

/// Load SysScope's embedded CSS stylesheet onto the default GDK display.
pub fn install_css() {
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(STYLE_CSS);

    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

/// Apply the chosen theme mode via `adw::StyleManager` and synchronize custom window CSS classes.
pub fn apply_theme(mode: ThemeMode, window: &adw::ApplicationWindow) {
    let mgr = adw::StyleManager::default();
    match mode {
        ThemeMode::Dark => mgr.set_color_scheme(adw::ColorScheme::ForceDark),
        ThemeMode::Light => mgr.set_color_scheme(adw::ColorScheme::ForceLight),
    }
    sync_window_theme_class(window, mgr.is_dark());
}

/// Toggle between Dark and Light modes and return the newly active mode.
pub fn toggle_theme(window: &adw::ApplicationWindow) -> ThemeMode {
    let mgr = adw::StyleManager::default();
    let next = if mgr.is_dark() {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    apply_theme(next, window);
    next
}

pub fn sync_window_theme_class(window: &adw::ApplicationWindow, is_dark: bool) {
    if is_dark {
        window.add_css_class("sysscope-dark");
        window.remove_css_class("sysscope-light");
    } else {
        window.add_css_class("sysscope-light");
        window.remove_css_class("sysscope-dark");
    }
}
