use std::f64::consts::{FRAC_PI_2, PI, TAU};

use jiff::civil::Date;
use relm4::gtk;
use relm4::gtk::cairo;
use relm4::gtk::prelude::*;

use crate::scores::DayScore;
use crate::shared::Category;
use crate::tasks::CalendarMarker;

use super::format_short_date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileMode {
    Month,
    Year,
}

pub fn build_day_tile(
    score: DayScore,
    is_today: bool,
    has_tasks: bool,
    mode: TileMode,
) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();

    match mode {
        TileMode::Month => {
            area.set_content_width(64);
            area.set_content_height(64);
            area.set_hexpand(true);
            area.set_vexpand(true);
        }
        TileMode::Year => {
            area.set_content_width(18);
            area.set_content_height(18);
            area.set_size_request(18, 18);
            area.set_halign(gtk::Align::Center);
            area.set_valign(gtk::Align::Center);
        }
    }

    area.set_draw_func(move |widget, cr, width, height| {
        let _ = draw_tile(widget, cr, width, height, score, is_today, has_tasks, mode);
    });

    area
}

pub fn build_day_tooltip(
    date: Date,
    score: DayScore,
    markers: &[CalendarMarker],
    include_date: bool,
) -> Option<String> {
    let mut lines = Vec::new();

    if include_date {
        lines.push(format_short_date(date));
    }

    let score_parts: Vec<String> = Category::ALL
        .into_iter()
        .filter_map(|cat| {
            let count = score.get(cat);
            count
                .is_active()
                .then(|| format!("{}: {}", category_label(cat), count.get()))
        })
        .collect();

    if !score_parts.is_empty() {
        lines.push(score_parts.join(" · "));
    }

    if !markers.is_empty() {
        lines.push("Pending tasks:".to_owned());
        for marker in markers {
            lines.push(format!("• {}", marker.title.as_str()));
        }
    }

    (!lines.is_empty()).then(|| lines.join("\n"))
}

#[allow(clippy::too_many_arguments)]
fn draw_tile(
    widget: &gtk::DrawingArea,
    cr: &cairo::Context,
    width: i32,
    height: i32,
    score: DayScore,
    is_today: bool,
    has_tasks: bool,
    mode: TileMode,
) -> Result<(), cairo::Error> {
    if width <= 0 || height <= 0 {
        return Ok(());
    }

    let w = f64::from(width);
    let h = f64::from(height);
    let radius = match mode {
        TileMode::Month => 10.0,
        TileMode::Year => 3.5,
    };

    cr.save()?;
    rounded_rect_path(cr, 0.0, 0.0, w, h, radius);
    cr.clip();

    let rects = score.tile_rects();
    if rects.is_empty() {
        cr.set_source_rgba(0.5, 0.5, 0.5, 0.14);
        cr.rectangle(0.0, 0.0, w, h);
        cr.fill()?;
    } else {
        for rect in rects {
            let (r, g, b) = category_rgb(rect.category);
            cr.set_source_rgb(r, g, b);
            let x0 = rect.x * w;
            let y0 = rect.y * h;
            let x1 = (rect.x + rect.width) * w;
            let y1 = (rect.y + rect.height) * h;
            cr.rectangle(x0, y0, x1 - x0, y1 - y0);
            cr.fill()?;
        }
    }

    if has_tasks {
        match mode {
            TileMode::Month => {
                let cx = w - 11.0;
                let cy = 11.0;
                cr.arc(cx, cy, 5.2, 0.0, TAU);
                cr.set_source_rgba(0.0, 0.0, 0.0, 0.50);
                cr.fill()?;

                cr.arc(cx, cy, 3.6, 0.0, TAU);
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.96);
                cr.fill()?;
            }
            TileMode::Year => {
                let tri = (w.min(h) * 0.44).clamp(5.5, 8.0);
                cr.move_to(w - tri, 0.0);
                cr.line_to(w, 0.0);
                cr.line_to(w, tri);
                cr.close_path();
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.95);
                cr.fill_preserve()?;
                cr.set_source_rgba(0.0, 0.0, 0.0, 0.45);
                cr.set_line_width(1.0);
                cr.stroke()?;
            }
        }
    }

    cr.restore()?;

    if is_today {
        let fg = widget.color();
        let stroke_w = match mode {
            TileMode::Month => 2.5,
            TileMode::Year => 1.6,
        };
        let inset = stroke_w / 2.0;

        rounded_rect_path(
            cr,
            inset,
            inset,
            (w - stroke_w).max(0.0),
            (h - stroke_w).max(0.0),
            (radius - inset).max(0.0),
        );
        cr.set_source_rgba(
            f64::from(fg.red()),
            f64::from(fg.green()),
            f64::from(fg.blue()),
            0.90,
        );
        cr.set_line_width(stroke_w);
        cr.stroke()?;
    }

    Ok(())
}

fn rounded_rect_path(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, radius: f64) {
    let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    cr.arc(x + r, y + r, r, PI, PI + FRAC_PI_2);
    cr.close_path();
}

/// GNOME HIG color palette for the 4 score categories.
const fn category_rgb(category: Category) -> (f64, f64, f64) {
    match category {
        Category::Physical => (0.200, 0.820, 0.478), // #33d17a
        Category::Intellectual => (0.208, 0.518, 0.894), // #3584e4
        Category::MildBad => (0.965, 0.827, 0.176),  // #f6d32d
        Category::SevereBad => (0.878, 0.106, 0.141), // #e01b24
    }
}

const fn category_label(category: Category) -> &'static str {
    match category {
        Category::Physical => "Physical",
        Category::Intellectual => "Intellectual",
        Category::MildBad => "Mild Negative",
        Category::SevereBad => "Severe Negative",
    }
}
