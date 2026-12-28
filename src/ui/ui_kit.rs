//! ui_kit.rs: shared drawing helpers for the liquid glass / aurora look.

use crate::theme::liquid_glass;
use crate::ui::kpi_card::Tone;
use egui::{epaint::Mesh, pos2, vec2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const BG: Color32 = liquid_glass::CANVAS;
pub const CARD_R: f32 = liquid_glass::R_CARD;

pub fn mixc(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0_f32, 1.0_f32);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Alpha-preserving lerp (premultiplied-safe via unmultiplied round trip).
pub fn mixc_a(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0_f32, 1.0_f32);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    let (a, b) = (a.to_srgba_unmultiplied(), b.to_srgba_unmultiplied());
    Color32::from_rgba_unmultiplied(l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2]), l(a[3], b[3]))
}

/// Smooth radial glow with soft alpha falloff.
pub fn radial_glow(p: &Painter, center: Pos2, radius: f32, color: Color32) {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    if a == 0 || radius <= 0.0 {
        return;
    }
    let steps = 6;
    for i in (1..=steps).rev() {
        let t = i as f32 / steps as f32;
        let cr = radius * t;
        let step_a = ((1.0 - t * 0.75).powi(2) * (a as f32) * 0.5).clamp(1.0, 255.0) as u8;
        p.circle_filled(center, cr, Color32::from_rgba_unmultiplied(r, g, b, step_a));
    }
}

/// Single-line text that truncates with "…".
pub fn txt(p: &Painter, pos: Pos2, s: &str, font: FontId, color: Color32, max_w: f32) {
    let mut job = egui::text::LayoutJob::single_section(
        s.to_owned(),
        egui::text::TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap.max_width = max_w.max(1.0_f32);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let g = p.layout_job(job);
    p.galley(pos, g, color);
}

pub fn arc(c: Pos2, r: f32, from: f32, to: f32, steps: usize, out: &mut Vec<Pos2>) {
    for i in 0..=steps {
        let a = from + (to - from) * (i as f32 / steps as f32);
        out.push(c + r * vec2(a.cos(), a.sin()));
    }
}

pub fn round_rect_pts(rect: Rect, r: f32) -> Vec<Pos2> {
    let r = r.min(rect.height() / 2.0_f32).min(rect.width() / 2.0_f32);
    let mut p = Vec::with_capacity(40);
    arc(
        pos2(rect.right() - r, rect.top() + r),
        r,
        -FRAC_PI_2,
        0.0_f32,
        8,
        &mut p,
    );
    arc(
        pos2(rect.right() - r, rect.bottom() - r),
        r,
        0.0_f32,
        FRAC_PI_2,
        8,
        &mut p,
    );
    arc(
        pos2(rect.left() + r, rect.bottom() - r),
        r,
        FRAC_PI_2,
        PI,
        8,
        &mut p,
    );
    arc(
        pos2(rect.left() + r, rect.top() + r),
        r,
        PI,
        1.5_f32 * PI,
        8,
        &mut p,
    );
    p
}

pub fn gradient_mesh(rect: Rect, pts: &[Pos2], c0: Color32, c1: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    let color_at = |p: Pos2| {
        let t = ((p.x - rect.min.x) / rect.width() + (p.y - rect.min.y) / rect.height()) * 0.5_f32;
        mixc_a(c0, c1, t / 0.9_f32)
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

/// Universal 5-layer liquid glass panel:
/// 1. Diffused ambient glow halo (when hovered or selected)
/// 2. Directional gradient mesh translucent surface
/// 3. Top aurora curved reflection sheen
/// 4. Fine illuminated perimeter line
/// 5. Specular 1px overhead refraction line
pub fn glass(
    p: &Painter,
    rect: Rect,
    tint: Color32,
    accent: Color32,
    hovered: bool,
    selected: bool,
) {
    let r = CARD_R
        .min(rect.height() * 0.5_f32)
        .min(rect.width() * 0.5_f32);

    // Layer 1: Ambient halo / diffused glow
    if selected || hovered {
        let halo_color = if selected {
            accent.gamma_multiply(0.045_f32)
        } else {
            Color32::from_rgba_unmultiplied(69, 185, 255, 10)
        };
        for k in (1..=4).rev() {
            let e = k as f32 * 2.2_f32;
            p.rect_filled(rect.expand(e), r + e, halo_color);
        }
    }

    // Layer 2: Translucent liquid glass gradient mesh body
    let pts = round_rect_pts(rect, r);
    let bottom = Color32::from_rgba_unmultiplied(8, 13, 27, 235);
    let top_surface = if selected {
        mixc_a(tint, accent, 0.22_f32)
    } else if hovered {
        mixc_a(tint, liquid_glass::glass_hover(), 0.40_f32)
    } else {
        tint
    };
    p.add(Shape::mesh(gradient_mesh(rect, &pts, top_surface, bottom)));

    // Layer 3: Top aurora sheen (curved reflection in upper ~26pt)
    let sheen_h = (rect.height() * 0.26_f32).min(26.0_f32).max(10.0_f32);
    let sheen_rect = Rect::from_min_size(rect.min, vec2(rect.width(), sheen_h));
    p.rect_filled(
        sheen_rect,
        r,
        Color32::from_rgba_unmultiplied(255, 255, 255, if hovered { 12 } else { 7 }),
    );

    // Layer 4: Crisp 1px illuminated perimeter border
    let (border, w) = if selected {
        (accent.gamma_multiply(0.95_f32), 1.5_f32)
    } else if hovered {
        (Color32::from_rgba_unmultiplied(69, 185, 255, 130), 1.0_f32)
    } else {
        (Color32::from_rgba_unmultiplied(83, 109, 155, 65), 1.0_f32)
    };
    p.add(Shape::closed_line(pts, Stroke::new(w, border)));

    // Layer 5: Top specular highlight line
    let spec_inset = r.min(14.0_f32);
    if rect.width() > spec_inset * 2.0_f32 {
        let spec_col = if selected {
            accent.gamma_multiply(0.85_f32)
        } else if hovered {
            Color32::from_rgba_unmultiplied(210, 235, 255, 140)
        } else {
            Color32::from_rgba_unmultiplied(185, 215, 250, 75)
        };
        p.hline(
            (rect.left() + spec_inset)..=(rect.right() - spec_inset),
            rect.top() + 1.0_f32,
            Stroke::new(1.0_f32, spec_col),
        );
    }
}

/// Atmospheric background painter fallback (backdrop is now drawn via `Backdrop::paint` on `LayerId::background()`).
pub fn paint_aurora_backdrop(_p: &Painter, _rect: Rect) {}

/// Gradient arc gauge: dark tail to bright head, glow underneath, white head dot.
pub fn ring(p: &Painter, c: Pos2, r: f32, w: f32, frac: f32, tone: Tone) {
    p.circle_stroke(c, r, Stroke::new(w, Color32::from_white_alpha(20))); // track
    let frac = frac.clamp(0.0_f32, 1.0_f32);
    if frac < 0.005_f32 {
        return;
    }
    let sweep = TAU * frac;
    let n = ((frac * 96.0_f32).ceil() as usize).max(6);
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = -FRAC_PI_2 + sweep * i as f32 / n as f32;
            c + r * vec2(a.cos(), a.sin())
        })
        .collect();
    // soft glow stroke along the arc (part of the ring, not a separate circle)
    p.add(Shape::line(
        pts.clone(),
        Stroke::new(w + 10.0_f32, tone.accent().gamma_multiply(0.10_f32)),
    ));
    // gradient arc: dark tail -> bright head, round joints
    let (c0, c1) = (mixc(tone.tint(), tone.accent(), 0.30_f32), tone.accent());
    for i in 0..=n {
        let col = mixc(c0, c1, i as f32 / n as f32);
        if i > 0 {
            p.line_segment([pts[i - 1], pts[i]], Stroke::new(w, col));
        }
        p.circle_filled(pts[i], w / 2.0_f32, col);
    }
    // small white head dot
    p.circle_filled(
        *pts.last().unwrap(),
        w * 0.22_f32,
        Color32::from_white_alpha(210),
    );
}

pub fn pill_w(p: &Painter, text: &str) -> f32 {
    p.layout_no_wrap(
        text.to_owned(),
        FontId::proportional(10.5_f32),
        Color32::WHITE,
    )
    .size()
    .x + 14.0_f32
}

/// Rounded pill; returns its width.
pub fn pill(p: &Painter, pos: Pos2, text: &str, color: Color32) -> f32 {
    let g = p.layout_no_wrap(text.to_owned(), FontId::proportional(10.5_f32), color);
    let w = g.size().x + 14.0_f32;
    let r = Rect::from_min_size(pos, vec2(w, 20.0_f32));
    p.rect_filled(r, 10.0_f32, color.gamma_multiply(0.18_f32));
    p.rect_stroke(
        r,
        10.0_f32,
        Stroke::new(1.0_f32, color.gamma_multiply(0.40_f32)),
    );
    p.galley(
        pos2(pos.x + 7.0_f32, pos.y + (20.0_f32 - g.size().y) / 2.0_f32),
        g,
        color,
    );
    w
}
