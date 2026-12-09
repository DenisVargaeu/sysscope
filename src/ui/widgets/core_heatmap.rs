use std::cell::RefCell;
use std::rc::Rc;

use gtk4::cairo;
use gtk4::prelude::*;
use libadwaita as adw;

use crate::ui::widgets::live_graph::Rgb;

/// Compact live vertical spectrum showing per-core CPU utilization in real time.
#[derive(Clone)]
pub struct CoreHeatmap {
    area: gtk4::DrawingArea,
    values: Rc<RefCell<Vec<f64>>>,
}

impl CoreHeatmap {
    pub fn new(height: i32) -> Self {
        let values: Rc<RefCell<Vec<f64>>> = Rc::new(RefCell::new(Vec::new()));

        let area = gtk4::DrawingArea::builder()
            .hexpand(true)
            .content_height(height)
            .build();

        let vals_draw = values.clone();
        area.set_draw_func(move |_area, cr, w, h| {
            let vals = vals_draw.borrow();
            draw_heatmap(cr, w as f64, h as f64, &vals);
        });

        Self { area, values }
    }

    pub fn widget(&self) -> &gtk4::DrawingArea {
        &self.area
    }

    pub fn update(&self, usages: &[f64]) {
        {
            let mut v = self.values.borrow_mut();
            v.clear();
            v.extend_from_slice(usages);
        }
        if self.area.is_mapped() {
            self.area.queue_draw();
        }
    }
}

fn draw_heatmap(cr: &cairo::Context, width: f64, height: f64, values: &[f64]) {
    if values.is_empty() || width < 16.0 || height < 12.0 {
        return;
    }

    let is_dark = adw::StyleManager::default().is_dark();
    let n = values.len();
    let gap = if n > 16 { 3.0 } else { 5.0 };
    let label_h = 13.0;
    let bar_h = (height - label_h - 4.0).max(8.0);
    let bar_w = ((width - gap * (n.saturating_sub(1)) as f64) / n as f64).max(3.0);

    cr.select_font_face("monospace", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
    cr.set_font_size(8.5);

    for (i, &pct) in values.iter().enumerate() {
        let x = i as f64 * (bar_w + gap);
        let norm = (pct / 100.0).clamp(0.0, 1.0);

        // Background track capsule
        if is_dark {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.065);
        } else {
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.075);
        }
        cr.rectangle(x, 2.0, bar_w, bar_h);
        let _ = cr.fill();

        // Active bar colored by load intensity (cool teal -> amber -> Nothing signal red)
        let color = if pct >= 75.0 {
            Rgb::CPU_RED
        } else if pct >= 40.0 {
            Rgb::AMBER
        } else {
            Rgb::TEAL
        };
        let fill_h = (bar_h * norm).max(2.0);
        let y = 2.0 + (bar_h - fill_h);
        cr.set_source_rgba(color.r, color.g, color.b, 0.92);
        cr.rectangle(x, y, bar_w, fill_h);
        let _ = cr.fill();

        // Core index micro-label (when bars are wide enough to read cleanly)
        if bar_w >= 14.0 {
            let tag = format!("C{i}");
            if is_dark {
                cr.set_source_rgba(0.62, 0.66, 0.74, 0.72);
            } else {
                cr.set_source_rgba(0.32, 0.36, 0.43, 0.78);
            }
            if let Ok(ext) = cr.text_extents(&tag) {
                cr.move_to(x + (bar_w - ext.width()) * 0.5, height - 1.5);
                let _ = cr.show_text(&tag);
            }
        }
    }
}
