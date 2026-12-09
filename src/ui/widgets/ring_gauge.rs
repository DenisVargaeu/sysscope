use std::cell::RefCell;
use std::f64::consts::PI;
use std::rc::Rc;

use gtk4::cairo;
use gtk4::prelude::*;
use libadwaita as adw;

use crate::ui::widgets::live_graph::Rgb;

struct RingState {
    fraction: f64,
    center_text: String,
    sub_text: String,
    color: Rgb,
}

/// Precision native Cairo radial arc gauge inspired by Nothing OS / hardware dials.
#[derive(Clone)]
pub struct RingGauge {
    area: gtk4::DrawingArea,
    state: Rc<RefCell<RingState>>,
}

impl RingGauge {
    pub fn new(size: i32, color: Rgb, initial_sub: &str) -> Self {
        let state = Rc::new(RefCell::new(RingState {
            fraction: 0.0,
            center_text: "0%".to_string(),
            sub_text: initial_sub.to_string(),
            color,
        }));

        let area = gtk4::DrawingArea::builder()
            .content_width(size)
            .content_height(size)
            .hexpand(true)
            .vexpand(false)
            .build();

        let state_draw = state.clone();
        area.set_draw_func(move |_area, cr, w, h| {
            let st = state_draw.borrow();
            draw_ring(cr, w as f64, h as f64, &st);
        });

        Self { area, state }
    }

    pub fn widget(&self) -> &gtk4::DrawingArea {
        &self.area
    }

    pub fn update(&self, fraction: f64, center_text: &str, sub_text: &str) {
        {
            let mut st = self.state.borrow_mut();
            st.fraction = fraction.clamp(0.0, 1.0);
            st.center_text.clear();
            st.center_text.push_str(center_text);
            st.sub_text.clear();
            st.sub_text.push_str(sub_text);
        }
        if self.area.is_mapped() {
            self.area.queue_draw();
        }
    }

    pub fn set_color(&self, color: Rgb) {
        self.state.borrow_mut().color = color;
    }
}

fn draw_ring(cr: &cairo::Context, width: f64, height: f64, st: &RingState) {
    let dim = width.min(height);
    if dim < 24.0 {
        return;
    }

    let is_dark = adw::StyleManager::default().is_dark();
    let cx = width * 0.5;
    let cy = height * 0.52;
    let stroke = (dim * 0.085).clamp(6.0, 11.0);
    let radius = (dim * 0.5) - stroke - 6.0;

    // 250-degree cockpit arc sweep (open at the bottom like an instrument gauge).
    let start_angle = 145.0_f64.to_radians();
    let total_sweep = 250.0_f64.to_radians();
    let end_angle = start_angle + total_sweep;

    // Outer subtle tick ring (Nothing OS dot-matrix instrument detail)
    let tick_count = 20;
    let tick_r = radius + stroke * 0.82;
    for i in 0..=tick_count {
        let t = i as f64 / tick_count as f64;
        let ang = start_angle + t * total_sweep;
        let tx = cx + tick_r * ang.cos();
        let ty = cy + tick_r * ang.sin();
        let active = t <= st.fraction && st.fraction > 0.005;
        if active {
            cr.set_source_rgba(st.color.r, st.color.g, st.color.b, 0.85);
        } else if is_dark {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.14);
        } else {
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.16);
        }
        cr.arc(tx, ty, 1.25, 0.0, 2.0 * PI);
        let _ = cr.fill();
    }

    // Track arc
    cr.new_path();
    cr.arc(cx, cy, radius, start_angle, end_angle);
    if is_dark {
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.08);
    } else {
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.09);
    }
    cr.set_line_width(stroke);
    cr.set_line_cap(cairo::LineCap::Round);
    let _ = cr.stroke();

    // Active value arc
    if st.fraction > 0.003 {
        let val_end = start_angle + total_sweep * st.fraction;
        cr.new_path();
        cr.arc(cx, cy, radius, start_angle, val_end);
        cr.set_source_rgba(st.color.r, st.color.g, st.color.b, 0.96);
        cr.set_line_width(stroke);
        cr.set_line_cap(cairo::LineCap::Round);
        let _ = cr.stroke();
    }

    // Center monospace hero readout
    cr.select_font_face("monospace", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
    cr.set_font_size((dim * 0.175).clamp(14.0, 24.0));
    if is_dark {
        cr.set_source_rgba(0.95, 0.96, 0.98, 1.0);
    } else {
        cr.set_source_rgba(0.08, 0.10, 0.13, 1.0);
    }
    if let Ok(ext) = cr.text_extents(&st.center_text) {
        cr.move_to(cx - ext.width() * 0.5 - ext.x_bearing(), cy + ext.height() * 0.25);
        let _ = cr.show_text(&st.center_text);
    }

    // Sub-label tucked cleanly in the bottom opening of the dial
    cr.select_font_face("monospace", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
    cr.set_font_size((dim * 0.088).clamp(9.5, 11.5));
    if is_dark {
        cr.set_source_rgba(0.60, 0.64, 0.72, 0.9);
    } else {
        cr.set_source_rgba(0.35, 0.39, 0.46, 0.9);
    }
    if let Ok(ext) = cr.text_extents(&st.sub_text) {
        cr.move_to(
            cx - ext.width() * 0.5 - ext.x_bearing(),
            cy + radius * 0.76,
        );
        let _ = cr.show_text(&st.sub_text);
    }
}
