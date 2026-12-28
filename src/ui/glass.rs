//! Liquid-glass primitives for the DiskLENS About page (egui 0.30, no extra crates).
//! egui has no backdrop blur, so "glass" is built from layered translucent fills,
//! gradient meshes, a 1 px specular edge and gradient-mesh halos (never stacked rects).

use eframe::egui::{epaint::Mesh, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

// ── Palette sampled from the reference video ────────────────────────────────
pub const PAGE_BG: Color32 = Color32::from_rgb(0x0F, 0x0F, 0x0F);
pub const SURFACE: Color32 = Color32::from_rgb(0x16, 0x16, 0x16);
pub const IDLE: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x2B);
pub const ORANGE: Color32 = Color32::from_rgb(0xF8, 0x61, 0x02);
pub const ORANGE_HI: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x2A);
pub const PEACH: Color32 = Color32::from_rgb(0xFB, 0xC7, 0xA6);
/// Label colour on EVERY solid-orange button (incl. "New scan"). White matches the approved
/// preview but is only ~3.1:1 on #F86102; flip to `Color32::from_rgb(0x1A,0x0A,0x00)` (6.2:1)
/// here — and only here — if accessibility wins over fidelity.
pub const ORANGE_LABEL: Color32 = Color32::WHITE;
pub const ON_ORANGE: Color32 = ORANGE_LABEL;

// ── Material strengths. These are ABSOLUTE alphas; do not "tune by eye" per card. ──
pub const GLASS_TINT_A: f32 = 0.035; // card body: white tint over whatever is behind
pub const SHEEN_TOP_A: f32 = 0.05; // top highlight (fades to 0 within SHEEN_MAX_H)
pub const SHEEN_MAX_H: f32 = 40.0; // px cap, never proportional to card height
                                   // egui renders a 1 px hairline at ~70 % coverage, so these are compensated (CSS 0.07 / 0.11).
pub const BORDER_A: f32 = 0.09;
pub const BORDER_HOVER_A: f32 = 0.14;
pub const SPECULAR_A: f32 = 0.18;
pub const ROW_A: f32 = 0.035; // flat rows nested inside a card
pub const HEADER_ROW_A: f32 = 0.07; // table header row inside a card
pub const GLOW_TOP_RIGHT_A: f32 = 0.26;
pub const GLOW_BOTTOM_LEFT_A: f32 = 0.16;
pub const GLOW_CENTRE_A: f32 = 0.05;

// ── Colour helpers ───────────────────────────────────────────────────────────
/// Same colour at an absolute alpha in `0.0..=1.0`, composited like CSS `rgba()`.
///
/// ⚠️ NEVER use `Color32::from_rgba_unmultiplied` / `to_srgba_unmultiplied` round-trips for
/// translucent overlays: egui premultiplies those in *gamma space*, so "white @ 3.5 %"
/// becomes `(53,53,53,9)` and paints ~8× too bright (this was the bug behind the washed-out
/// grey bands, borders and rows). Build the premultiplied value directly, as below.
pub fn with_alpha(c: Color32, a: f32) -> Color32 {
    let a = a.clamp(0.0, 1.0);
    let k = |v: u8| (v as f32 * a).round() as u8;
    Color32::from_rgba_premultiplied(k(c.r()), k(c.g()), k(c.b()), (a * 255.0).round() as u8)
}

/// Linear blend `a → b`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}

// ── Gradient meshes ──────────────────────────────────────────────────────────
/// Four-corner gradient quad (no rounding).
pub fn gradient_quad(p: &Painter, r: Rect, tl: Color32, tr: Color32, bl: Color32, br: Color32) {
    if r.width() <= 0.0 || r.height() <= 0.0 {
        return;
    }
    let mut m = Mesh::default();
    m.colored_vertex(r.left_top(), tl);
    m.colored_vertex(r.right_top(), tr);
    m.colored_vertex(r.left_bottom(), bl);
    m.colored_vertex(r.right_bottom(), br);
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 3, 2);
    p.add(Shape::mesh(m));
}

pub fn gradient_v(p: &Painter, r: Rect, top: Color32, bottom: Color32) {
    gradient_quad(p, r, top, top, bottom, bottom);
}

pub fn gradient_h(p: &Painter, r: Rect, left: Color32, right: Color32) {
    gradient_quad(p, r, left, right, left, right);
}

/// Capsule with round caps and a horizontal gradient (active tab, progress, CTA edge).
pub fn gradient_pill(p: &Painter, r: Rect, c0: Color32, c1: Color32) {
    if r.width() <= 0.5 || r.height() <= 0.5 {
        return;
    }
    let rad = (r.height() * 0.5).min(r.width() * 0.5);
    if r.width() <= r.height() {
        p.rect_filled(r, rad, mix(c0, c1, 0.5));
        return;
    }
    p.circle_filled(Pos2::new(r.left() + rad, r.center().y), rad, c0);
    p.circle_filled(Pos2::new(r.right() - rad, r.center().y), rad, c1);
    gradient_h(
        p,
        Rect::from_min_max(
            Pos2::new(r.left() + rad, r.top()),
            Pos2::new(r.right() - rad, r.bottom()),
        ),
        c0,
        c1,
    );
}

/// Capsule with round caps and a vertical gradient (active tab capsule).
pub fn gradient_v_pill(p: &Painter, r: Rect, top: Color32, bottom: Color32) {
    if r.width() <= 0.5 || r.height() <= 0.5 {
        return;
    }
    let rad = (r.height() * 0.5).min(r.width() * 0.5);
    if r.width() <= r.height() {
        p.rect_filled(r, rad, mix(top, bottom, 0.5));
        return;
    }
    let h = r.height();
    let col_at = |y: f32| {
        let t = ((y - r.top()) / h).clamp(0.0, 1.0);
        mix(top, bottom, t)
    };

    let mut m = Mesh::default();
    #[inline]
    fn add_v(mesh: &mut Mesh, pos: Pos2, col: Color32) -> u32 {
        let idx = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos, col);
        idx
    }

    let center_left = Pos2::new(r.left() + rad, r.center().y);
    let center_right = Pos2::new(r.right() - rad, r.center().y);

    // Center rectangle (2 triangles)
    let idx_tl = add_v(&mut m, Pos2::new(center_left.x, r.top()), top);
    let idx_tr = add_v(&mut m, Pos2::new(center_right.x, r.top()), top);
    let idx_bl = add_v(&mut m, Pos2::new(center_left.x, r.bottom()), bottom);
    let idx_br = add_v(&mut m, Pos2::new(center_right.x, r.bottom()), bottom);
    m.add_triangle(idx_tl, idx_tr, idx_bl);
    m.add_triangle(idx_tr, idx_br, idx_bl);

    // Left semicircle fan
    let c_left_idx = add_v(&mut m, center_left, col_at(center_left.y));
    let n = 16;
    let mut prev_left_idx = idx_bl;
    for i in 1..=n {
        let angle = std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * (i as f32 / n as f32);
        let pt = Pos2::new(
            center_left.x + rad * angle.cos(),
            center_left.y + rad * angle.sin(),
        );
        let curr_idx = if i == n {
            idx_tl
        } else {
            add_v(&mut m, pt, col_at(pt.y))
        };
        m.add_triangle(c_left_idx, prev_left_idx, curr_idx);
        prev_left_idx = curr_idx;
    }

    // Right semicircle fan
    let c_right_idx = add_v(&mut m, center_right, col_at(center_right.y));
    let mut prev_right_idx = idx_tr;
    for i in 1..=n {
        let angle = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * (i as f32 / n as f32);
        let pt = Pos2::new(
            center_right.x + rad * angle.cos(),
            center_right.y + rad * angle.sin(),
        );
        let curr_idx = if i == n {
            idx_br
        } else {
            add_v(&mut m, pt, col_at(pt.y))
        };
        m.add_triangle(c_right_idx, prev_right_idx, curr_idx);
        prev_right_idx = curr_idx;
    }

    p.add(Shape::mesh(m));
}

/// Soft radial light (triangle fan: opaque centre → transparent rim).
/// Used for the ambient orange blobs behind the glass and for glows.
pub fn radial_glow(p: &Painter, center: Pos2, radius: f32, color: Color32) {
    const N: usize = 40;
    let mut m = Mesh::default();
    m.colored_vertex(center, color);
    let edge = with_alpha(color, 0.0);
    for k in 0..N {
        let a = k as f32 / N as f32 * std::f32::consts::TAU;
        m.colored_vertex(center + radius * Vec2::new(a.cos(), a.sin()), edge);
    }
    for k in 0..N {
        m.add_triangle(0, 1 + k as u32, 1 + ((k + 1) % N) as u32);
    }
    p.add(Shape::mesh(m));
}

/// The glowing white dot with an orange halo (the "one lit thing" marker).
pub fn glow_dot(p: &Painter, c: Pos2, r: f32) {
    p.circle_filled(c, r + 9.0, with_alpha(ORANGE, 0.10));
    p.circle_filled(c, r + 6.0, with_alpha(ORANGE, 0.18));
    p.circle_filled(c, r + 3.0, with_alpha(ORANGE, 0.45));
    p.circle_filled(c, r, Color32::WHITE);
}

// ── Soft shadows / glows (OUTSIDE the card only) ────────────────────────────
/// One gradient-mesh halo hugging `rect`: alpha `alpha` at the card edge easing to 0 at
/// `spread` px. It is a single triangle strip, so it is perfectly smooth (stacked rects or
/// stroked rings band and double up at the edges) and never covers the card body.
pub fn soft_halo(
    p: &Painter,
    rect: Rect,
    radius: f32,
    color: Color32,
    spread: f32,
    dy: f32,
    alpha: f32,
) {
    let rect = rect.translate(Vec2::new(0.0, dy));
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    const SEG: usize = 16;
    let q = std::f32::consts::FRAC_PI_2;
    // Corner centres with the start angle of each 90° arc: top-right, bottom-right, bottom-left, top-left.
    let corners = [
        (Pos2::new(rect.right() - r, rect.top() + r), -q),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0),
        (Pos2::new(rect.left() + r, rect.bottom() - r), q),
        (Pos2::new(rect.left() + r, rect.top() + r), 2.0 * q),
    ];
    let mut pts: Vec<(Pos2, Vec2)> = Vec::with_capacity(4 * (SEG + 1));
    for (c, a0) in corners {
        for k in 0..=SEG {
            let a = a0 + q * k as f32 / SEG as f32;
            pts.push((c, Vec2::new(a.cos(), a.sin())));
        }
    }
    let n = pts.len();
    let stops = [
        (0.0_f32, alpha),
        (0.28, alpha * 0.60),
        (0.65, alpha * 0.20),
        (1.0, 0.0),
    ];
    let mut m = Mesh::default();
    for (f, a) in stops {
        for (c, d) in &pts {
            m.colored_vertex(*c + *d * (r + spread * f), with_alpha(color, a));
        }
    }
    for s in 0..stops.len() - 1 {
        for i in 0..n {
            let j = (i + 1) % n;
            let (a, b) = ((s * n + i) as u32, (s * n + j) as u32);
            let (c, d) = (((s + 1) * n + i) as u32, ((s + 1) * n + j) as u32);
            m.add_triangle(a, b, c);
            m.add_triangle(b, d, c);
        }
    }
    // Expand clip rect so scroll area clipping does not chop off the rounded glow along top or sides
    let unclipped = p.with_clip_rect(
        p.clip_rect()
            .expand2(Vec2::new(spread + 10.0, spread + 30.0)),
    );
    unclipped.add(Shape::mesh(m));
}

/// Ambient light painted ONCE per page, first, with smooth organic falloff.
/// Unclipped to prevent harsh 90° scissor-cut rectangle boundaries against the dark canvas.
pub fn ambient_backdrop(p: &Painter, page: Rect) {
    let center_top_right = Pos2::new(page.right() - page.width() * 0.15, page.top() + 80.0);
    radial_glow(
        p,
        center_top_right,
        620.0,
        with_alpha(ORANGE, GLOW_TOP_RIGHT_A),
    );
    radial_glow(
        p,
        Pos2::new(page.left() + page.width() * 0.05, page.bottom() - 40.0),
        500.0,
        with_alpha(ORANGE, GLOW_BOTTOM_LEFT_A),
    );
    radial_glow(p, page.center(), 350.0, with_alpha(PEACH, GLOW_CENTRE_A));
}

// ── Liquid-glass card ────────────────────────────────────────────────────────
/// Paints one glass card into `rect`.
/// * `lit`   – orange rim + soft orange glow (at most ONE card per view).
/// * `hover` – 0..=1 hover amount (from `ctx.animate_bool_with_time`).
///
/// Expected pixels over a neutral #0F0F0F backdrop: body ≈ #171717, top sheen ≤ #232323,
/// hairline pixel ≈ #242424–#2C2C2C, specular line ≈ #484848. If you measure ~#5B at the top you are
/// painting a layer twice or using premultiplied colours incorrectly.
pub fn glass_card(p: &Painter, rect: Rect, radius: f32, lit: bool, hover: f32) {
    // 1. Outside-only falloff: neutral drop shadow, or orange glow for the lit card.
    if lit {
        soft_halo(p, rect, radius, ORANGE, 25.0, 0.0, 0.20);
    } else {
        soft_halo(p, rect, radius, Color32::BLACK, 26.0, 3.0, 0.22);
    }
    // 2. Body: a faint white tint, so whatever is painted behind (the glow) shows through.
    p.rect_filled(rect, radius, with_alpha(Color32::WHITE, GLASS_TINT_A));
    // 3. Top sheen: capped height, two-stage ease so there is no visible lower edge.
    let inset = radius * 0.75;
    let h = (rect.height() * 0.45).min(SHEEN_MAX_H);
    let top = rect.top() + 1.0;
    let (l, r) = (rect.left() + inset, rect.right() - inset);
    let a0 = SHEEN_TOP_A + 0.015 * hover;
    let w = |a: f32| with_alpha(Color32::WHITE, a);
    gradient_v(
        p,
        Rect::from_min_max(Pos2::new(l, top), Pos2::new(r, top + h * 0.4)),
        w(a0),
        w(a0 * 0.55),
    );
    gradient_v(
        p,
        Rect::from_min_max(Pos2::new(l, top + h * 0.4), Pos2::new(r, top + h)),
        w(a0 * 0.55),
        w(0.0),
    );
    // 4. Hairline border.
    let border = if lit {
        with_alpha(ORANGE, 0.75)
    } else {
        with_alpha(
            Color32::WHITE,
            BORDER_A + (BORDER_HOVER_A - BORDER_A) * hover,
        )
    };
    // Inset by half a pixel so the 1 px line sits INSIDE the card (egui centres strokes on the
    // edge, which would put it on the dark outside and under-render it).
    p.rect_stroke(rect.shrink(0.5), radius - 0.5, Stroke::new(1.0_f32, border));
    // 5. Specular top edge: 1 px, fades out towards both corners.
    let y = rect.top() + 1.0;
    let (x0, x1) = (rect.left() + radius * 0.5, rect.right() - radius * 0.5);
    let mid = (x0 + x1) * 0.5;
    gradient_h(
        p,
        Rect::from_min_max(Pos2::new(x0, y), Pos2::new(mid, y + 1.0)),
        w(0.0),
        w(SPECULAR_A),
    );
    gradient_h(
        p,
        Rect::from_min_max(Pos2::new(mid, y), Pos2::new(x1, y + 1.0)),
        w(SPECULAR_A),
        w(0.0),
    );
    // 6. Inner bottom shade for thickness.
    p.hline(
        x0..=x1,
        rect.bottom() - 2.0,
        Stroke::new(1.0_f32, with_alpha(Color32::BLACK, 0.30)),
    );
}

/// Flat row nested inside a card (list rows, table rows). `header` = table header row.
pub fn flat_row(p: &Painter, rect: Rect, header: bool, hover: f32) {
    let a = if header {
        HEADER_ROW_A
    } else {
        ROW_A + 0.03 * hover
    };
    p.rect_filled(rect, 12.0, with_alpha(Color32::WHITE, a));
}

/// Solid orange button (primary CTA, "New scan", "Open issue form", …).
/// Draw the label with `ORANGE_LABEL`, 13–14 px, semibold, on EVERY such button.
pub fn solid_orange_button(p: &Painter, rect: Rect, radius: f32, hover: f32) {
    soft_halo(p, rect, radius, ORANGE, 16.0, 3.0, 0.20 + 0.10 * hover);
    p.rect_filled(rect, radius, mix(ORANGE, ORANGE_HI, 0.35 + 0.4 * hover));
    let inset = radius * 0.75;
    gradient_v(
        p,
        Rect::from_min_max(
            Pos2::new(rect.left() + inset, rect.top() + 1.0),
            Pos2::new(rect.right() - inset, rect.top() + rect.height() * 0.5),
        ),
        with_alpha(Color32::WHITE, 0.22),
        with_alpha(Color32::WHITE, 0.0),
    );
    p.rect_stroke(rect, radius, Stroke::new(1.0_f32, with_alpha(PEACH, 0.6)));
}

// ── Layout constants + guard ────────────────────────────────────────────────
/// The ONLY spacing values: card-to-card gap (every direction, every tab), card padding.
pub const GAP: f32 = 14.0;
pub const CARD_PAD_X: f32 = 18.0;
pub const CARD_PAD_Y: f32 = 16.0;
pub const CARD_RADIUS: f32 = 18.0;

/// Natural card height from MEASURED content (sum of laid-out galley/row heights),
/// never from a constant.
pub fn card_height(content_h: f32) -> f32 {
    CARD_PAD_Y + content_h + CARD_PAD_Y
}

/// Call after laying out a card's last row. Fails loudly in debug builds if content
/// would touch or cross the card's bottom edge (the Privacy/Security/Version bugs).
pub fn assert_content_fits(content_bottom: f32, card: Rect) {
    debug_assert!(
        content_bottom <= card.bottom() - CARD_PAD_Y + 0.5,
        "card content overflows: content bottom {content_bottom:.1} > allowed {:.1}",
        card.bottom() - CARD_PAD_Y
    );
}

// ── Layout helpers for the bento grid ───────────────────────────────────────
/// Splits `rect` into `cols` equal columns separated by `gap`.
pub fn split_cols(rect: Rect, cols: usize, gap: f32) -> Vec<Rect> {
    let cols = cols.max(1);
    let w = (rect.width() - gap * (cols as f32 - 1.0)) / cols as f32;
    (0..cols)
        .map(|i| {
            Rect::from_min_size(
                Pos2::new(rect.left() + i as f32 * (w + gap), rect.top()),
                Vec2::new(w, rect.height()),
            )
        })
        .collect()
}

/// Height every card in a row must take so the row's bottoms align.
pub fn row_height(natural_heights: &[f32]) -> f32 {
    natural_heights.iter().cloned().fold(0.0_f32, f32::max)
}

/// Extra height the LAST card of the shorter column must absorb so two columns end together.
pub fn column_fill(col_a_natural: f32, col_b_natural: f32) -> (f32, f32) {
    let h = col_a_natural.max(col_b_natural);
    (h - col_a_natural, h - col_b_natural)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{CentralPanel, Context, RawInput};

    #[test]
    fn paints_all_primitives_without_panicking_and_adds_shapes() {
        let ctx = Context::default();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)));
        let out = ctx.run(input, |c| {
            CentralPanel::default().show(c, |ui| {
                let p = ui.painter().clone();
                let r = Rect::from_min_size(Pos2::new(40.0, 40.0), Vec2::new(300.0, 160.0));
                radial_glow(&p, Pos2::new(600.0, 80.0), 260.0, with_alpha(ORANGE, 0.26));
                ambient_backdrop(&p, ui.max_rect());
                glass_card(&p, r, 18.0, false, 0.0);
                glass_card(&p, r.translate(Vec2::new(320.0, 0.0)), 18.0, true, 1.0);
                flat_row(
                    &p,
                    Rect::from_min_size(Pos2::new(60.0, 100.0), Vec2::new(240.0, 34.0)),
                    false,
                    0.0,
                );
                flat_row(
                    &p,
                    Rect::from_min_size(Pos2::new(60.0, 140.0), Vec2::new(240.0, 34.0)),
                    true,
                    0.0,
                );
                solid_orange_button(
                    &p,
                    Rect::from_min_size(Pos2::new(60.0, 400.0), Vec2::new(150.0, 34.0)),
                    11.0,
                    0.0,
                );
                gradient_pill(
                    &p,
                    Rect::from_min_size(Pos2::new(40.0, 260.0), Vec2::new(200.0, 10.0)),
                    ORANGE,
                    PEACH,
                );
                gradient_v(
                    &p,
                    Rect::from_min_size(Pos2::new(300.0, 260.0), Vec2::new(40.0, 120.0)),
                    ORANGE,
                    with_alpha(ORANGE, 0.0),
                );
                glow_dot(&p, Pos2::new(500.0, 300.0), 4.0);
            });
        });
        assert!(
            out.shapes.len() >= 25,
            "layers expected, got {}",
            out.shapes.len()
        );
    }

    // ── Tiny software rasteriser so the pixel targets in the fix brief are *measured* ──
    use eframe::egui::{
        epaint::{ClippedShape, Primitive},
        LayerId,
    };

    /// Renders `shapes` (untextured geometry only) over a flat background; egui blends
    /// premultiplied colours in gamma space, which is what we do here.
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
                        // Sample a hair off-centre so pixels never sit exactly on a shared triangle edge
                        // (a GPU's top-left fill rule does this job; without it edges blend twice).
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

    fn render(mut draw: impl FnMut(&Painter)) -> Vec<[f32; 3]> {
        let ctx = Context::default();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)));
        let out = ctx.run(input, |c| draw(&c.layer_painter(LayerId::background())));
        rasterize(&ctx, out.shapes, out.pixels_per_point, 800, 600, 15.0)
    }
    fn at(px: &[[f32; 3]], x: usize, y: usize) -> [u8; 3] {
        let p = px[y * 800 + x];
        [p[0].round() as u8, p[1].round() as u8, p[2].round() as u8]
    }

    #[test]
    fn rendered_glass_card_hits_the_pixel_targets() {
        let card = Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(300.0, 160.0));
        let px = render(|p| glass_card(p, card, 18.0, false, 0.0));
        let g = |x, y| at(&px, x, y)[0] as i32;
        println!("neutral card, column x=250: y100={:#04x} y101={:#04x} y102={:#04x} y105={:#04x} y115={:#04x} y125={:#04x} y142={:#04x} y180={:#04x} y256={:#04x} y258={:#04x}",
            g(250,100), g(250,101), g(250,102), g(250,105), g(250,115), g(250,125), g(250,142), g(250,180), g(250,256), g(250,258));
        println!("edges: left x98..102 @y180 = {:?}; shadow y262/266/275/290 = {:#04x} {:#04x} {:#04x} {:#04x}",
            (98..=102).map(|x| g(x,180)).collect::<Vec<_>>(), g(250,262), g(250,266), g(250,275), g(250,290));
        assert!(
            (g(250, 180) - 0x17).abs() <= 3,
            "body must be ~#171717, got {:#04x}",
            g(250, 180)
        );
        assert!(
            g(250, 105) <= 0x26 && g(250, 105) >= 0x1c,
            "top sheen must stay <= ~#232323, got {:#04x}",
            g(250, 105)
        );
        assert!(
            (g(250, 142) - 0x17).abs() <= 3,
            "sheen must be gone after 40px"
        );
        let border = (98..=102).map(|x| g(x, 180)).max().unwrap();
        assert!(
            (0x22..=0x32).contains(&border),
            "hairline must be ~#282828, got {:#04x}",
            border
        );
        assert!(
            g(250, 266) < 15 && g(250, 266) >= 8,
            "soft shadow just below the card"
        );
        assert_eq!(g(250, 300), 15, "no shadow beyond the spread");
    }

    #[test]
    fn rendered_lit_card_and_glow_are_not_overpowering() {
        let card = Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(300.0, 160.0));
        let px = render(|p| glass_card(p, card, 18.0, true, 0.0));
        let row: Vec<[u8; 3]> = (70..=104).step_by(3).map(|x| at(&px, x, 180)).collect();
        println!("lit card, row y=180, x=70..104 step 3: {:?}", row);
        // Rim pixel (x=100): orange @55% over the tint, i.e. strong but 1px thick.
        let rim = (98..=101).map(|x| at(&px, x, 180)[0]).max().unwrap();
        // 14px outside the edge the glow must be faint (<= ~#30), not a solid band.
        let outer = at(&px, 86, 180)[0];
        assert!(rim > 0x70 && rim < 0xB0, "rim red channel {:#04x}", rim);
        assert!(
            outer <= 0x30,
            "glow 14px out must be faint, got {:#04x}",
            outer
        );
        let far = at(&px, 60, 180)[0];
        assert_eq!(far, 15, "no glow beyond the 36px spread");

        let px = render(|p| {
            ambient_backdrop(p, Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)))
        });
        let tr = at(&px, 704, 2);
        let bl = at(&px, 32, 596);
        println!(
            "ambient: top-right {:02x?}  bottom-left {:02x?}  centre {:02x?}",
            tr,
            bl,
            at(&px, 400, 300)
        );
        assert!(
            (tr[0] as i32 - 0x4c).abs() <= 10,
            "top-right glow ~#4c240c, got {:02x?}",
            tr
        );
        assert!(
            (bl[0] as i32 - 0x34).abs() <= 10,
            "bottom-left glow ~#341c0d, got {:02x?}",
            bl
        );
    }

    #[test]
    fn content_guard_and_heights() {
        let card = Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, card_height(100.0)));
        assert_eq!(card.height(), 132.0);
        assert_content_fits(card.bottom() - CARD_PAD_Y, card); // exactly fits: ok
    }

    #[test]
    #[should_panic(expected = "card content overflows")]
    fn content_guard_catches_overflow() {
        let card = Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 100.0));
        assert_content_fits(card.bottom() - 4.0, card); // touching the bottom edge
    }

    #[test]
    fn grid_helpers() {
        let cols = split_cols(
            Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 100.0)),
            3,
            14.0,
        );
        assert_eq!(cols.len(), 3);
        assert!((cols[0].width() - 324.0).abs() < 0.01);
        assert!((cols[2].right() - 1000.0).abs() < 0.01);
        assert_eq!(row_height(&[120.0, 180.0, 90.0]), 180.0);
        assert_eq!(column_fill(700.0, 760.0), (60.0, 0.0));
        assert!(mix(ORANGE, PEACH, 0.0) == ORANGE);
        // Column rule: the shorter column grows, nobody shrinks.
        let (a, b) = column_fill(700.0, 600.0);
        assert_eq!((a, b), (0.0, 100.0));
    }

    #[test]
    fn material_alphas_match_the_spec() {
        // Over #0F0F0F: body tint ≈ #171717, border ≈ #282828 (not #555555).
        let over = |a: f32| (15.0 + 240.0 * a).round() as u8;
        let comb = |x: f32, y: f32| 1.0 - (1.0 - x) * (1.0 - y);
        assert_eq!(over(GLASS_TINT_A), 0x17);
        assert!(over(comb(GLASS_TINT_A, SHEEN_TOP_A)) <= 0x24);
    }
}
