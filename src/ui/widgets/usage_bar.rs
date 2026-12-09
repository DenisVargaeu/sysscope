use gtk4::prelude::*;

/// Compact labeled utilization progress bar using native `gtk4::ProgressBar`.
#[derive(Clone)]
pub struct UsageBar {
    pub container: gtk4::Box,
    pub title: gtk4::Label,
    pub value: gtk4::Label,
    pub progress: gtk4::ProgressBar,
}

impl UsageBar {
    pub fn new(label_text: &str, color_class: Option<&str>) -> Self {
        let container = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        container.set_hexpand(true);

        let header = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let title = gtk4::Label::new(Some(label_text));
        title.set_xalign(0.0);
        title.set_hexpand(true);
        title.set_ellipsize(gtk4::pango::EllipsizeMode::End);

        let value = gtk4::Label::new(Some("0.0%"));
        value.set_xalign(1.0);
        value.add_css_class("sysscope-mono-sm");
        value.add_css_class("sysscope-muted");

        header.append(&title);
        header.append(&value);

        let progress = gtk4::ProgressBar::new();
        progress.add_css_class("sysscope-bar");
        if let Some(cls) = color_class {
            progress.add_css_class(cls);
        }

        container.append(&header);
        container.append(&progress);

        Self {
            container,
            title,
            value,
            progress,
        }
    }

    pub fn update(&self, fraction: f64, right_text: &str) {
        self.progress.set_fraction(fraction.clamp(0.0, 1.0));
        self.value.set_text(right_text);
    }
}
