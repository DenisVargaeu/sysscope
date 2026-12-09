use gtk4::prelude::*;

/// Build a clean, subtle-bordered card container matching SysScope's MD3 / Nothing OS surface design.
pub fn card_box(spacing: i32) -> gtk4::Box {
    let bx = gtk4::Box::new(gtk4::Orientation::Vertical, spacing);
    bx.add_css_class("sysscope-card");
    bx.set_hexpand(true);
    bx
}

/// Build an uppercase tracked micro-label (card eyebrow header).
pub fn eyebrow_label(text: &str) -> gtk4::Label {
    let lbl = gtk4::Label::new(Some(&text.to_uppercase()));
    lbl.set_xalign(0.0);
    lbl.add_css_class("sysscope-eyebrow");
    lbl
}

/// Build a compact key-value stat row inside a card.
pub fn kv_row(key: &str, value_widget: &gtk4::Label) -> gtk4::Box {
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    let k = gtk4::Label::new(Some(key));
    k.set_xalign(0.0);
    k.set_hexpand(true);
    k.add_css_class("sysscope-muted");

    value_widget.set_xalign(1.0);
    value_widget.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    value_widget.add_css_class("sysscope-mono-sm");

    row.append(&k);
    row.append(value_widget);
    row
}

/// Compact KPI tile with eyebrow label, prominent tabular value, and muted subtitle.
#[derive(Clone)]
pub struct StatTile {
    pub container: gtk4::Box,
    pub value: gtk4::Label,
    pub subtitle: gtk4::Label,
}

impl StatTile {
    pub fn new(title: &str, initial_value: &str, initial_sub: &str) -> Self {
        let container = card_box(4);

        let eyebrow = eyebrow_label(title);
        let value = gtk4::Label::new(Some(initial_value));
        value.set_xalign(0.0);
        value.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        value.add_css_class("sysscope-hero-value");

        let subtitle = gtk4::Label::new(Some(initial_sub));
        subtitle.set_xalign(0.0);
        subtitle.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        subtitle.add_css_class("sysscope-muted");

        container.append(&eyebrow);
        container.append(&value);
        container.append(&subtitle);

        Self {
            container,
            value,
            subtitle,
        }
    }

    pub fn set(&self, val: &str, sub: &str) {
        self.value.set_text(val);
        self.subtitle.set_text(sub);
    }
}

/// Small inline legend item (colored dot + label).
pub fn legend_item(swatch_class: &str, text: &str) -> gtk4::Box {
    let bx = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    bx.set_valign(gtk4::Align::Center);
    let dot = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    dot.set_valign(gtk4::Align::Center);
    dot.add_css_class(swatch_class);
    let lbl = gtk4::Label::new(Some(text));
    lbl.add_css_class("sysscope-muted");
    lbl.add_css_class("sysscope-mono-sm");
    bx.append(&dot);
    bx.append(&lbl);
    bx
}
