use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use gtk4::cairo;
use gtk4::prelude::*;
use libadwaita as adw;

/// RGB color triplet in `0.0..=1.0` for Cairo chart series rendering.
#[derive(Debug, Clone, Copy)]
pub struct Rgb {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl Rgb {
    pub const CPU_RED: Self = Self { r: 0.902, g: 0.224, b: 0.275 };      // #e63946
    pub const TEAL: Self = Self { r: 0.078, g: 0.722, b: 0.651 };         // #14b8a6
    pub const VIOLET: Self = Self { r: 0.545, g: 0.361, b: 0.965 };       // #8b5cf6
    pub const AMBER: Self = Self { r: 0.961, g: 0.620, b: 0.043 };        // #f59e0b
    pub const BLUE: Self = Self { r: 0.231, g: 0.510, b: 0.965 };         // #3b82f6
}

#[derive(Debug, Clone)]
pub enum ScaleMode {
    /// Fixed Y-axis maximum (e.g., 100.0 for percentages).
    Fixed { max: f64, suffix: &'static str },
    /// Auto-scaling Y-axis with minimum floor and custom label formatter (e.g., network rates).
    AutoRate { min_max: f64 },
}

struct GraphState {
    capacity: usize,
    primary: VecDeque<f64>,
    secondary: Option<VecDeque<f64>>,
    primary_color: Rgb,
    secondary_color: Option<Rgb>,
    scale: ScaleMode,
}

/// Native GTK4 Cairo live telemetry chart supporting 1 or 2 time-series lines.
#[derive(Clone)]
pub struct LiveGraph {
    area: gtk4::DrawingArea,
    state: Rc<RefCell<GraphState>>,
}

impl LiveGraph {
    pub fn new(
        capacity: usize,
        min_height: i32,
        primary_color: Rgb,
        secondary_color: Option<Rgb>,
        scale: ScaleMode,
    ) -> Self {
        let primary = VecDeque::from(vec![0.0; capacity]);
        let secondary = secondary_color.map(|_| VecDeque::from(vec![0.0; capacity]));

        let state = Rc::new(RefCell::new(GraphState {
            capacity,
            primary,
            secondary,
            primary_color,
            secondary_color,
            scale,
        }));

        let area = gtk4::DrawingArea::builder()
            .hexpand(true)
            .vexpand(false)
            .content_height(min_height)
            .build();

        let state_draw = state.clone();
        area.set_draw_func(move |_area, cr, width, height| {
            let st = state_draw.borrow();
            draw_graph(cr, width as f64, height as f64, &st);
        });

        Self { area, state }
    }

    pub fn widget(&self) -> &gtk4::DrawingArea {
        &self.area
    }

    /// Push a single-series sample and schedule a redraw only when visible on screen.
    pub fn push(&self, value: f64) {
        {
            let mut st = self.state.borrow_mut();
            if st.primary.len() >= st.capacity {
                st.primary.pop_front();
            }
            st.primary.push_back(value.max(0.0));
        }
        if self.area.is_mapped() {
            self.area.queue_draw();
        }
    }

    /// Push a dual-series sample (e.g., RAM + Swap or Download + Upload) and redraw if visible.
    pub fn push_pair(&self, primary_val: f64, secondary_val: f64) {
        {
            let mut st = self.state.borrow_mut();
            if st.primary.len() >= st.capacity {
                st.primary.pop_front();
            }
            st.primary.push_back(primary_val.max(0.0));

            let cap = st.capacity;
            if let Some(sec) = st.secondary.as_mut() {
                if sec.len() >= cap {
                    sec.pop_front();
                }
                sec.push_back(secondary_val.max(0.0));
            }
        }
        if self.area.is_mapped() {
            self.area.queue_draw();
        }
    }

    /// Clear history back to zero (useful when switching monitored network interfaces).
    pub fn reset(&self) {
        {
            let mut st = self.state.borrow_mut();
            for v in &mut st.primary {
                *v = 0.0;
            }
            if let Some(sec) = st.secondary.as_mut() {
                for v in sec {
                    *v = 0.0;
                }
            }
        }
        self.area.queue_draw();
    }
}

fn draw_graph(cr: &cairo::Context, width: f64, height: f64, st: &GraphState) {
    if width < 8.0 || height < 8.0 {
        return;
    }

    let is_dark = adw::StyleManager::default().is_dark();

    let pad_top = 8.0;
    let pad_bottom = 8.0;
    let pad_left = 6.0;
    let pad_right = 8.0;

    let plot_w = (width - pad_left - pad_right).max(1.0);
    let plot_h = (height - pad_top - pad_bottom).max(1.0);

    // Subtle rounded inner telemetry surface
    rounded_rect(cr, 0.5, 0.5, width - 1.0, height - 1.0, 8.0);
    if is_dark {
        cr.set_source_rgba(0.075, 0.082, 0.102, 0.95);
    } else {
        cr.set_source_rgba(0.955, 0.962, 0.975, 1.0);
    }
    let _ = cr.fill_preserve();
    if is_dark {
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.06);
    } else {
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.07);
    }
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    // Determine Y-axis maximum and top annotation
    let (y_max, top_label, mid_label) = match st.scale {
        ScaleMode::Fixed { max, suffix } => (
            max.max(1.0),
            format!("{:.0}{}", max, suffix),
            format!("{:.0}{}", max * 0.5, suffix),
        ),
        ScaleMode::AutoRate { min_max } => {
            let mut peak = min_max;
            for &v in &st.primary {
                if v > peak {
                    peak = v;
                }
            }
            if let Some(sec) = &st.secondary {
                for &v in sec {
                    if v > peak {
                        peak = v;
                    }
                }
            }
            // Add 15% visual headroom so spikes don't clip the ceiling.
            let max = (peak * 1.15).max(min_max);
            (
                max,
                crate::system::format::format_rate(max),
                crate::system::format::format_rate(max * 0.5),
            )
        }
    };

    // Subtle dashed horizontal reference lines (25%, 50%, 75%)
    cr.save().ok();
    cr.set_dash(&[3.0, 4.0], 0.0);
    cr.set_line_width(1.0);
    if is_dark {
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.07);
    } else {
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.08);
    }
    for frac in [0.25, 0.5, 0.75] {
        let y = (pad_top + plot_h * frac).round() + 0.5;
        cr.move_to(pad_left, y);
        cr.line_to(width - pad_right, y);
        let _ = cr.stroke();
    }
    cr.restore().ok();

    // Draw secondary series behind primary series
    if let (Some(sec), Some(col)) = (&st.secondary, st.secondary_color) {
        draw_series(cr, sec, col, pad_left, pad_top, plot_w, plot_h, y_max, 0.09);
    }

    // Draw primary series
    draw_series(
        cr,
        &st.primary,
        st.primary_color,
        pad_left,
        pad_top,
        plot_w,
        plot_h,
        y_max,
        0.13,
    );

    // Crisp monospace Y-axis scale labels
    cr.select_font_face("monospace", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
    cr.set_font_size(9.5);
    if is_dark {
        cr.set_source_rgba(0.75, 0.78, 0.84, 0.55);
    } else {
        cr.set_source_rgba(0.22, 0.25, 0.31, 0.58);
    }
    cr.move_to(pad_left + 4.0, pad_top + 10.0);
    let _ = cr.show_text(&top_label);

    cr.move_to(pad_left + 4.0, pad_top + plot_h * 0.5 - 3.0);
    let _ = cr.show_text(&mid_label);
}

#[allow(clippy::too_many_arguments)]
fn draw_series(
    cr: &cairo::Context,
    data: &VecDeque<f64>,
    color: Rgb,
    pad_left: f64,
    pad_top: f64,
    plot_w: f64,
    plot_h: f64,
    y_max: f64,
    fill_alpha: f64,
) {
    let n = data.len();
    if n < 2 {
        return;
    }

    let step_x = plot_w / (n - 1) as f64;
    let bottom_y = pad_top + plot_h;

    let point = |i: usize, v: f64| -> (f64, f64) {
        let x = pad_left + i as f64 * step_x;
        let norm = (v / y_max).clamp(0.0, 1.0);
        let y = pad_top + plot_h * (1.0 - norm);
        (x, y)
    };

    // Subtle translucent area under the curve
    cr.new_path();
    let (x0, y0) = point(0, data[0]);
    cr.move_to(x0, bottom_y);
    cr.line_to(x0, y0);
    for (i, &val) in data.iter().enumerate().skip(1) {
        let (x, y) = point(i, val);
        cr.line_to(x, y);
    }
    let (x_last, y_last) = point(n - 1, data[n - 1]);
    cr.line_to(x_last, bottom_y);
    cr.close_path();
    cr.set_source_rgba(color.r, color.g, color.b, fill_alpha);
    let _ = cr.fill();

    // Crisp stroke line
    cr.new_path();
    cr.move_to(x0, y0);
    for (i, &val) in data.iter().enumerate().skip(1) {
        let (x, y) = point(i, val);
        cr.line_to(x, y);
    }
    cr.set_source_rgba(color.r, color.g, color.b, 0.95);
    cr.set_line_width(1.9);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_cap(cairo::LineCap::Round);
    let _ = cr.stroke();

    // Live telemetry endpoint dot
    cr.arc(x_last, y_last, 3.0, 0.0, std::f64::consts::TAU);
    cr.set_source_rgba(color.r, color.g, color.b, 1.0);
    let _ = cr.fill();
}

fn rounded_rect(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w * 0.5).min(h * 0.5);
    let pi = std::f64::consts::PI;
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -pi / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, pi / 2.0);
    cr.arc(x + r, y + h - r, r, pi / 2.0, pi);
    cr.arc(x + r, y + r, r, pi, 3.0 * pi / 2.0);
    cr.close_path();
}
