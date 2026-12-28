//! kpi_card.rs: gradient KPI cards with a real top-left corner notch for egui (v2).
//!
//! Usage:  `mod kpi_card;`  then  `kpi_card::kpi_grid(ui, &items);`
//! Written against egui 0.29+ with no extra crates.
//!
//! ───────────────────────── SPACING SYSTEM (all values in px) ─────────────────────────
//!
//!   Between cards ................ GAP        = 12   (also the vertical gap between rows)
//!   Card height .................. CARD_H     = 116
//!   Left / right inner padding ... PAD_X      = 14
//!   Bottom inner padding ......... PAD_BOTTOM = 12
//!
//!   Vertical layout inside a card (top to bottom):
//!       0 ─ 40   notch + badge zone  (badge center at 22,22; label is centered on it)
//!      42 ─ 74   value row           (value + optional sparkline / bars, centered at y=58)
//!      79 ─ 83   progress / segment bar (only when the card has one)
//!      91 ─ 104  footer text         (8px under the bar, 12px above the card bottom)
//!
//!   Cards in a row split the full width EXACTLY equally (5 cards => each is 1/5 of the
//!   row minus gaps; 6 cards => 1/6). The first card starts on the panel's left edge and
//!   the last card ends on its right edge, so the row lines up with the panels below it.
//!
//! The card shape is a concave polygon (rounded rect minus a quarter-circle at the top-left),
//! filled as a triangle-fan gradient mesh, so the notch is real geometry.

use egui::{
    epaint::Mesh,
    pos2,
    text::{LayoutJob, TextFormat},
    vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui,
};
use std::f32::consts::{FRAC_PI_2, PI};

// ───────────────────────────── layout tokens ─────────────────────────────

pub const GAP: f32 = 12.0;
const CARD_H: f32 = 116.0;
const CARD_MIN_W: f32 = 190.0; // below this the grid drops a column
const RADIUS: f32 = 14.0;
const NOTCH_R: f32 = 40.0;
const BADGE_R: f32 = 18.0;
const BADGE_INSET: f32 = 4.0;
const PAD_X: f32 = 14.0;
const PAD_BOTTOM: f32 = 12.0;
const VALUE_CY: f32 = 58.0; // center line of the value row, from card top
const VALUE_H: f32 = 30.0; // height of the sparkline / bars zone
const VIZ_GAP: f32 = 12.0; // min space between value text and sparkline
const VIZ_W: f32 = 96.0; // sparkline width
const VIZ_MIN_W: f32 = 44.0; // hide the sparkline if it would be narrower
const BAR_H: f32 = 4.0;
const BAR_TO_FOOT: f32 = 8.0;
const BG_END: Color32 = Color32::from_rgb(0x08, 0x0D, 0x1B);

// ───────────────────────────── tones (one color per role) ─────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Slate,  // neutral facts: scan info
    Blue,   // disk used (healthy)
    Violet, // forecast / rate
    Green,  // good: storage shrinking
    Teal,   // opportunity: reclaimable space
    Orange, // attention: top grower
    Amber,  // warning
    Red,    // bad / critical
}

impl Tone {
    pub fn accent(self) -> Color32 {
        match self {
            Tone::Slate => Color32::from_rgb(0x94, 0xa3, 0xb8),
            Tone::Blue => Color32::from_rgb(0x60, 0xa5, 0xfa),
            Tone::Violet => Color32::from_rgb(0xa7, 0x8b, 0xfa),
            Tone::Green => Color32::from_rgb(0x4a, 0xde, 0x80),
            Tone::Teal => Color32::from_rgb(0x2d, 0xd4, 0xbf),
            Tone::Orange => Color32::from_rgb(0xfb, 0x92, 0x3c),
            Tone::Amber => Color32::from_rgb(0xfb, 0xbf, 0x24),
            Tone::Red => Color32::from_rgb(0xf8, 0x71, 0x71),
        }
    }
    pub fn tint(self) -> Color32 {
        match self {
            Tone::Slate => Color32::from_rgb(0x23, 0x2c, 0x3d),
            Tone::Blue => Color32::from_rgb(0x0f, 0x2f, 0x5c),
            Tone::Violet => Color32::from_rgb(0x33, 0x26, 0x5a),
            Tone::Green => Color32::from_rgb(0x0d, 0x46, 0x38),
            Tone::Teal => Color32::from_rgb(0x0c, 0x4a, 0x4a),
            Tone::Orange => Color32::from_rgb(0x5a, 0x2a, 0x0e),
            Tone::Amber => Color32::from_rgb(0x58, 0x40, 0x12),
            Tone::Red => Color32::from_rgb(0x58, 0x1b, 0x27),
        }
    }

    /// Disk usage: shrinking is good, growing is bad, no change is neutral.
    pub fn from_delta(bytes: i64) -> Self {
        match bytes.signum() {
            -1 => Tone::Green,
            1 => Tone::Red,
            _ => Tone::Slate,
        }
    }
    /// Used-space card: blue normally, amber from 80%, red from 90%.
    pub fn usage(frac: f32) -> Self {
        if frac >= 0.90 {
            Tone::Red
        } else if frac >= 0.80 {
            Tone::Amber
        } else {
            Tone::Blue
        }
    }
    /// Days-until-full card: violet normally, amber under 90 days, red under 30.
    pub fn forecast(days: Option<f64>) -> Self {
        match days {
            Some(d) if d < 30.0 => Tone::Red,
            Some(d) if d < 90.0 => Tone::Amber,
            _ => Tone::Violet,
        }
    }
}

// ───────────────────────────── data model ─────────────────────────────

/// The small graphic a card can carry.
#[derive(Clone)]
pub enum Viz {
    None,
    /// Thin progress bar on its own row (0.0..=1.0).
    Bar(f32),
    /// Thin bar split into colored parts. Fractions should sum to ~1.0.
    Segments(Vec<(f32, Color32)>),
    /// Sparkline right of the value (oldest -> newest). Needs >= 2 points.
    Spark(Vec<f32>),
    /// Diverging bars right of the value: above zero = growth (red), below = shrink (green).
    Bars(Vec<f32>),
}

pub struct Kpi {
    pub label: String,
    pub value: String,
    pub foot: String,
    pub tooltip: Option<String>,
    /// A glyph. With `egui_phosphor`, pass e.g. `egui_phosphor::regular::TRASH`.
    pub icon: String,
    pub tone: Tone,
    pub viz: Viz,
}

impl Kpi {
    pub fn new(
        label: impl Into<String>,
        value: impl Into<String>,
        foot: impl Into<String>,
        icon: impl Into<String>,
        tone: Tone,
    ) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            foot: foot.into(),
            tooltip: None,
            icon: icon.into(),
            tone,
            viz: Viz::None,
        }
    }
    pub fn viz(mut self, v: Viz) -> Self {
        self.viz = v;
        self
    }
    pub fn tooltip(mut self, t: impl Into<String>) -> Self {
        self.tooltip = Some(t.into());
        self
    }
}

// ───────────────────────────── geometry ─────────────────────────────

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

fn arc(c: Pos2, r: f32, from: f32, to: f32, steps: usize, out: &mut Vec<Pos2>) {
    for i in 0..=steps {
        let a = from + (to - from) * (i as f32 / steps as f32);
        out.push(c + r * vec2(a.cos(), a.sin()));
    }
}

/// Clockwise outline: rounded rect minus a quarter-circle at the top-left.
fn outline(rect: Rect) -> Vec<Pos2> {
    let (min, max, r) = (rect.min, rect.max, RADIUS);
    let mut p = Vec::with_capacity(64);
    arc(min, NOTCH_R, FRAC_PI_2, 0.0, 16, &mut p);
    arc(pos2(max.x - r, min.y + r), r, -FRAC_PI_2, 0.0, 8, &mut p);
    arc(pos2(max.x - r, max.y - r), r, 0.0, FRAC_PI_2, 8, &mut p);
    arc(pos2(min.x + r, max.y - r), r, FRAC_PI_2, PI, 8, &mut p);
    p
}

/// Triangle fan from the center (the shape is star-shaped from there).
/// The gradient is linear in position, so per-vertex colors interpolate exactly.
fn gradient_mesh(rect: Rect, pts: &[Pos2], c0: Color32, c1: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    let color_at = |p: Pos2| {
        let t = ((p.x - rect.min.x) / rect.width() + (p.y - rect.min.y) / rect.height()) * 0.5;
        mix(c0, c1, t / 0.75)
    };
    mesh.colored_vertex(rect.center(), color_at(rect.center()));
    for &p in pts {
        mesh.colored_vertex(p, color_at(p));
    }
    let n = pts.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    mesh
}

// ───────────────────────────── text helpers ─────────────────────────────

fn text_ellipsis(
    painter: &Painter,
    pos: Pos2,
    text: &str,
    font: FontId,
    color: Color32,
    max_w: f32,
) {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap.max_width = max_w.max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = painter.layout_job(job);
    painter.galley(pos, galley, color);
}

fn line_h(painter: &Painter, font: &FontId) -> f32 {
    painter
        .layout_no_wrap("Ag".into(), font.clone(), Color32::WHITE)
        .size()
        .y
}

// ───────────────────────────── mini graphics ─────────────────────────────

fn draw_sparkline(painter: &Painter, rect: Rect, data: &[f32], accent: Color32) {
    if data.len() < 2 {
        return;
    }
    let inner = rect.shrink2(vec2(3.0, 3.0));
    let lo = data.iter().cloned().fold(f32::MAX, f32::min);
    let hi = data.iter().cloned().fold(f32::MIN, f32::max);
    let flat = (hi - lo).abs() < f32::EPSILON;
    let n = data.len();
    let pts: Vec<Pos2> = data
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let x = inner.left() + inner.width() * i as f32 / (n - 1) as f32;
            let y = if flat {
                inner.center().y
            } else {
                inner.bottom() - (v - lo) / (hi - lo) * inner.height()
            };
            pos2(x, y)
        })
        .collect();

    // soft area fill under the line
    let mut mesh = Mesh::default();
    for p in &pts {
        mesh.colored_vertex(*p, accent.gamma_multiply(0.35));
        mesh.colored_vertex(pos2(p.x, rect.bottom()), Color32::TRANSPARENT);
    }
    for i in 0..(n as u32 - 1) {
        let a = 2 * i;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    painter.add(Shape::mesh(mesh));

    painter.add(Shape::line(pts.clone(), Stroke::new(1.6_f32, accent)));
    let last = *pts.last().unwrap();
    painter.circle_stroke(last, 4.5, Stroke::new(1.0_f32, accent.gamma_multiply(0.35)));
    painter.circle_filled(last, 2.5, accent);
}

fn draw_diverging_bars(painter: &Painter, rect: Rect, data: &[f32]) {
    let data = &data[data.len().saturating_sub(16)..];
    let n = data.len();
    if n == 0 {
        return;
    }
    let gap = 2.0;
    let bw = ((rect.width() - gap * (n as f32 - 1.0)) / n as f32).max(1.0);
    let max_abs = data.iter().fold(f32::EPSILON, |m, v| m.max(v.abs()));
    let mid = rect.center().y;
    let half = rect.height() / 2.0 - 1.0;
    painter.hline(
        rect.x_range(),
        mid,
        Stroke::new(1.0_f32, crate::ui::layout::grey(30)),
    );
    for (i, &v) in data.iter().enumerate() {
        let x = rect.left() + i as f32 * (bw + gap);
        let h = (v.abs() / max_abs * half).max(1.5);
        let (r, tone) = if v >= 0.0 {
            (
                Rect::from_min_max(pos2(x, mid - h), pos2(x + bw, mid)),
                Tone::Red,
            )
        } else {
            (
                Rect::from_min_max(pos2(x, mid), pos2(x + bw, mid + h)),
                Tone::Green,
            )
        };
        painter.rect_filled(r, 1.0, tone.accent());
    }
}

fn draw_bar(painter: &Painter, rect: Rect, frac: f32, accent: Color32) {
    painter.rect_filled(rect, 2.0, crate::ui::layout::grey(28));
    let mut fill = rect;
    fill.set_width(rect.width() * frac.clamp(0.0, 1.0));
    painter.rect_filled(fill, 2.0, accent);
}

fn draw_segments(painter: &Painter, rect: Rect, parts: &[(f32, Color32)]) {
    painter.rect_filled(rect, 2.0, crate::ui::layout::grey(28));
    let mut x = rect.left();
    for &(frac, color) in parts {
        let w = (rect.width() * frac).max(0.0);
        if w < 1.0 {
            continue;
        }
        let seg = Rect::from_min_max(
            pos2(x, rect.top()),
            pos2((x + w - 1.0).min(rect.right()), rect.bottom()),
        );
        painter.rect_filled(seg, 1.0, color);
        x += w;
    }
}

// ───────────────────────────── the widget ─────────────────────────────

/// Paint one card into an exact rect. Use `kpi_grid` unless you need custom placement.
pub fn kpi_card_at(ui: &mut Ui, rect: Rect, idx: usize, k: &Kpi) -> Response {
    let resp = ui.interact(rect, ui.id().with(("kpi", idx)), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let accent = k.tone.accent();
        let inner_w = rect.width() - 2.0 * PAD_X;

        // 1. liquid glass background with specular edge and hover glow
        if resp.hovered() {
            for k in (1..=3).rev() {
                let e = k as f32 * 2.2_f32;
                painter.rect_filled(rect.expand(e), RADIUS + e, accent.gamma_multiply(0.04));
            }
        }

        let pts = outline(rect);
        painter.add(Shape::mesh(gradient_mesh(
            rect,
            &pts,
            k.tone.tint(),
            BG_END,
        )));

        // Top specular reflection line
        let spec_left = rect.min.x + NOTCH_R;
        let spec_right = rect.max.x - RADIUS;
        if spec_right > spec_left {
            let spec_color = if resp.hovered() {
                Color32::from_rgba_unmultiplied(210, 235, 255, 140)
            } else {
                Color32::from_rgba_unmultiplied(185, 215, 250, 75)
            };
            painter.hline(
                spec_left..=spec_right,
                rect.top() + 1.0,
                Stroke::new(1.0, spec_color),
            );
        }

        let (border_col, border_w) = if resp.hovered() {
            (Color32::from_rgba_unmultiplied(69, 185, 255, 130), 1.0_f32)
        } else {
            (Color32::from_rgba_unmultiplied(83, 109, 155, 65), 1.0_f32)
        };
        painter.add(Shape::closed_line(pts, Stroke::new(border_w, border_col)));

        // 2. badge in the notch
        let bc = rect.min + vec2(BADGE_R + BADGE_INSET, BADGE_R + BADGE_INSET);
        painter.circle_filled(bc, BADGE_R + 6.0, accent.gamma_multiply(0.10));
        painter.circle_filled(bc, BADGE_R + 3.0, accent.gamma_multiply(0.14));
        painter.circle(bc, BADGE_R, BG_END, Stroke::new(2.0_f32, accent));
        painter.text(
            bc,
            Align2::CENTER_CENTER,
            &k.icon,
            FontId::proportional(17.0),
            accent,
        );

        // 3. label: beside the badge, centered on it
        let label_x = rect.min.x + NOTCH_R + 6.0;
        let label_font = FontId::proportional(11.5);
        let lh = line_h(painter, &label_font);
        text_ellipsis(
            painter,
            pos2(label_x, bc.y - lh * 0.5),
            &k.label.to_uppercase(),
            label_font,
            crate::ui::layout::grey(190),
            rect.max.x - PAD_X - label_x,
        );

        // 4. value row (shrinks to fit) + optional sparkline / bars on its right
        let mut size_px = 26.0;
        let mut galley =
            painter.layout_no_wrap(k.value.clone(), FontId::monospace(size_px), Color32::WHITE);
        if galley.size().x > inner_w {
            size_px *= inner_w / galley.size().x;
            galley =
                painter.layout_no_wrap(k.value.clone(), FontId::monospace(size_px), Color32::WHITE);
        }
        let value_w = galley.size().x;
        painter.galley(
            pos2(
                rect.min.x + PAD_X,
                rect.min.y + VALUE_CY - galley.size().y / 2.0,
            ),
            galley,
            Color32::WHITE,
        );

        if matches!(k.viz, Viz::Spark(_) | Viz::Bars(_)) {
            let viz_w = (inner_w - value_w - VIZ_GAP).min(VIZ_W);
            if viz_w >= VIZ_MIN_W {
                let viz_rect = Rect::from_min_size(
                    pos2(
                        rect.max.x - PAD_X - viz_w,
                        rect.min.y + VALUE_CY - VALUE_H / 2.0,
                    ),
                    vec2(viz_w, VALUE_H),
                );
                match &k.viz {
                    Viz::Spark(d) => draw_sparkline(painter, viz_rect, d, accent),
                    Viz::Bars(d) => draw_diverging_bars(painter, viz_rect, d),
                    _ => {}
                }
            }
        }

        // 5. footer + optional bar row (positions are measured from the bottom so
        //    the footer baseline is identical on every card)
        let foot_font = FontId::proportional(11.0);
        let fh = line_h(painter, &foot_font);
        let foot_y = rect.max.y - PAD_BOTTOM - fh;
        let bar_rect = Rect::from_min_size(
            pos2(rect.min.x + PAD_X, foot_y - BAR_TO_FOOT - BAR_H),
            vec2(inner_w, BAR_H),
        );
        match &k.viz {
            Viz::Bar(f) => draw_bar(painter, bar_rect, *f, accent),
            Viz::Segments(parts) => draw_segments(painter, bar_rect, parts),
            _ => {}
        }
        text_ellipsis(
            painter,
            pos2(rect.min.x + PAD_X, foot_y),
            &k.foot,
            foot_font,
            crate::ui::layout::grey(150),
            inner_w,
        );
    }
    match &k.tooltip {
        Some(t) => resp.on_hover_text(t),
        None => resp,
    }
}

/// Responsive grid. Cards in a row share the full width equally; the first card starts at
/// the panel's left edge and the last ends at its right edge. Row gap = column gap = GAP.
/// If a row has fewer cards than columns (narrow window), columns stay aligned.
pub fn kpi_grid(ui: &mut Ui, items: &[Kpi]) {
    if items.is_empty() {
        return;
    }
    let avail = ui.available_width();
    let cols = (((avail + GAP) / (CARD_MIN_W + GAP)).floor() as usize).clamp(1, items.len());
    let w = (avail - GAP * (cols as f32 - 1.0)) / cols as f32;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = GAP;
        for (r, row) in items.chunks(cols).enumerate() {
            let (row_rect, _) = ui.allocate_exact_size(vec2(avail, CARD_H), Sense::hover());
            for (c, k) in row.iter().enumerate() {
                // round edges (not widths) so there are no seams and the last card
                // ends exactly on the right edge
                let x0 = (row_rect.min.x + c as f32 * (w + GAP)).round();
                let x1 = (row_rect.min.x + c as f32 * (w + GAP) + w).round();
                let rect = Rect::from_min_max(pos2(x0, row_rect.min.y), pos2(x1, row_rect.max.y));
                kpi_card_at(ui, rect, r * cols + c, k);
            }
        }
    });
}

// ───────────────────────────── building the 5 cards ─────────────────────────────
// Everything below is wiring. Replace HistoryStats with your real data and fmt_* with
// your app's own byte formatter.

pub struct HistoryStats {
    pub drive_total: u64,
    pub drive_used: u64,
    /// Total usage (bytes) per COMPLETED scan, oldest -> newest. Exclude cancelled scans.
    pub usage_series: Vec<f32>,
    /// Growth per day in bytes (+ growth / - shrink), oldest -> newest.
    pub daily_deltas: Vec<f32>,
    pub net_change: i64,
    /// Average bytes per day. `None` while history spans less than ~24h.
    pub per_day: Option<f64>,
    /// (category name, bytes): duplicates, trash, caches, old logs...
    pub reclaimable: Vec<(&'static str, u64)>,
    /// (short name, full path, bytes grown)
    pub top_grower: Option<(String, String, i64)>,
}

pub fn fmt_bytes(b: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1000.0 && i < U.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    if i == 0 {
        format!("{} B", b)
    } else {
        format!("{:.2} {}", v, U[i])
    }
}

pub fn fmt_signed(b: i64) -> String {
    let sign = if b < 0 { '−' } else { '+' }; // U+2212, not a hyphen
    format!("{sign}{}", fmt_bytes(b.unsigned_abs()))
}

pub fn build_kpis(s: &HistoryStats) -> Vec<Kpi> {
    let mut v = Vec::with_capacity(5);

    // 1. Disk used: blue, amber at 80%, red at 90%
    let frac = if s.drive_total > 0 {
        s.drive_used as f32 / s.drive_total as f32
    } else {
        0.0
    };
    v.push(
        Kpi::new(
            "Disk used",
            fmt_bytes(s.drive_used),
            format!("of {} · {:.1}%", fmt_bytes(s.drive_total), frac * 100.0),
            "◔",
            Tone::usage(frac),
        )
        .viz(Viz::Bar(frac))
        .tooltip("Whole drive"),
    );

    // 2. Net storage change: green if shrinking, red if growing, with a usage sparkline
    v.push(
        Kpi::new(
            "Net storage change",
            fmt_signed(s.net_change),
            format!("across {} scans", s.usage_series.len()),
            "⇅",
            Tone::from_delta(s.net_change),
        )
        .viz(Viz::Spark(s.usage_series.clone())),
    );

    // 3. Days until full: violet, amber under 90 days, red under 30
    let free = s.drive_total.saturating_sub(s.drive_used) as f64;
    let days = s.per_day.filter(|r| *r > 0.0).map(|r| free / r);
    let (value, foot) = match (s.per_day, days) {
        (None, _) => ("—".to_string(), "needs 24h+ of history".to_string()),
        (Some(_), None) => ("Stable".to_string(), "usage is not growing".to_string()),
        (Some(r), Some(d)) => (
            if d >= 365.0 {
                "> 1 year".to_string()
            } else {
                format!("{:.0} days", d)
            },
            format!("at {}/day", fmt_signed(r as i64)),
        ),
    };
    v.push(
        Kpi::new("Days until full", value, foot, "⌛", Tone::forecast(days))
            .viz(Viz::Bars(s.daily_deltas.clone())),
    );

    // 4. Reclaimable: teal, one segment per category
    let total: u64 = s.reclaimable.iter().map(|(_, b)| *b).sum();
    let shades = [
        Color32::from_rgb(0x2d, 0xd4, 0xbf),
        Color32::from_rgb(0x5e, 0xea, 0xd4),
        Color32::from_rgb(0x14, 0xb8, 0xa6),
        Color32::from_rgb(0x99, 0xf6, 0xe4),
    ];
    let parts: Vec<(f32, Color32)> = s
        .reclaimable
        .iter()
        .enumerate()
        .map(|(i, (_, b))| {
            (
                if total > 0 {
                    *b as f32 / total as f32
                } else {
                    0.0
                },
                shades[i % shades.len()],
            )
        })
        .collect();
    let names: Vec<&str> = s.reclaimable.iter().map(|(n, _)| *n).collect();
    v.push(
        Kpi::new(
            "Reclaimable",
            fmt_bytes(total),
            names.join(" · "),
            "♻",
            Tone::Teal,
        )
        .viz(Viz::Segments(parts))
        .tooltip("Space you can free: duplicates, trash, caches and similar"),
    );

    // 5. Top grower: orange (kept distinct from the red/green of net change)
    match &s.top_grower {
        Some((name, path, bytes)) => v.push(
            Kpi::new(
                "Top grower",
                fmt_signed(*bytes),
                format!("Biggest space increase: {name}"),
                "▲",
                Tone::Orange,
            )
            .tooltip(path.clone()),
        ),
        None => v.push(Kpi::new(
            "Top grower",
            "—",
            "no space increase",
            "▲",
            Tone::Slate,
        )),
    }
    v
}
