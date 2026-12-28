//! src/ui/home_hero.rs
//!
//! Fix for the annotated Home-page defect ("MAIN DRIVE · /dev/sdb2" overlapping and unclear).
//!
//! Root causes (visible in the screenshot):
//!  1. The ring's soft halo was painted with no clip, so it bled ~20px past the ring and sat
//!     directly under the label text.
//!  2. The label was 10px TEXT_MUTED grey on that halo -> contrast ratio well under 3:1.
//!  3. Ring and text were laid out with no fixed gutter, so the label started inside the halo.
//!
//! Fix: ring lives in a fixed 128x128 cell and its halo is clipped to that cell; text column starts
//! after a 24px gutter; the label becomes a proper eyebrow (TEXT_SECONDARY) + a monospace device tag.

use crate::theme::liquid_glass as lg;
use crate::ui::glass_kit::{eyebrow, rgbau, with_a};
use crate::ui::ui_kit::radial_glow;
use egui::{
    pos2, vec2, Align, Align2, Color32, FontId, Layout, Painter, Rect, RichText, Rounding, Sense,
    Shape, Stroke, Ui,
};
use std::f32::consts::{FRAC_PI_2, TAU};

pub struct HeroData<'a> {
    pub device: &'a str,     // "/dev/sdb2"
    pub used_text: &'a str,  // "109.93 GB"  (already formatted by your existing code)
    pub total_text: &'a str, // "124.90 GB"
    pub free_text: &'a str,  // "14.97 GB"
    pub used_frac: f32,      // 0.0..=1.0
}

fn usage_color(f: f32) -> Color32 {
    if f >= 0.95 {
        lg::ACCENT_RED
    } else if f >= 0.80 {
        lg::ACCENT_AMBER
    } else if f >= 0.60 {
        lg::ACCENT_CYAN
    } else {
        lg::ACCENT_EMERALD
    }
}

fn arc(center: egui::Pos2, r: f32, frac: f32) -> Vec<egui::Pos2> {
    let n = ((96.0 * frac).ceil() as usize).max(2);
    (0..=n)
        .map(|i| {
            let a = -FRAC_PI_2 + TAU * frac * (i as f32 / n as f32);
            center + vec2(a.cos(), a.sin()) * r
        })
        .collect()
}

fn paint_ring(p: &Painter, cell: Rect, frac: f32, col: Color32) {
    let c = cell.center();
    let r = cell.width() * 0.5 - 12.0;

    // halo is clipped to the cell so it can never reach the text column
    radial_glow(
        &p.with_clip_rect(cell),
        c,
        cell.width() * 0.5,
        with_a(col, 46),
    );

    p.circle_stroke(c, r, Stroke::new(10.0, rgbau(255, 255, 255, 16))); // track
    let frac = frac.clamp(0.0, 1.0);
    if frac > 0.0 {
        let pts = arc(c, r, frac);
        p.add(Shape::line(pts.clone(), Stroke::new(10.0, col)));
        for end in [pts[0], *pts.last().unwrap()] {
            p.circle_filled(end, 5.0, col); // round caps
        }
        p.circle_filled(*pts.last().unwrap(), 2.2, Color32::WHITE); // leading highlight
    }
    p.text(
        c - vec2(0.0, 5.0),
        Align2::CENTER_CENTER,
        format!("{:.0}%", frac * 100.0),
        FontId::monospace(22.0),
        lg::TEXT_PRIMARY,
    );
    p.text(
        c + vec2(0.0, 15.0),
        Align2::CENTER_CENTER,
        "USED",
        FontId::proportional(9.5),
        lg::TEXT_SECONDARY,
    );
}

/// Draws ring + title block. Put your existing status chips ("Good · 44°C", "4 volumes", ...) in a
/// `ui.horizontal_wrapped` directly after this call, with `ui.add_space(12.0)` between.
pub fn hero_header(ui: &mut Ui, d: &HeroData) {
    const CELL: f32 = 128.0;
    let col = usage_color(d.used_frac);

    ui.horizontal_top(|ui| {
        let (cell, _) = ui.allocate_exact_size(vec2(CELL, CELL), Sense::hover());
        paint_ring(ui.painter(), cell, d.used_frac, col);

        ui.add_space(24.0); // gutter: nothing from the ring can touch the text

        ui.vertical(|ui| {
            ui.add_space(14.0);

            // eyebrow row: MAIN DRIVE  [ /dev/sdb2 ]
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(eyebrow("Main drive", lg::TEXT_SECONDARY));
                let font = FontId::monospace(11.5);
                let w = ui
                    .painter()
                    .layout_no_wrap(d.device.to_owned(), font.clone(), Color32::WHITE)
                    .size()
                    .x;
                let (r, _) = ui.allocate_exact_size(vec2(w + 14.0, 20.0), Sense::hover());
                ui.painter().rect(
                    r,
                    Rounding::same(6.0),
                    rgbau(5, 9, 20, 190),
                    Stroke::new(1.0, rgbau(83, 109, 155, 90)),
                );
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    d.device,
                    font,
                    lg::ACCENT_CYAN,
                );
            });

            ui.add_space(6.0);
            ui.with_layout(Layout::left_to_right(Align::Max), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(
                    RichText::new(d.used_text)
                        .monospace()
                        .size(36.0)
                        .color(lg::TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new(format!("of {}", d.total_text))
                        .size(14.0)
                        .color(lg::TEXT_SECONDARY),
                );
            });
            ui.label(
                RichText::new(format!("{} free", d.free_text))
                    .size(14.0)
                    .strong()
                    .color(col),
            );
        });
    });
}
