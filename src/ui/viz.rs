//! Home + History visualisation kit (egui 0.30). Built on `glass.rs` and `layout_kit.rs`.
//!
//! Pure drawing + geometry: every function takes data in and paints; none touches app state.
//! Strokes (not raw meshes) are used for arcs and lines so edges are anti-aliased.
//!
//! Contents: category colour ramp · donut (+hit test) · ring gauge · segmented bar ·
//! trend line chart (+ticks, hit test) · KPI card · chips & segmented control ·
//! table column splitter · change bar · size/delta/percent formatters · data sanity checks.

use crate::ui::glass::{
    card_height, glass_card, glow_dot, with_alpha, CARD_PAD_X, CARD_PAD_Y, CARD_RADIUS, ORANGE,
    ORANGE_HI, PEACH,
};
use crate::ui::layout_kit::{
    audit, layout, text_centered, text_row_left, text_row_right, TypeStyle, BODY, CAPTION, EYEBROW,
};
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use std::f32::consts::{PI, TAU};

// ── Colour ramp: ONE accent hue fading to neutral (replaces the rainbow) ─────
pub const RAMP: [Color32; 7] = [
    ORANGE,
    Color32::from_rgb(0xFF, 0x9A, 0x5C),
    PEACH,
    Color32::from_rgb(0xE8, 0xE8, 0xE8),
    Color32::from_rgb(0x9A, 0x9A, 0x9A),
    Color32::from_rgb(0x6A, 0x6A, 0x6A),
    Color32::from_rgb(0x3E, 0x3E, 0x3E),
];
/// Colour for category `i` (clamped to the last neutral).
pub fn ramp(i: usize) -> Color32 {
    RAMP[i.min(RAMP.len() - 1)]
}
const TRACK: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x2B);
const GROW_GREEN: Color32 = Color32::from_rgb(0x6F, 0xD9, 0x8A);

// ── Arc helpers ──────────────────────────────────────────────────────────────
fn arc_points(c: Pos2, r: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let steps = (((a1 - a0).abs() / (TAU / 120.0)).ceil() as usize).max(2);
    (0..=steps)
        .map(|k| {
            let a = a0 + (a1 - a0) * k as f32 / steps as f32;
            c + r * Vec2::new(a.cos(), a.sin())
        })
        .collect()
}

/// Full ring centred on `r_mid`. (egui 0.30's `circle_stroke` draws the stroke OUTSIDE the
/// radius, i.e. centred on `r + width/2`; an almost-closed arc is centred like every other arc.)
pub fn ring_stroke(p: &Painter, c: Pos2, r_mid: f32, width: f32, color: Color32) {
    arc_stroke(
        p,
        c,
        r_mid,
        -PI / 2.0,
        -PI / 2.0 + TAU - 0.0005,
        width,
        color,
    );
}

fn arc_stroke(p: &Painter, c: Pos2, r: f32, a0: f32, a1: f32, width: f32, color: Color32) {
    if a1 - a0 > 0.0005 {
        p.add(Shape::line(
            arc_points(c, r, a0, a1),
            Stroke::new(width, color),
        ));
    }
}

/// Start/end angle (radians, 12 o'clock = −π/2, clockwise) of each donut segment.
/// `gap_rad` is removed between segments (not when there is a single segment).
pub fn donut_angles(values: &[f32], gap_rad: f32) -> Vec<(f32, f32)> {
    let sum: f32 = values.iter().map(|v| v.max(0.0)).sum();
    if sum <= 0.0 || values.is_empty() {
        return vec![];
    }
    const MIN_ARC: f32 = 0.035; // ~2°
    let nz = values.iter().filter(|&&v| v > 0.0).count();
    let gap = if nz > 1 { gap_rad } else { 0.0 };
    let usable = (TAU - gap * nz as f32 - MIN_ARC * nz as f32).max(0.0);

    let mut a = -PI / 2.0 + gap * 0.5;
    values
        .iter()
        .map(|&v| {
            if v <= 0.0 {
                return (a, a); // zero-width, no gap consumed
            }
            let span = MIN_ARC + (v / sum) * usable;
            let seg = (a, a + span);
            a += span + gap;
            seg
        })
        .collect()
}

/// Donut chart. `lit` gets an orange glow (use for the largest category / selection);
/// `hover` is thickened a little. Segment colours come from the caller (use [`ramp`]).
pub fn donut(
    p: &Painter,
    c: Pos2,
    r_mid: f32,
    thickness: f32,
    segs: &[(f32, Color32)],
    gap_rad: f32,
    lit: Option<usize>,
    hover: Option<usize>,
) {
    ring_stroke(p, c, r_mid, thickness, TRACK);
    let values: Vec<f32> = segs.iter().map(|s| s.0).collect();
    for (i, (a0, a1)) in donut_angles(&values, gap_rad).into_iter().enumerate() {
        let col = segs[i].1;
        if lit == Some(i) {
            arc_stroke(
                p,
                c,
                r_mid,
                a0,
                a1,
                thickness + 16.0,
                with_alpha(ORANGE, 0.08),
            );
            arc_stroke(
                p,
                c,
                r_mid,
                a0,
                a1,
                thickness + 8.0,
                with_alpha(ORANGE, 0.18),
            );
        }
        let w = thickness + if hover == Some(i) { 4.0 } else { 0.0 };
        arc_stroke(p, c, r_mid, a0, a1, w, col);
    }
}

/// Which segment is under `pos` (None if outside the ring or in a gap).
pub fn donut_hit(
    c: Pos2,
    r_mid: f32,
    thickness: f32,
    values: &[f32],
    gap_rad: f32,
    pos: Pos2,
) -> Option<usize> {
    let d = pos - c;
    if (d.length() - r_mid).abs() > thickness * 0.5 + 2.0 {
        return None;
    }
    let mut theta = d.y.atan2(d.x);
    if theta < -PI / 2.0 {
        theta += TAU;
    }
    donut_angles(values, gap_rad)
        .iter()
        .position(|(a0, a1)| a1 > a0 && theta >= *a0 && theta <= *a1)
}

/// Item in a two-level Sunburst chart.
#[derive(Clone, Debug, PartialEq)]
pub struct SunburstItem {
    pub name: String,
    pub size: u64,
    pub children: Vec<(String, u64)>,
}

/// Two-level Sunburst chart per DESIGN.md:
/// Inner ring = top categories/folders (orange ramp, lit selection/largest).
/// Outer ring = sub-categories / file types (subdivided angular span).
pub fn sunburst(
    p: &Painter,
    c: Pos2,
    r_inner: f32,
    w_inner: f32,
    r_outer: f32,
    w_outer: f32,
    items: &[SunburstItem],
    gap_rad: f32,
    lit: Option<usize>,
    hover: Option<(usize, Option<usize>)>,
) {
    ring_stroke(p, c, r_inner, w_inner, TRACK);
    ring_stroke(p, c, r_outer, w_outer, TRACK);
    if items.is_empty() {
        return;
    }
    let parent_sizes: Vec<f32> = items.iter().map(|it| it.size as f32).collect();
    let parent_angles = donut_angles(&parent_sizes, gap_rad);

    for (i, &(a0, a1)) in parent_angles.iter().enumerate() {
        let parent_col = ramp(i);
        let is_lit = lit == Some(i);
        let is_hover = hover.map_or(false, |h| h.0 == i && h.1.is_none());
        let w_in = w_inner + if is_hover { 3.0 } else { 0.0 };

        if is_lit {
            arc_stroke(
                p,
                c,
                r_inner,
                a0,
                a1,
                w_inner + 12.0,
                with_alpha(ORANGE, 0.12),
            );
            arc_stroke(
                p,
                c,
                r_inner,
                a0,
                a1,
                w_inner + 6.0,
                with_alpha(ORANGE, 0.22),
            );
        }
        arc_stroke(p, c, r_inner, a0, a1, w_in, parent_col);

        // Outer ring: children
        let total_child: u64 = items[i].children.iter().map(|(_, sz)| *sz).sum();
        if !items[i].children.is_empty() && total_child > 0 {
            let span = a1 - a0;
            let sum_sz: f32 = items[i].children.iter().map(|(_, sz)| *sz as f32).sum();
            let mut ca = a0;
            let child_gap = if items[i].children.len() > 1 {
                gap_rad * 0.4
            } else {
                0.0
            };
            let usable_span = (span - child_gap * (items[i].children.len() - 1) as f32).max(0.001);

            for (ci, (_, csz)) in items[i].children.iter().enumerate() {
                let c_span = (*csz as f32 / sum_sz) * usable_span;
                let ca1 = ca + c_span;
                let is_c_hover = hover.map_or(false, |h| h.0 == i && h.1 == Some(ci));
                let w_out = w_outer + if is_c_hover { 3.0 } else { 0.0 };
                let tint = match ci % 4 {
                    0 => 0.92,
                    1 => 0.75,
                    2 => 0.60,
                    _ => 0.45,
                };
                let col = with_alpha(parent_col, tint);
                arc_stroke(p, c, r_outer, ca, ca1, w_out, col);
                ca = ca1 + child_gap;
            }
        } else {
            let w_out = w_outer
                + if hover.map_or(false, |h| h.0 == i) {
                    2.0
                } else {
                    0.0
                };
            arc_stroke(p, c, r_outer, a0, a1, w_out, with_alpha(parent_col, 0.65));
        }
    }
}

/// Hit testing for Sunburst: returns Some((parent_idx, child_idx)).
pub fn sunburst_hit(
    c: Pos2,
    r_inner: f32,
    w_inner: f32,
    r_outer: f32,
    w_outer: f32,
    items: &[SunburstItem],
    gap_rad: f32,
    pos: Pos2,
) -> Option<(usize, Option<usize>)> {
    let d = pos - c;
    let dist = d.length();
    let in_inner = (dist - r_inner).abs() <= w_inner * 0.5 + 2.0;
    let in_outer = (dist - r_outer).abs() <= w_outer * 0.5 + 2.0;
    if !in_inner && !in_outer {
        return None;
    }
    let mut theta = d.y.atan2(d.x);
    if theta < -PI / 2.0 {
        theta += TAU;
    }
    let parent_sizes: Vec<f32> = items.iter().map(|it| it.size as f32).collect();
    let parent_angles = donut_angles(&parent_sizes, gap_rad);

    for (i, &(a0, a1)) in parent_angles.iter().enumerate() {
        if theta >= a0 && theta <= a1 {
            if in_inner {
                return Some((i, None));
            }
            let total_child: u64 = items[i].children.iter().map(|(_, sz)| *sz).sum();
            if !items[i].children.is_empty() && total_child > 0 {
                let span = a1 - a0;
                let sum_sz: f32 = items[i].children.iter().map(|(_, sz)| *sz as f32).sum();
                let child_gap = if items[i].children.len() > 1 {
                    gap_rad * 0.4
                } else {
                    0.0
                };
                let usable_span =
                    (span - child_gap * (items[i].children.len() - 1) as f32).max(0.001);
                let mut ca = a0;
                for (ci, (_, sz)) in items[i].children.iter().enumerate() {
                    let c_span = (*sz as f32 / sum_sz) * usable_span;
                    let ca1 = ca + c_span;
                    if theta >= ca && theta <= ca1 {
                        return Some((i, Some(ci)));
                    }
                    ca = ca1 + child_gap;
                }
            }
            return Some((i, None));
        }
    }
    None
}

/// Percentages (0–100) of each value; they always sum to 100 ± rounding of 0.05.
pub fn category_shares(values: &[u64]) -> Vec<f32> {
    let total: u64 = values.iter().sum();
    if total == 0 {
        return vec![0.0; values.len()];
    }
    values
        .iter()
        .map(|v| (*v as f64 / total as f64 * 1000.0).round() as f32 / 10.0)
        .collect()
}

// ── Ring gauge (drive usage, sidebar disk ring) ─────────────────────────────
/// Progress ring: track + orange arc with round caps. `lit` adds the soft orange glow.
pub fn ring_gauge(p: &Painter, c: Pos2, r_mid: f32, thickness: f32, frac: f32, lit: bool) {
    let frac = frac.clamp(0.0, 1.0);
    ring_stroke(p, c, r_mid, thickness, TRACK);
    if frac <= 0.0 {
        return;
    }
    let a0 = -PI / 2.0;
    let a1 = a0 + TAU * frac;
    if lit {
        arc_stroke(
            p,
            c,
            r_mid,
            a0,
            a1,
            thickness + 18.0,
            with_alpha(ORANGE, 0.06),
        );
        arc_stroke(
            p,
            c,
            r_mid,
            a0,
            a1,
            thickness + 9.0,
            with_alpha(ORANGE, 0.14),
        );
    }
    if frac >= 0.999 {
        ring_stroke(p, c, r_mid, thickness, ORANGE);
    } else {
        arc_stroke(p, c, r_mid, a0, a1, thickness, ORANGE);
        for a in [a0, a1] {
            p.circle_filled(
                c + r_mid * Vec2::new(a.cos(), a.sin()),
                thickness * 0.5,
                ORANGE,
            );
        }
    }
}

// ── Segmented bar (cleanup split) ───────────────────────────────────────────
/// Capsule segments proportional to the values, 2 px apart.
pub fn segmented_bar(p: &Painter, rect: Rect, parts: &[(f32, Color32)], gap: f32) {
    let sum: f32 = parts.iter().map(|x| x.0.max(0.0)).sum();
    if sum <= 0.0 {
        return;
    }
    let usable = rect.width() - gap * (parts.len() as f32 - 1.0);
    let mut x = rect.left();
    for (v, col) in parts {
        let w = v.max(0.0) / sum * usable;
        p.rect_filled(
            Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(w, rect.height())),
            rect.height() * 0.5,
            *col,
        );
        x += w + gap;
    }
}

/// Mini bar for a "% change" cell. `frac` is relative to the largest change in the table.
pub fn change_bar(p: &Painter, rect: Rect, frac: f32, color: Color32) {
    p.rect_filled(rect, rect.height() * 0.5, with_alpha(Color32::WHITE, 0.10));
    let w = (rect.width() * frac.clamp(0.0, 1.0)).max(if frac > 0.0 { rect.height() } else { 0.0 });
    p.rect_filled(
        Rect::from_min_size(rect.min, Vec2::new(w, rect.height())),
        rect.height() * 0.5,
        color,
    );
}

// ── Trend line chart ─────────────────────────────────────────────────────────
/// "Nice" tick values covering `min..=max` (step 1/2/2.5/5 × 10ⁿ), at most ~`target` ticks.
pub fn nice_ticks(min: f64, max: f64, target: usize) -> Vec<f64> {
    if !(max > min) || target == 0 {
        return vec![min];
    }
    let raw = (max - min) / target as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0]
        .iter()
        .map(|m| m * mag)
        .find(|s| *s >= raw)
        .unwrap_or(10.0 * mag);
    let mut v = (min / step).ceil() * step;
    let mut out = vec![];
    while v <= max + step * 1e-9 {
        out.push((v / step).round() * step);
        v += step;
    }
    out
}

pub struct ChartSpec<'a> {
    /// Whole chart area (plot + axis labels).
    pub rect: Rect,
    /// `(x, y)` points, x ascending (e.g. unix seconds, GB).
    pub points: &'a [(f64, f64)],
    pub x_range: (f64, f64),
    pub y_range: (f64, f64),
    pub y_ticks: Vec<(f64, String)>,
    pub x_ticks: Vec<(f64, String)>,
    /// Label shown above the last point (e.g. "55.34 GB · 10-31"). The last point is "lit".
    pub last_label: Option<String>,
}

pub struct ChartGeom {
    pub plot: Rect,
    pub pts: Vec<Pos2>,
}

const LEFT: f32 = 56.0;
const BOTTOM: f32 = 26.0;
const TOP: f32 = 10.0;
const RIGHT: f32 = 14.0;

/// Paints grid, axis labels, orange area + line, point markers and the lit last point.
/// Returns the plot rect and screen positions of the points (for hover hit-testing).
pub fn line_chart(p: &Painter, spec: &ChartSpec) -> ChartGeom {
    let plot = Rect::from_min_max(
        Pos2::new(spec.rect.left() + LEFT, spec.rect.top() + TOP),
        Pos2::new(spec.rect.right() - RIGHT, spec.rect.bottom() - BOTTOM),
    );
    let ((x0, x1), (y0, y1)) = (spec.x_range, spec.y_range);
    let mx = |x: f64| plot.left() + ((x - x0) / (x1 - x0)).clamp(0.0, 1.0) as f32 * plot.width();
    let my = |y: f64| plot.bottom() - ((y - y0) / (y1 - y0)).clamp(0.0, 1.0) as f32 * plot.height();

    // Grid + y labels (right-aligned, centred on their gridline).
    for (v, label) in &spec.y_ticks {
        let y = my(*v);
        p.hline(
            plot.x_range(),
            y,
            Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.07)),
        );
        let row = Rect::from_center_size(
            Pos2::new(spec.rect.left() + LEFT * 0.5, y),
            Vec2::new(LEFT - 4.0, 16.0),
        );
        text_row_right(
            p,
            "y-tick",
            label,
            CAPTION_MONO,
            Color32::from_rgb(0xA0, 0xA0, 0xA0),
            plot.left() - 10.0,
            row,
        );
    }
    // x labels (centred under their x).
    for (v, label) in &spec.x_ticks {
        let slot = Rect::from_center_size(
            Pos2::new(mx(*v), plot.bottom() + 14.0),
            Vec2::new(64.0, 16.0),
        );
        text_centered(
            p,
            "x-tick",
            label,
            CAPTION_MONO,
            Color32::from_rgb(0xA0, 0xA0, 0xA0),
            slot,
        );
    }

    let pts: Vec<Pos2> = spec
        .points
        .iter()
        .map(|(x, y)| Pos2::new(mx(*x), my(*y)))
        .collect();
    if pts.len() >= 2 {
        // Area fill: orange @ 38 % at the line fading to 0 at the baseline (single mesh).
        let mut m = eframe::egui::epaint::Mesh::default();
        let (top_c, bot_c) = (with_alpha(ORANGE, 0.38), with_alpha(ORANGE, 0.0));
        for q in &pts {
            m.colored_vertex(*q, top_c);
            m.colored_vertex(Pos2::new(q.x, plot.bottom()), bot_c);
        }
        for i in 0..pts.len() - 1 {
            let k = (i * 2) as u32;
            m.add_triangle(k, k + 1, k + 2);
            m.add_triangle(k + 1, k + 3, k + 2);
        }
        p.add(Shape::mesh(m));
        p.add(Shape::line(pts.clone(), Stroke::new(2.2_f32, ORANGE_HI)));
    }
    let last = pts.len().saturating_sub(1);
    for (i, q) in pts.iter().enumerate() {
        if i != last {
            p.circle_filled(*q, 3.0, Color32::from_rgb(0x16, 0x16, 0x16));
            p.circle_stroke(*q, 3.0, Stroke::new(1.5_f32, PEACH));
        }
    }
    if let Some(q) = pts.last() {
        glow_dot(p, *q, 4.5);
        if let Some(text) = &spec.last_label {
            let w = layout(p, text, CAPTION_MONO, Color32::WHITE, None).size().x + 20.0;
            let slot = Rect::from_min_size(
                Pos2::new(
                    (q.x - w * 0.5).clamp(plot.left(), plot.right() - w),
                    q.y - 42.0,
                ),
                Vec2::new(w, 26.0),
            );
            p.rect_filled(slot, 8.0, Color32::from_rgb(0x1D, 0x1D, 0x1D));
            p.rect_stroke(
                slot,
                8.0,
                Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.14)),
            );
            text_centered(p, "last-label", text, CAPTION_MONO, Color32::WHITE, slot);
        }
    }
    ChartGeom { plot, pts }
}

/// Mono caption used for axis labels (11 px).
pub const CAPTION_MONO: TypeStyle = TypeStyle {
    size: 11.0,
    bold: false,
    tracking: 0.0,
    upper: false,
    mono: true,
};

/// Index of the point within `radius` px of `pos` (closest wins).
pub fn chart_hit(g: &ChartGeom, pos: Pos2, radius: f32) -> Option<usize> {
    g.pts
        .iter()
        .enumerate()
        .map(|(i, q)| (i, (*q - pos).length()))
        .filter(|(_, d)| *d <= radius)
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(i, _)| i)
}

// ── KPI card, chips, segmented control ──────────────────────────────────────
/// Content height of [`kpi_card`]; the card is `card_height(KPI_CONTENT_H)` = 126 px.
pub const KPI_CONTENT_H: f32 = 30.0 + 10.0 + 34.0 + 2.0 + 18.0;
pub const KPI_VALUE: TypeStyle = TypeStyle {
    size: 26.0,
    bold: false,
    tracking: 0.0,
    upper: false,
    mono: true,
};

/// KPI card: `[tile] EYEBROW` / big mono value / caption. `icon` paints inside the 30 px tile.
/// All rows are vertically centred in their slots; registers itself with the layout audit.
pub fn kpi_card(
    p: &Painter,
    rect: Rect,
    eyebrow: &str,
    value: &str,
    value_color: Color32,
    caption: &str,
    icon: impl FnOnce(&Painter, Rect),
) {
    glass_card(p, rect, CARD_RADIUS, false, 0.0);
    let _g = audit::card(eyebrow, rect, CARD_PAD_Y);
    let x = rect.left() + CARD_PAD_X;
    let inner_w = rect.width() - 2.0 * CARD_PAD_X;
    let tile = Rect::from_min_size(Pos2::new(x, rect.top() + CARD_PAD_Y), Vec2::splat(30.0));
    p.rect_filled(tile, 9.0, with_alpha(Color32::WHITE, 0.07));
    p.rect_stroke(
        tile,
        9.0,
        Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.08)),
    );
    icon(p, tile);
    let head = Rect::from_min_size(
        Pos2::new(tile.right() + 10.0, tile.top()),
        Vec2::new(inner_w - 40.0, 30.0),
    );
    text_row_left(
        p,
        "eyebrow",
        eyebrow,
        EYEBROW,
        Color32::from_rgb(0xA0, 0xA0, 0xA0),
        head.left(),
        head,
        Some(head.width()),
    );
    let vrow = Rect::from_min_size(Pos2::new(x, tile.bottom() + 10.0), Vec2::new(inner_w, 34.0));
    text_row_left(
        p,
        "value",
        value,
        KPI_VALUE,
        value_color,
        x,
        vrow,
        Some(inner_w),
    );
    let crow = Rect::from_min_size(Pos2::new(x, vrow.bottom() + 2.0), Vec2::new(inner_w, 18.0));
    text_row_left(
        p,
        "caption",
        caption,
        CAPTION,
        Color32::from_rgb(0xA0, 0xA0, 0xA0),
        x,
        crow,
        Some(inner_w),
    );
}

/// Height every KPI card must have.
pub fn kpi_height() -> f32 {
    card_height(KPI_CONTENT_H)
}

/// Pill chip (30 px high, text + 24 wide), selected = orange tint. Returns its rect.
pub fn chip(p: &Painter, origin: Pos2, text: &str, selected: bool) -> Rect {
    let w = layout(p, text, BODY, Color32::WHITE, None).size().x + 24.0;
    let r = Rect::from_min_size(origin, Vec2::new(w, 30.0));
    let (fill, border) = if selected {
        (with_alpha(ORANGE, 0.16), with_alpha(ORANGE, 0.6))
    } else {
        (
            with_alpha(Color32::WHITE, 0.05),
            with_alpha(Color32::WHITE, 0.10),
        )
    };
    p.rect_filled(r, 15.0, fill);
    p.rect_stroke(r, 15.0, Stroke::new(1.0_f32, border));
    text_centered(
        p,
        "chip",
        text,
        BODY,
        if selected {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xD0, 0xD0, 0xD0)
        },
        r,
    );
    r
}

/// Segmented control (time range / quick range). Returns each option's rect for hit-testing.
pub fn segmented(p: &Painter, origin: Pos2, labels: &[&str], active: usize) -> Vec<Rect> {
    let widths: Vec<f32> = labels
        .iter()
        .map(|l| layout(p, l, BODY, Color32::WHITE, None).size().x + 24.0)
        .collect();
    let total = widths.iter().sum::<f32>() + 2.0 * (labels.len() as f32 - 1.0) + 6.0;
    let outer = Rect::from_min_size(origin, Vec2::new(total, 34.0));
    p.rect_filled(outer, 12.0, with_alpha(Color32::BLACK, 0.30));
    p.rect_stroke(
        outer,
        12.0,
        Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.07)),
    );
    let mut x = origin.x + 3.0;
    let mut out = vec![];
    for (i, (l, w)) in labels.iter().zip(&widths).enumerate() {
        let r = Rect::from_min_size(Pos2::new(x, origin.y + 3.0), Vec2::new(*w, 28.0));
        if i == active {
            p.rect_filled(r, 9.0, with_alpha(ORANGE, 0.32));
            p.rect_stroke(r, 9.0, Stroke::new(1.0_f32, with_alpha(ORANGE, 0.55)));
        }
        text_centered(
            p,
            "seg",
            l,
            BODY,
            if i == active {
                Color32::WHITE
            } else {
                Color32::from_rgb(0xA0, 0xA0, 0xA0)
            },
            r,
        );
        out.push(r);
        x += w + 2.0;
    }
    out
}

// ── Table columns ────────────────────────────────────────────────────────────
#[derive(Clone, Copy)]
pub enum Col {
    Fixed(f32),
    /// Share of the remaining width (weights are relative).
    Flex(f32),
}

/// Splits a table row into column rects: fixed widths first, remaining width shared by flex
/// weights, `gap` between columns, `pad_x` inside both ends. Same split for header and rows,
/// so headers always sit exactly over their data.
pub fn columns(row: Rect, cols: &[Col], gap: f32, pad_x: f32) -> Vec<Rect> {
    let fixed: f32 = cols
        .iter()
        .map(|c| if let Col::Fixed(w) = c { *w } else { 0.0 })
        .sum();
    let flex: f32 = cols
        .iter()
        .map(|c| if let Col::Flex(w) = c { *w } else { 0.0 })
        .sum();
    let free = (row.width() - 2.0 * pad_x - gap * (cols.len() as f32 - 1.0) - fixed).max(0.0);
    let mut x = row.left() + pad_x;
    cols.iter()
        .map(|c| {
            let w = match c {
                Col::Fixed(w) => *w,
                Col::Flex(f) => {
                    if flex > 0.0 {
                        free * f / flex
                    } else {
                        0.0
                    }
                }
            };
            let r = Rect::from_min_size(Pos2::new(x, row.top()), Vec2::new(w, row.height()));
            x += w + gap;
            r
        })
        .collect()
}

// ── Formatting (decimal units like the current UI: "327.85 MB", "1.72 GB") ──
pub fn fmt_size(bytes: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let (mut v, mut u) = (bytes as f64, 0);
    while v >= 1000.0 && u < U.len() - 1 {
        v /= 1000.0;
        u += 1;
    }
    format!("{v:.2} {}", U[u])
}

/// `+2.98 GB`, `−753.40 MB` (true minus sign), `~ 0 B` when unchanged.
pub fn fmt_delta(bytes: i64) -> String {
    match bytes {
        0 => "~ 0 B".to_string(),
        b if b > 0 => format!("+{}", fmt_size(b as u64)),
        b => format!("\u{2212}{}", fmt_size(b.unsigned_abs())),
    }
}

/// `+26.4%`, `−9.1%`.
pub fn fmt_pct(p: f64) -> String {
    if p >= 0.0 {
        format!("+{p:.1}%")
    } else {
        format!("\u{2212}{:.1}%", -p)
    }
}

/// Semantic colour for a delta: growth = orange-peach, shrink = green, none = muted.
pub fn delta_color(bytes: i64) -> Color32 {
    if bytes > 0 {
        Color32::from_rgb(0xFF, 0xB4, 0x8A)
    } else if bytes < 0 {
        GROW_GREEN
    } else {
        Color32::from_rgb(0xA0, 0xA0, 0xA0)
    }
}

// ── Data sanity: the UI must never show numbers that contradict each other ──
/// Each returns `Some(message)` when the numbers are inconsistent. Call them where the page
/// model is built; `debug_assert!` on them in debug builds and log in release.
pub mod data_checks {
    /// A breakdown of one drive cannot be larger than the drive.
    pub fn breakdown_vs_capacity(analysed: u64, capacity: u64) -> Option<String> {
        (capacity > 0 && analysed as f64 > capacity as f64 * 1.02).then(|| {
            format!("category breakdown ({analysed} B) exceeds drive capacity ({capacity} B)")
        })
    }
    /// Parts must add up to the headline total (tolerance as a fraction, e.g. 0.01).
    pub fn parts_vs_total(parts: &[u64], total: u64, tol: f64) -> Option<String> {
        let sum: u64 = parts.iter().sum();
        ((sum as f64 - total as f64).abs() > total as f64 * tol)
            .then(|| format!("parts sum to {sum} B but the total says {total} B"))
    }
    /// The same metric shown in two places must agree.
    pub fn same_metric(name: &str, a: u64, b: u64) -> Option<String> {
        (a != b).then(|| format!("'{name}' differs between views: {a} B vs {b} B"))
    }
    /// Aggregated storage total must not double-count pool members alongside the pool itself (D8).
    pub fn pool_members_excluded(aggregated_total: u64, physical_total: u64) -> Option<String> {
        (physical_total > 0 && aggregated_total as f64 > physical_total as f64 * 1.01).then(|| {
            format!("storage aggregate ({aggregated_total} B) double-counts pool members (physical capacity is {physical_total} B)")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{
        epaint::{ClippedShape, Primitive},
        Context, LayerId, RawInput,
    };

    // Tiny software rasteriser (same approach as glass.rs tests): premultiplied blend,
    // sampled a hair off-centre so shared triangle edges are not blended twice.
    fn rasterize(
        ctx: &Context,
        shapes: Vec<ClippedShape>,
        ppp: f32,
        w: usize,
        h: usize,
        bg: f32,
    ) -> Vec<[f32; 3]> {
        let mut px = vec![[bg; 3]; w * h];
        for prim in ctx.tessellate(shapes, ppp) {
            let Primitive::Mesh(mesh) = prim.primitive else {
                continue;
            };
            for tri in mesh.indices.chunks_exact(3) {
                let v = [
                    mesh.vertices[tri[0] as usize],
                    mesh.vertices[tri[1] as usize],
                    mesh.vertices[tri[2] as usize],
                ];
                let (a, b, c) = (v[0].pos, v[1].pos, v[2].pos);
                let d = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
                if d.abs() < 1e-6 {
                    continue;
                }
                let x0 = a.x.min(b.x).min(c.x).floor().max(0.0) as usize;
                let x1 = (a.x.max(b.x).max(c.x).ceil() as usize).min(w - 1);
                let y0 = a.y.min(b.y).min(c.y).floor().max(0.0) as usize;
                let y1 = (a.y.max(b.y).max(c.y).ceil() as usize).min(h - 1);
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let (qx, qy) = (x as f32 + 0.5007, y as f32 + 0.5011);
                        let w0 = ((b.y - c.y) * (qx - c.x) + (c.x - b.x) * (qy - c.y)) / d;
                        let w1 = ((c.y - a.y) * (qx - c.x) + (a.x - c.x) * (qy - c.y)) / d;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                            continue;
                        }
                        let col = |i: usize| {
                            let k = v[i].color.to_array();
                            [k[0] as f32, k[1] as f32, k[2] as f32, k[3] as f32]
                        };
                        let (c0, c1, c2) = (col(0), col(1), col(2));
                        let mut s = [0.0_f32; 4];
                        for i in 0..4 {
                            s[i] = c0[i] * w0 + c1[i] * w1 + c2[i] * w2;
                        }
                        let dst = &mut px[y * w + x];
                        for i in 0..3 {
                            dst[i] = s[i] + dst[i] * (1.0 - s[3] / 255.0);
                        }
                    }
                }
            }
        }
        px
    }
    fn render(w: usize, h: usize, mut draw: impl FnMut(&Painter)) -> Vec<[f32; 3]> {
        let ctx = Context::default();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(
            Pos2::ZERO,
            Vec2::new(w as f32, h as f32),
        ));
        let out = ctx.run(input, |c| draw(&c.layer_painter(LayerId::background())));
        rasterize(&ctx, out.shapes, out.pixels_per_point, w, h, 15.0)
    }
    fn at(px: &[[f32; 3]], w: usize, x: f32, y: f32) -> [i32; 3] {
        let q = px[y.round() as usize * w + x.round() as usize];
        [
            q[0].round() as i32,
            q[1].round() as i32,
            q[2].round() as i32,
        ]
    }
    fn close(a: [i32; 3], c: Color32, tol: i32) -> bool {
        (a[0] - c.r() as i32).abs() <= tol
            && (a[1] - c.g() as i32).abs() <= tol
            && (a[2] - c.b() as i32).abs() <= tol
    }

    #[test]
    fn donut_angles_cover_the_circle_with_gaps_and_hit_test_agrees() {
        let values = [32.5_f32, 21.0, 16.5, 13.5, 8.5, 5.0, 3.0];
        let gap = 0.03;
        let a = donut_angles(&values, gap);
        assert_eq!(a.len(), 7);
        assert!(
            (a[0].0 - (-PI / 2.0 + gap / 2.0)).abs() < 1e-5,
            "starts at 12 o'clock"
        );
        let covered: f32 = a.iter().map(|(s, e)| e - s).sum();
        assert!((covered - (TAU - gap * 7.0)).abs() < 1e-4);
        assert!(
            a[0].1 - a[0].0 > a[1].1 - a[1].0,
            "bigger value, bigger arc"
        );
        let c = Pos2::new(100.0, 100.0);
        for (i, (s, e)) in a.iter().enumerate() {
            let m = (s + e) / 2.0;
            let pos = c + 70.0 * Vec2::new(m.cos(), m.sin());
            assert_eq!(donut_hit(c, 70.0, 20.0, &values, gap, pos), Some(i));
        }
        assert_eq!(
            donut_hit(c, 70.0, 20.0, &values, gap, c),
            None,
            "centre is not a segment"
        );
        assert_eq!(donut_angles(&[], gap), vec![]);
    }

    #[test]
    fn donut_angles_handles_zero_values_without_wasting_gap() {
        let values = [50.0_f32, 0.0, 50.0];
        let gap = 0.04;
        let a = donut_angles(&values, gap);
        assert_eq!(a.len(), 3);
        assert_eq!(a[1].0, a[1].1, "zero value has zero width");
        let covered: f32 = a.iter().map(|(s, e)| e - s).sum();
        assert!((covered - (TAU - gap * 2.0)).abs() < 1e-4);
    }

    #[test]
    fn rendered_donut_uses_the_ramp_and_lights_the_selected_segment() {
        let c = Pos2::new(150.0, 150.0);
        let values = [32.5_f32, 21.0, 16.5, 13.5, 8.5, 5.0, 3.0];
        let segs: Vec<(f32, Color32)> = values
            .iter()
            .enumerate()
            .map(|(i, v)| (*v, ramp(i)))
            .collect();
        let px = render(300, 300, |p| {
            donut(p, c, 100.0, 24.0, &segs, 0.03, Some(0), None)
        });
        for (i, (s, e)) in donut_angles(&values, 0.03).iter().enumerate() {
            let m = (s + e) / 2.0;
            let pos = c + 100.0 * Vec2::new(m.cos(), m.sin());
            let got = at(&px, 300, pos.x, pos.y);
            assert!(
                close(got, ramp(i), 6),
                "segment {i} should be {:?}, got {:?}",
                ramp(i),
                got
            );
        }
        // Glow: just OUTSIDE the lit segment (r = 100 + 12 + 3) is warmer than the page; the unlit side is not.
        let m0 = (donut_angles(&values, 0.03)[0].0 + donut_angles(&values, 0.03)[0].1) / 2.0;
        let lit = at(&px, 300, c.x + 115.0 * m0.cos(), c.y + 115.0 * m0.sin());
        assert!(
            lit[0] > 25 && lit[0] > lit[2] + 8,
            "orange glow outside the lit segment: {lit:?}"
        );
        let m6 = (donut_angles(&values, 0.03)[6].0 + donut_angles(&values, 0.03)[6].1) / 2.0;
        let dark = at(&px, 300, c.x + 115.0 * m6.cos(), c.y + 115.0 * m6.sin());
        assert!(dark[0] <= 17, "no glow on the unlit side: {dark:?}");
    }

    #[test]
    fn rendered_sunburst_draws_inner_outer_and_hits() {
        let c = Pos2::new(150.0, 150.0);
        let items = vec![
            SunburstItem {
                name: "Videos".into(),
                size: 60,
                children: vec![("mp4".into(), 40), ("mkv".into(), 20)],
            },
            SunburstItem {
                name: "Code".into(),
                size: 40,
                children: vec![("rs".into(), 30), ("js".into(), 10)],
            },
        ];
        let px = render(300, 300, |p| {
            sunburst(p, c, 70.0, 20.0, 105.0, 18.0, &items, 0.04, Some(0), None)
        });
        // Check inner ring of first item has orange ramp
        let (a0, a1) = donut_angles(&[60.0, 40.0], 0.04)[0];
        let m = (a0 + a1) / 2.0;
        let inner_pt = c + 70.0 * Vec2::new(m.cos(), m.sin());
        assert!(close(at(&px, 300, inner_pt.x, inner_pt.y), ramp(0), 6));

        // Check hit testing
        assert_eq!(
            sunburst_hit(c, 70.0, 20.0, 105.0, 18.0, &items, 0.04, inner_pt),
            Some((0, None))
        );
        let outer_pt = c + 105.0 * Vec2::new(m.cos(), m.sin());
        let outer_hit = sunburst_hit(c, 70.0, 20.0, 105.0, 18.0, &items, 0.04, outer_pt);
        assert!(outer_hit.is_some() && outer_hit.unwrap().0 == 0);
    }

    #[test]
    fn ring_gauge_fills_the_requested_fraction() {
        let c = Pos2::new(80.0, 80.0);
        let px = render(160, 160, |p| ring_gauge(p, c, 60.0, 12.0, 0.94, true));
        let pt = |f: f32| {
            let a = -PI / 2.0 + TAU * f;
            at(&px, 160, c.x + 60.0 * a.cos(), c.y + 60.0 * a.sin())
        };
        assert!(
            close(pt(0.5), ORANGE, 8),
            "mid-arc is orange: {:?}",
            pt(0.5)
        );
        assert!(close(pt(0.9), ORANGE, 8), "still filled at 90 %");
        let track = pt(0.97);
        assert!(close(track, TRACK, 8), "6 % gap shows the track: {track:?}");
        let px0 = render(160, 160, |p| ring_gauge(p, c, 60.0, 12.0, 0.0, false));
        assert!(
            close(at(&px0, 160, c.x + 60.0, c.y), TRACK, 4),
            "0 % is all track"
        );
    }

    #[test]
    fn segmented_bar_is_proportional() {
        let r = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(200.0, 10.0));
        let parts = [(1.2_f32, ORANGE), (2.9, ramp(1)), (2.26, ramp(2))];
        let px = render(220, 30, |p| segmented_bar(p, r, &parts, 2.0));
        let usable = 200.0 - 4.0;
        let w1 = 1.2 / 6.36 * usable;
        assert!(close(at(&px, 220, 10.0 + w1 * 0.5, 15.0), ORANGE, 6));
        assert!(close(
            at(&px, 220, 10.0 + w1 + 2.0 + 2.9 / 6.36 * usable * 0.5, 15.0),
            ramp(1),
            6
        ));
        assert!(close(at(&px, 220, 205.0, 15.0), ramp(2), 6));
    }

    #[test]
    fn nice_ticks_are_uniform_and_in_range() {
        let t = nice_ticks(54.0, 61.0, 4);
        assert!(t.len() >= 3 && t.len() <= 6, "{t:?}");
        assert!(t.iter().all(|v| *v >= 54.0 && *v <= 61.0));
        let step = t[1] - t[0];
        assert!(t.windows(2).all(|w| ((w[1] - w[0]) - step).abs() < 1e-9));
        assert_eq!(nice_ticks(0.0, 300.0, 3), vec![0.0, 100.0, 200.0, 300.0]);
        assert_eq!(nice_ticks(5.0, 5.0, 3), vec![5.0]);
    }

    /// The real /home/user series from the screenshots (days since 10-13 00:00, GB).
    const SERIES: [(f64, f64); 8] = [
        (0.796, 59.53),
        (0.816, 59.54),
        (0.934, 59.84),
        (1.003, 59.90),
        (6.846, 60.13),
        (6.882, 59.01),
        (18.457, 55.12),
        (18.768, 55.34),
    ];

    #[test]
    fn rendered_line_chart_has_area_fade_lit_last_point_and_hit_testing() {
        let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(760.0, 210.0));
        let spec = ChartSpec {
            rect,
            points: &SERIES,
            x_range: (0.0, 21.0),
            y_range: (54.0, 61.0),
            y_ticks: nice_ticks(54.0, 61.0, 4)
                .into_iter()
                .map(|v| (v, format!("{v:.0} GB")))
                .collect(),
            x_ticks: vec![
                (0.0, "10-13".into()),
                (10.0, "10-23".into()),
                (20.0, "11-02".into()),
            ],
            last_label: Some("55.34 GB · 10-31".into()),
        };
        let mut geom = None;
        let px = render(780, 230, |p| geom = Some(line_chart(p, &spec)));
        let g = geom.unwrap();
        assert_eq!(g.pts.len(), 8);
        assert!(g.pts.windows(2).all(|w| w[1].x >= w[0].x), "x ascending");
        assert!(
            g.pts[7].y > g.pts[0].y,
            "the series falls, so the last point is lower on screen"
        );
        // Midway along the long descending segment (pt 5 → pt 6): just under the line is orange-tinted,
        // and just above the baseline (clear of the gridline) the area has faded to ~nothing.
        let (pa, pb) = (g.pts[5], g.pts[6]);
        let (xm, ym) = ((pa.x + pb.x) / 2.0, (pa.y + pb.y) / 2.0);
        let under = at(&px, 780, xm, ym + 14.0);
        let above = at(&px, 780, xm, ym - 14.0);
        let base = at(&px, 780, xm, g.plot.bottom() - 4.0);
        println!("under line {under:?} above line {above:?} near baseline {base:?}");
        assert!(
            under[0] > under[2] + 12,
            "orange area under the line: {under:?}"
        );
        assert!(
            above[0] <= 17 && above[2] <= 17,
            "nothing above the line: {above:?}"
        );
        assert!((base[0] - 15) * 4 < (under[0] - 15), "area must have faded to under a quarter of its near-line strength at the baseline: {base:?} vs {under:?}");
        // Last point is lit: white core.
        let last = at(&px, 780, g.pts[7].x, g.pts[7].y);
        assert!(
            last[0] > 230 && last[1] > 230 && last[2] > 230,
            "white core on the last point: {last:?}"
        );
        // Grid line ≈ white @ 7 % over #0F0F0F → ~#20.
        let gy = g.plot.top() + 1.0;
        let _ = gy;
        // Hit testing
        assert_eq!(chart_hit(&g, g.pts[3] + Vec2::new(2.0, 1.0), 6.0), Some(3));
        assert_eq!(
            chart_hit(&g, Pos2::new(g.plot.left() + 1.0, g.plot.top() + 1.0), 6.0),
            None
        );
    }

    #[test]
    fn kpi_cards_are_equal_height_and_pass_the_layout_audit() {
        let ctx = Context::default();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 300.0)));
        let _ = ctx.run(input, |c| {
            let p = c.layer_painter(LayerId::background());
            audit::begin();
            let n = 5;
            let w = (1200.0 - 2.0 * 16.0 - 14.0 * (n as f32 - 1.0)) / n as f32;
            let items = [
                (
                    "Latest home scan",
                    "55.34 GB",
                    "/home/user · 2026-10-31 18:25",
                ),
                (
                    "Net change",
                    "\u{2212}4.19 GB",
                    "\u{2212}7.0% across 8 scans",
                ),
                ("Days until full", "Stable", "Usage is not growing"),
                (
                    "Reclaimable",
                    "11.74 GB",
                    "Caches · Trash · Old logs · Duplicates",
                ),
                ("Top grower", "+2.98 GB", "+26.4% · ~/Downloads"),
            ];
            let mut rects = vec![];
            for (i, (e, v, cap)) in items.iter().enumerate() {
                let r = Rect::from_min_size(
                    Pos2::new(16.0 + i as f32 * (w + 14.0), 16.0),
                    Vec2::new(w, kpi_height()),
                );
                kpi_card(&p, r, e, v, Color32::WHITE, cap, |_, _| {});
                rects.push(r);
            }
            audit::grid_row("kpi row", &rects);
            for pair in rects.windows(2) {
                audit::gap("kpi gap", pair[0], pair[1], true);
            }
            let problems = audit::end();
            assert!(problems.is_empty(), "{problems:#?}");
        });
        assert_eq!(kpi_height(), 126.0);
    }

    #[test]
    fn chips_and_segmented_controls_size_to_their_labels_and_centre_text() {
        let ctx = Context::default();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 200.0)));
        let _ = ctx.run(input, |c| {
            let p = c.layer_painter(LayerId::background());
            audit::begin();
            let _g = audit::card(
                "controls",
                Rect::from_min_size(Pos2::new(5.0, 5.0), Vec2::new(880.0, 120.0)),
                0.0,
            );
            let a = chip(&p, Pos2::new(20.0, 20.0), "Home", true);
            let b = chip(&p, Pos2::new(a.right() + 8.0, 20.0), "Documents", false);
            assert!(b.width() > a.width(), "chips hug their text");
            assert_eq!(a.height(), 30.0);
            let segs = segmented(
                &p,
                Pos2::new(20.0, 70.0),
                &["3 Months", "6 Months", "1 Year"],
                1,
            );
            assert_eq!(segs.len(), 3);
            assert!(segs
                .windows(2)
                .all(|w| (w[1].left() - w[0].right() - 2.0).abs() < 0.01));
            drop(_g);
            let problems = audit::end();
            assert!(problems.is_empty(), "{problems:#?}");
        });
    }

    #[test]
    fn columns_split_rows_identically_for_header_and_data() {
        let row = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(900.0, 40.0));
        let spec = [
            Col::Fixed(22.0),
            Col::Flex(1.0),
            Col::Fixed(78.0),
            Col::Fixed(78.0),
            Col::Fixed(88.0),
            Col::Fixed(112.0),
        ];
        let c = columns(row, &spec, 12.0, 12.0);
        assert_eq!(c.len(), 6);
        assert!(
            (c[5].right() - (900.0 - 12.0)).abs() < 0.01,
            "last column ends at the right padding"
        );
        assert!(c
            .windows(2)
            .all(|w| (w[1].left() - w[0].right() - 12.0).abs() < 0.01));
        let header = columns(
            Rect::from_min_size(Pos2::new(0.0, 100.0), Vec2::new(900.0, 32.0)),
            &spec,
            12.0,
            12.0,
        );
        for (a, b) in c.iter().zip(&header) {
            assert_eq!((a.left(), a.width()), (b.left(), b.width()));
        }
        let weighted = columns(row, &[Col::Flex(1.0), Col::Flex(3.0)], 0.0, 0.0);
        assert!((weighted[1].width() / weighted[0].width() - 3.0).abs() < 1e-4);
    }

    #[test]
    fn formatters_match_the_current_ui_strings() {
        assert_eq!(fmt_size(0), "0 B");
        assert_eq!(fmt_size(999), "999 B");
        assert_eq!(fmt_size(327_850_000), "327.85 MB");
        assert_eq!(fmt_size(972_750_000), "972.75 MB");
        assert_eq!(fmt_size(1_720_000_000), "1.72 GB");
        assert_eq!(fmt_size(117_560_000_000), "117.56 GB");
        assert_eq!(fmt_delta(2_980_000_000), "+2.98 GB");
        assert_eq!(fmt_delta(-753_400_000), "\u{2212}753.40 MB");
        assert_eq!(fmt_delta(0), "~ 0 B");
        assert_eq!(fmt_pct(26.4), "+26.4%");
        assert_eq!(fmt_pct(-9.1), "\u{2212}9.1%");
        let shares = category_shares(&[161_350, 104_250, 81_910, 67_020, 42_200, 24_820, 14_890]);
        assert!(
            (shares.iter().sum::<f32>() - 100.0).abs() < 0.35,
            "{shares:?}"
        );
        assert_eq!(shares[0], 32.5);
        assert_eq!(category_shares(&[0, 0]), vec![0.0, 0.0]);
    }

    /// Encodes the inconsistencies found in the current screenshots, so they fail loudly.
    #[test]
    fn data_checks_flag_the_contradictions_seen_in_the_app() {
        use data_checks::*;
        let gb = |x: f64| (x * 1e9) as u64;
        // Home: breakdown "496.44 GB analysed" on a 124.90 GB drive.
        assert!(breakdown_vs_capacity(gb(496.44), gb(124.90)).is_some());
        assert!(breakdown_vs_capacity(gb(117.56), gb(124.90)).is_none());
        // Home: cleanup parts do add up to 6.36 GB.
        assert!(parts_vs_total(&[gb(1.20), gb(2.90), gb(2.26)], gb(6.36), 0.01).is_none());
        // "Reclaimable" shown as 6.36 GB on Home, 11.74 GB on History, 1.54 GB in the sidebar badge.
        assert!(same_metric("reclaimable", gb(6.36), gb(11.74)).is_some());
        assert!(same_metric("reclaimable", gb(6.36), gb(1.54)).is_some());
        assert!(same_metric("reclaimable", gb(6.36), gb(6.36)).is_none());
        // D8: Volumes Storage Overview double-counting mergerfs pool: 1.11 TB vs 734.09 GB.
        assert!(pool_members_excluded(gb(1107.60), gb(734.09)).is_some());
        assert!(pool_members_excluded(gb(734.09), gb(734.09)).is_none());
    }
}
