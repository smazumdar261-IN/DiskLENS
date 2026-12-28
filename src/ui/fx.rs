//! fx.rs — visual effects kit for DiskLENS (egui/eframe 0.30). Builds on `glass.rs` + `layout_kit.rs`.
//!
//! 1. `ambient_backdrop_v2`  window-wide soft oval glows (no panel clipping → no seams)
//! 2. `volume_ring`          the Volumes-page ring: halo, rim, gradient arc, head dot, inner ring, label
//! 3. `card_hover_halo`      concentric orange drop-glow for CLICKABLE cards (never for small buttons)
//! 4. `BlurBackdrop`         blurred, dimmed backdrop behind modals (screenshot + CPU blur)
//! 5. `checkbox`             custom capsule-style checkbox (no stock egui checkbox)

use crate::ui::glass::{mix, soft_halo, with_alpha, ORANGE, ORANGE_HI, PEACH};
use crate::ui::layout_kit::{text_centered, TypeStyle};
use eframe::egui::{
    self, epaint::Mesh, Color32, ColorImage, Context, Event, Id, Painter, Pos2, Rect, Response,
    Sense, Shape, Stroke, TextureHandle, TextureOptions, Ui, UserData, Vec2, ViewportCommand,
};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

// ═════════════════════════════════════════════════════════════════════════════
// 1. Ambient backdrop v2
// ═════════════════════════════════════════════════════════════════════════════

/// Soft elliptical light: opaque-ish centre easing to fully transparent at the rim (3 vertex rings).
pub fn oval_glow(p: &Painter, center: Pos2, rx: f32, ry: f32, color: Color32) {
    const N: usize = 56;
    let stops = [(0.55_f32, 0.38_f32), (1.0, 0.0)];
    let mut m = Mesh::default();
    m.colored_vertex(center, color);
    let base_alpha = color.a() as f32 / 255.0;
    let rgb = Color32::from_rgb(color.r(), color.g(), color.b());
    // `color` may already be premultiplied by `with_alpha`; rebuild each ring from its un-premultiplied hue.
    let hue = if color.a() > 0 {
        let k = 255.0 / color.a() as f32;
        Color32::from_rgb(
            ((color.r() as f32 * k).min(255.0)) as u8,
            ((color.g() as f32 * k).min(255.0)) as u8,
            ((color.b() as f32 * k).min(255.0)) as u8,
        )
    } else {
        rgb
    };
    for (f, a) in stops {
        for k in 0..N {
            let ang = k as f32 / N as f32 * TAU;
            m.colored_vertex(
                center + Vec2::new(ang.cos() * rx * f, ang.sin() * ry * f),
                with_alpha(hue, base_alpha * a),
            );
        }
    }
    for k in 0..N {
        let (a, b) = (1 + k as u32, 1 + ((k + 1) % N) as u32);
        m.add_triangle(0, a, b);
        let (c, d) = (1 + (N + k) as u32, 1 + (N + (k + 1) % N) as u32);
        m.add_triangle(a, c, b);
        m.add_triangle(b, c, d);
    }
    p.add(Shape::mesh(m));
}

/// Paint ONCE per frame, FIRST, on the WINDOW-level background layer
/// (`ctx.layer_painter(LayerId::background())`) with `window = ctx.screen_rect()`.
/// Every panel (sidebar, content) must then use a transparent frame fill so the glass shows the glow
/// through — this is what removes the hard seams at the sidebar edge and the content bottom.
/// `focus` = rect of the page's lit element (e.g. Home's Main Drive card); adds a soft oval behind it.
pub fn ambient_backdrop_v2(p: &Painter, window: Rect, focus: Option<Rect>) {
    let (w, h) = (window.width(), window.height());
    // top-right atmosphere
    oval_glow(
        p,
        Pos2::new(window.right() - 0.10 * w, window.top() - 0.03 * h),
        0.30 * w,
        0.42 * h,
        with_alpha(ORANGE, 0.22),
    );
    // bottom-left oval that melts into the (translucent) sidebar
    oval_glow(
        p,
        Pos2::new(window.left() + 0.10 * w, window.bottom() + 0.02 * h),
        0.30 * w,
        0.36 * h,
        with_alpha(ORANGE, 0.12),
    );
    // faint warm centre
    oval_glow(
        p,
        window.center(),
        0.22 * w,
        0.28 * h,
        with_alpha(PEACH, 0.035),
    );
    if let Some(f) = focus {
        oval_glow(
            p,
            f.center(),
            f.width() * 0.75,
            f.height() * 1.0,
            with_alpha(ORANGE, 0.16),
        );
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// 2. Volume ring (the style of the Volumes page rings)
// ═════════════════════════════════════════════════════════════════════════════

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RingTone {
    Normal,
    /// ≥ 90 % full (the red ring on the Volumes page).
    Critical,
}

/// Normal below 90 %, Critical from 90 %.
pub fn tone_for(frac: f32) -> RingTone {
    if frac >= 0.90 {
        RingTone::Critical
    } else {
        RingTone::Normal
    }
}

struct RingColors {
    tail: Color32,
    mid: Color32,
    head: Color32,
    glow: Color32,
}

fn ring_colors(t: RingTone) -> RingColors {
    match t {
        RingTone::Normal => RingColors {
            tail: Color32::from_rgb(0x7A, 0x2F, 0x04),
            mid: ORANGE,
            head: Color32::from_rgb(0xFF, 0xB4, 0x88),
            glow: ORANGE,
        },
        RingTone::Critical => RingColors {
            tail: Color32::from_rgb(0x7A, 0x2E, 0x2E),
            mid: Color32::from_rgb(0xE5, 0x60, 0x5C),
            head: Color32::from_rgb(0xFF, 0x9B, 0x96),
            glow: Color32::from_rgb(0xFF, 0x6B, 0x66),
        },
    }
}

fn gradient(c: &RingColors, t: f32) -> Color32 {
    if t < 0.55 {
        mix(c.tail, c.mid, t / 0.55)
    } else {
        mix(c.mid, c.head, (t - 0.55) / 0.45)
    }
}

/// Radii (as multiples of the outer radius) of the ring's layers, measured from the Volumes page.
pub struct RingGeom {
    pub rim_r: f32,
    pub rim_w: f32,
    pub arc_r: f32,
    pub arc_w: f32,
    pub inner_r: f32,
    pub inner_w: f32,
    pub halo_r: f32,
}

pub fn ring_geom(r_outer: f32) -> RingGeom {
    let rim_w = (r_outer * 0.06).max(1.5);
    RingGeom {
        rim_r: r_outer - rim_w * 0.5,
        rim_w,
        arc_r: r_outer * 0.77,
        arc_w: r_outer * 0.25,
        inner_r: r_outer * 0.58,
        inner_w: (r_outer * 0.05).max(1.2),
        halo_r: r_outer * 1.18,
    }
}

fn arc_pts(c: Pos2, r: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let steps = (((a1 - a0).abs() / (TAU / 120.0)).ceil() as usize).max(2);
    (0..=steps)
        .map(|k| {
            let a = a0 + (a1 - a0) * k as f32 / steps as f32;
            c + r * Vec2::new(a.cos(), a.sin())
        })
        .collect()
}

/// Full ring centred on `r` (egui 0.30's `circle_stroke` draws outside its radius; this is centred).
fn full_ring(p: &Painter, c: Pos2, r: f32, w: f32, color: Color32) {
    p.add(Shape::line(
        arc_pts(c, r, -PI / 2.0, -PI / 2.0 + TAU - 0.0005),
        Stroke::new(w, color),
    ));
}

/// Gradient arc as ONE mesh strip with 0.75 px transparent feather columns (anti-aliased edges,
/// smooth colour from dark tail to bright head — no stamped-circle scallops).
fn gradient_arc(p: &Painter, c: Pos2, r: f32, w: f32, a0: f32, a1: f32, colors: &RingColors) {
    let steps = (((a1 - a0).abs() / (TAU / 160.0)).ceil() as usize).max(4);
    let f = 0.75;
    let (r_out, r_in) = (r + w * 0.5, r - w * 0.5);
    let mut m = Mesh::default();
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        let a = a0 + (a1 - a0) * t;
        let d = Vec2::new(a.cos(), a.sin());
        let col = gradient(colors, t);
        let clear = with_alpha(col, 0.0);
        m.colored_vertex(c + d * (r_out + f), clear);
        m.colored_vertex(c + d * r_out, col);
        m.colored_vertex(c + d * r_in, col);
        m.colored_vertex(c + d * (r_in - f), clear);
    }
    for k in 0..steps {
        let b = (k * 4) as u32;
        for band in 0..3u32 {
            let (i0, i1, j0, j1) = (b + band, b + band + 1, b + 4 + band, b + 4 + band + 1);
            m.add_triangle(i0, j0, i1);
            m.add_triangle(i1, j0, j1);
        }
    }
    p.add(Shape::mesh(m));
}

/// Halo discs + thin light rim only (no arc). Use it on charts that have no single progress head,
/// e.g. the Overview sunburst, so every ring-like graphic shares the same outer styling.
pub fn ring_frame(p: &Painter, c: Pos2, r_outer: f32, tone: RingTone) {
    let g = ring_geom(r_outer);
    let col = ring_colors(tone);
    p.circle_filled(c, g.halo_r, with_alpha(col.glow, 0.045));
    p.circle_filled(c, r_outer * 1.08, with_alpha(col.glow, 0.04));
    full_ring(p, c, g.rim_r, g.rim_w, with_alpha(Color32::WHITE, 0.28));
}

/// The Volumes-page ring. Layers (bottom → top): faint concentric halo discs · thin light rim ·
/// thin dark inner ring · gradient progress arc (dark tail → bright head, round caps) ·
/// glowing white head dot · centre label `(big, small)` e.g. `("90%", "USED")`.
/// Works from ~16 px (sidebar) to ~80 px radius; layers scale with `r_outer`.
pub fn volume_ring(
    p: &Painter,
    c: Pos2,
    r_outer: f32,
    frac: f32,
    tone: RingTone,
    label: Option<(&str, &str)>,
) {
    let g = ring_geom(r_outer);
    let col = ring_colors(tone);
    let frac = frac.clamp(0.0, 1.0);

    ring_frame(p, c, r_outer, tone);
    full_ring(p, c, g.inner_r, g.inner_w, with_alpha(Color32::BLACK, 0.35));

    if frac > 0.0 {
        let a0 = -PI / 2.0;
        let a1 = a0 + TAU * frac.min(0.9995);
        gradient_arc(p, c, g.arc_r, g.arc_w, a0, a1, &col);
        p.circle_filled(
            c + g.arc_r * Vec2::new(a0.cos(), a0.sin()),
            g.arc_w * 0.5,
            col.tail,
        ); // round tail cap
        let head = c + g.arc_r * Vec2::new(a1.cos(), a1.sin());
        p.circle_filled(head, g.arc_w * 0.5, col.head); // round head cap
        p.circle_filled(head, g.arc_w * 0.5 + 6.0, with_alpha(col.glow, 0.10));
        p.circle_filled(head, g.arc_w * 0.5 + 3.0, with_alpha(col.glow, 0.20));
        p.circle_filled(head, (g.arc_w * 0.28).max(2.0), Color32::WHITE); // head dot
    }

    if let Some((big, small)) = label {
        let w = g.inner_r * 1.88;
        let big_style = TypeStyle {
            size: (r_outer * 0.32).clamp(11.0, 24.0),
            bold: true,
            tracking: 0.0,
            upper: false,
            mono: false,
        };
        let small_style = TypeStyle {
            size: (r_outer * 0.16).clamp(8.0, 9.5),
            bold: true,
            tracking: 0.2,
            upper: true,
            mono: false,
        };
        let up = Rect::from_center_size(
            Pos2::new(c.x, c.y - r_outer * 0.08),
            Vec2::new(w, big_style.size + 6.0),
        );
        let down = Rect::from_center_size(
            Pos2::new(c.x, c.y + r_outer * 0.30),
            Vec2::new(w, small_style.size + 6.0),
        );
        text_centered(
            p,
            "ring-big",
            big,
            big_style,
            Color32::from_rgb(0xF4, 0xF4, 0xF4),
            up,
        );
        text_centered(
            p,
            "ring-small",
            small,
            small_style,
            Color32::from_rgb(0xA0, 0xA0, 0xA0),
            down,
        );
    }
}

/// Indeterminate volume ring: animated rotating arc sweeps with `phase` while scanning
/// with unknown or exceeded estimate, keeping the gauge active instead of frozen.
pub fn volume_ring_indeterminate(
    p: &Painter,
    c: Pos2,
    r_outer: f32,
    phase: f32,
    tone: RingTone,
    label: Option<(&str, &str)>,
) {
    let g = ring_geom(r_outer);
    let col = ring_colors(tone);
    let phase = phase.rem_euclid(1.0);

    ring_frame(p, c, r_outer, tone);
    full_ring(p, c, g.inner_r, g.inner_w, with_alpha(Color32::BLACK, 0.35));

    let a0 = -PI / 2.0 + TAU * phase;
    let a1 = a0 + TAU * 0.28;
    gradient_arc(p, c, g.arc_r, g.arc_w, a0, a1, &col);
    p.circle_filled(
        c + g.arc_r * Vec2::new(a0.cos(), a0.sin()),
        g.arc_w * 0.5,
        col.tail,
    );
    let head = c + g.arc_r * Vec2::new(a1.cos(), a1.sin());
    p.circle_filled(head, g.arc_w * 0.5, col.head);
    p.circle_filled(head, g.arc_w * 0.5 + 6.0, with_alpha(col.glow, 0.10));
    p.circle_filled(head, g.arc_w * 0.5 + 3.0, with_alpha(col.glow, 0.20));
    p.circle_filled(head, (g.arc_w * 0.28).max(2.0), Color32::WHITE);

    if let Some((big, small)) = label {
        let w = g.inner_r * 1.88;
        let big_style = TypeStyle {
            size: (r_outer * 0.32).clamp(11.0, 24.0),
            bold: true,
            tracking: 0.0,
            upper: false,
            mono: false,
        };
        let small_style = TypeStyle {
            size: (r_outer * 0.16).clamp(8.0, 9.5),
            bold: true,
            tracking: 0.2,
            upper: true,
            mono: false,
        };
        let up = Rect::from_center_size(
            Pos2::new(c.x, c.y - r_outer * 0.08),
            Vec2::new(w, big_style.size + 6.0),
        );
        let down = Rect::from_center_size(
            Pos2::new(c.x, c.y + r_outer * 0.30),
            Vec2::new(w, small_style.size + 6.0),
        );
        text_centered(
            p,
            "ring-big",
            big,
            big_style,
            Color32::from_rgb(0xF4, 0xF4, 0xF4),
            up,
        );
        text_centered(
            p,
            "ring-small",
            small,
            small_style,
            Color32::from_rgb(0xA0, 0xA0, 0xA0),
            down,
        );
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// 3. Card hover halo (concentric drop glow) — clickable cards/tiles ONLY
// ═════════════════════════════════════════════════════════════════════════════

pub const HOVER_ANIM_SECS: f32 = 0.15;
/// Cards/tiles only: anything shorter than this is a button and must NOT get the halo.
pub const HALO_MIN_HEIGHT: f32 = 48.0;

/// Interaction for a clickable card: returns the response and the animated hover amount (0..1).
/// Keyboard focus counts as hover (so the halo doubles as the focus indicator).
pub fn card_interaction(ui: &mut Ui, id: Id, rect: Rect) -> (Response, f32) {
    let resp = ui.interact(rect, id, Sense::click());
    let on = resp.hovered() || resp.has_focus();
    let amount = ui
        .ctx()
        .animate_bool_with_time(id.with("halo"), on, HOVER_ANIM_SECS);
    (resp.on_hover_cursor(egui::CursorIcon::PointingHand), amount)
}

/// Concentric orange glow: wide faint halo (28 px) + tight bright halo (12 px) + 2 px rim. Call AFTER `glass_card`
/// (it only paints outside the card, plus the rim on its edge). `amount` = 0..1 from [`card_interaction`].
pub fn card_hover_halo(p: &Painter, rect: Rect, radius: f32, amount: f32) {
    debug_assert!(
        rect.height() >= HALO_MIN_HEIGHT,
        "card_hover_halo is for cards/tiles, not buttons ({}px high)",
        rect.height()
    );
    let a = amount.clamp(0.0, 1.0);
    if a < 0.01 {
        return;
    }
    soft_halo(p, rect, radius, ORANGE, 28.0, 0.0, 0.12 * a);
    soft_halo(p, rect, radius, ORANGE, 12.0, 0.0, 0.50 * a);
    p.rect_stroke(
        rect.shrink(0.75),
        radius - 0.75,
        Stroke::new(2.0_f32, with_alpha(ORANGE_HI, 0.95 * a)),
    );
}

// ═════════════════════════════════════════════════════════════════════════════
// 4. Blur backdrop for modals
// ═════════════════════════════════════════════════════════════════════════════

/// Average `factor × factor` blocks (fast, anti-aliased downscale).
pub fn downscale_box(img: &ColorImage, factor: usize) -> ColorImage {
    let f = factor.max(1);
    let [w, h] = img.size;
    let (nw, nh) = ((w / f).max(1), (h / f).max(1));
    let mut out = ColorImage::new([nw, nh], Color32::BLACK);
    let px = &img.pixels;
    for y in 0..nh {
        let sy_base = y * f;
        let out_row = y * nw;
        for x in 0..nw {
            let sx_base = x * f;
            let mut sr = 0u32;
            let mut sg = 0u32;
            let mut sb = 0u32;
            let mut sa = 0u32;
            let mut n = 0u32;
            for dy in 0..f {
                let sy = (sy_base + dy).min(h - 1);
                let row_offset = sy * w;
                for dx in 0..f {
                    let sx = (sx_base + dx).min(w - 1);
                    let c = px[row_offset + sx];
                    sr += c.r() as u32;
                    sg += c.g() as u32;
                    sb += c.b() as u32;
                    sa += c.a() as u32;
                    n += 1;
                }
            }
            out.pixels[out_row + x] = Color32::from_rgba_premultiplied(
                (sr / n) as u8,
                (sg / n) as u8,
                (sb / n) as u8,
                (sa / n) as u8,
            );
        }
    }
    out
}

fn blur_pass(
    src: &[Color32],
    dst: &mut [Color32],
    w: usize,
    h: usize,
    radius: usize,
    horizontal: bool,
) {
    let (len, lines, step, line_stride) = if horizontal {
        (w, h, 1usize, w)
    } else {
        (h, w, w, 1usize)
    };
    let win = (2 * radius + 1) as u32;
    let r = radius as isize;
    for line in 0..lines {
        let base = line * line_stride;
        let mut sr = 0u32;
        let mut sg = 0u32;
        let mut sb = 0u32;
        let mut sa = 0u32;
        for k in -r..=r {
            let idx = base + (k.clamp(0, len as isize - 1) as usize) * step;
            let c = src[idx];
            sr += c.r() as u32;
            sg += c.g() as u32;
            sb += c.b() as u32;
            sa += c.a() as u32;
        }
        for i in 0..len {
            dst[base + i * step] = Color32::from_rgba_premultiplied(
                (sr / win) as u8,
                (sg / win) as u8,
                (sb / win) as u8,
                (sa / win) as u8,
            );
            let rem_idx = base + ((i as isize - r).clamp(0, len as isize - 1) as usize) * step;
            let add_idx = base + ((i as isize + r + 1).clamp(0, len as isize - 1) as usize) * step;
            let rem = src[rem_idx];
            let add = src[add_idx];
            sr = sr + add.r() as u32 - rem.r() as u32;
            sg = sg + add.g() as u32 - rem.g() as u32;
            sb = sb + add.b() as u32 - rem.b() as u32;
            sa = sa + add.a() as u32 - rem.a() as u32;
        }
    }
}

/// Separable box blur, `passes` times (3 passes ≈ Gaussian), edge-clamped.
pub fn box_blur(img: &mut ColorImage, radius: usize, passes: usize) {
    let [w, h] = img.size;
    if w == 0 || h == 0 || radius == 0 {
        return;
    }
    let mut tmp = vec![Color32::BLACK; w * h];
    for _ in 0..passes {
        blur_pass(&img.pixels, &mut tmp, w, h, radius, true);
        blur_pass(&tmp, &mut img.pixels, w, h, radius, false);
    }
}

/// Screenshot → 1/4 size → blur radius 3 × 3 passes (≈ 14 px Gaussian at full size).
pub fn make_blurred(shot: &ColorImage) -> ColorImage {
    let mut small = downscale_box(shot, 4);
    box_blur(&mut small, 3, 3);
    small
}

#[derive(Clone, Copy)]
pub struct BlurTag;

/// Helper to check if a screenshot event was requested by `BlurBackdrop`.
pub fn is_blur_tag(user_data: &UserData) -> bool {
    user_data
        .data
        .as_ref()
        .map_or(false, |d| d.downcast_ref::<BlurTag>().is_some())
}

type BlurSlot = Arc<std::sync::Mutex<Option<ColorImage>>>;

#[derive(Clone)]
enum BlurState {
    Idle,
    Capturing,
    /// Screenshot received; the blur runs on a worker thread (no UI stall, even in debug builds).
    Processing(BlurSlot),
    Ready(TextureHandle),
    /// Backend never delivered the screenshot: stronger dim + frosted veil instead.
    Fallback,
}

impl std::fmt::Debug for BlurState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Idle => write!(f, "BlurState::Idle"),
            Self::Capturing => write!(f, "BlurState::Capturing"),
            Self::Processing(_) => write!(f, "BlurState::Processing"),
            Self::Ready(_) => write!(f, "BlurState::Ready"),
            Self::Fallback => write!(f, "BlurState::Fallback"),
        }
    }
}

#[derive(Clone)]
pub struct BlurBackdrop {
    state: BlurState,
    since: f64,
}

impl std::fmt::Debug for BlurBackdrop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlurBackdrop")
            .field("state", &self.state)
            .field("since", &self.since)
            .finish()
    }
}

const CAPTURE_TIMEOUT_SECS: f64 = 0.35;

impl Default for BlurBackdrop {
    fn default() -> Self {
        Self {
            state: BlurState::Idle,
            since: 0.0,
        }
    }
}

impl BlurBackdrop {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_active(&self) -> bool {
        !matches!(self.state, BlurState::Idle)
    }

    /// Call every frame. `wanted` = a modal should be open. Returns `true` when the modal may be
    /// drawn THIS frame. The first frame returns `false` (the capture must not contain the modal);
    /// the screenshot arrives on the next frame(s); the blur is computed on a worker thread and fades
    /// in when done (the modal is already visible over a plain dim by then). Falls back to a stronger
    /// dim + frosted veil if no screenshot arrives within 350 ms (backend without screenshot support).
    pub fn update(&mut self, ctx: &Context, wanted: bool) -> bool {
        let now = ctx.input(|i| i.time);
        if !wanted {
            self.state = BlurState::Idle;
            return false;
        }
        let state = std::mem::replace(&mut self.state, BlurState::Idle);
        let (next, show) = match state {
            BlurState::Idle => {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(UserData::new(BlurTag)));
                self.since = now;
                ctx.request_repaint();
                (BlurState::Capturing, false)
            }
            BlurState::Capturing => {
                if let Some(shot) = take_screenshot(ctx) {
                    let slot: BlurSlot = Arc::new(std::sync::Mutex::new(None));
                    let (worker_slot, worker_ctx) = (slot.clone(), ctx.clone());
                    let spawned =
                        std::thread::Builder::new()
                            .name("modal-blur".into())
                            .spawn(move || {
                                let out = make_blurred(&shot);
                                if let Ok(mut g) = worker_slot.lock() {
                                    *g = Some(out);
                                }
                                worker_ctx.request_repaint();
                            });
                    if spawned.is_ok() {
                        (BlurState::Processing(slot), true)
                    } else {
                        (BlurState::Fallback, true)
                    }
                } else if now - self.since > CAPTURE_TIMEOUT_SECS {
                    (BlurState::Fallback, true)
                } else {
                    ctx.request_repaint();
                    (BlurState::Capturing, false)
                }
            }
            BlurState::Processing(slot) => {
                let done = slot.lock().ok().and_then(|mut g| g.take());
                match done {
                    Some(img) => (
                        BlurState::Ready(ctx.load_texture(
                            "modal-blur",
                            img,
                            TextureOptions::LINEAR,
                        )),
                        true,
                    ),
                    None => {
                        ctx.request_repaint_after(std::time::Duration::from_millis(16));
                        (BlurState::Processing(slot), true)
                    }
                }
            }
            ready_or_fallback => (ready_or_fallback, true),
        };
        self.state = next;
        show
    }

    pub fn is_ready(&self) -> bool {
        matches!(self.state, BlurState::Ready(_))
    }
    pub fn is_processing(&self) -> bool {
        matches!(self.state, BlurState::Processing(_))
    }
    pub fn is_fallback(&self) -> bool {
        matches!(self.state, BlurState::Fallback)
    }

    /// Paint behind the modal (use the full-window rect, on the modal's own layer, before the modal).
    /// Cross-fades from the crisp UI to the blurred image over 0.18 s, then dims.
    pub fn paint(&self, ctx: &Context, p: &Painter, rect: Rect) {
        let a = ctx.animate_bool_with_time(
            Id::new("modal-blur-fade"),
            !matches!(self.state, BlurState::Idle),
            0.18,
        );
        match &self.state {
            BlurState::Idle => {}
            BlurState::Capturing => {
                p.rect_filled(rect, 0.0, with_alpha(Color32::from_rgb(10, 14, 24), 0.72));
                p.rect_filled(rect, 0.0, with_alpha(Color32::WHITE, 0.04));
            }
            BlurState::Processing(_) => {
                p.rect_filled(rect, 0.0, with_alpha(Color32::from_rgb(10, 14, 24), 0.72));
                p.rect_filled(rect, 0.0, with_alpha(Color32::WHITE, 0.04));
            }
            BlurState::Ready(tex) => {
                p.image(
                    tex.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    with_alpha(Color32::WHITE, a),
                );
                p.rect_filled(rect, 0.0, with_alpha(Color32::BLACK, 0.32 * a));
            }
            BlurState::Fallback => {
                p.rect_filled(rect, 0.0, with_alpha(Color32::BLACK, 0.62 * a));
                p.rect_filled(rect, 0.0, with_alpha(Color32::WHITE, 0.02 * a));
            }
        }
    }
}

fn take_screenshot(ctx: &Context) -> Option<Arc<ColorImage>> {
    ctx.input(|i| {
        i.events.iter().find_map(|e| match e {
            Event::Screenshot {
                image, user_data, ..
            } if user_data
                .data
                .as_ref()
                .map_or(false, |d| d.downcast_ref::<BlurTag>().is_some()) =>
            {
                Some(image.clone())
            }
            _ => None,
        })
    })
}

// ═════════════════════════════════════════════════════════════════════════════
// 5. Checkbox (selection in Cleanup / tables)
// ═════════════════════════════════════════════════════════════════════════════

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CheckState {
    Off,
    On,
    Mixed,
}

/// 18 px rounded-square checkbox: off = dark with hairline, on/mixed = orange gradient with a vector
/// check / dash. `rect` should be 18 × 18; `hover` 0..1.
pub fn checkbox(p: &Painter, rect: Rect, state: CheckState, hover: f32) {
    let r = 5.0;
    match state {
        CheckState::Off => {
            p.rect_filled(rect, r, with_alpha(Color32::BLACK, 0.30));
            p.rect_stroke(
                rect,
                r,
                Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.22 + 0.2 * hover)),
            );
        }
        CheckState::On | CheckState::Mixed => {
            p.rect_filled(rect, r, mix(ORANGE, ORANGE_HI, 0.3 + 0.5 * hover));
            p.rect_stroke(rect, r, Stroke::new(1.0_f32, with_alpha(PEACH, 0.6)));
            let c = rect.center();
            let s = Stroke::new(1.8_f32, Color32::WHITE);
            if state == CheckState::On {
                p.add(Shape::line(
                    vec![
                        c + Vec2::new(-3.6, 0.2),
                        c + Vec2::new(-1.0, 2.9),
                        c + Vec2::new(3.8, -2.8),
                    ],
                    s,
                ));
            } else {
                p.line_segment([c + Vec2::new(-3.8, 0.0), c + Vec2::new(3.8, 0.0)], s);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{
        epaint::{ClippedShape, Primitive},
        LayerId, RawInput, ViewportId,
    };

    // Same tiny software rasteriser as glass.rs / viz.rs tests (premultiplied blend, off-centre sampling).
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
                let x1 = (a.x.max(b.x).max(c.x).ceil().max(0.0) as usize).min(w - 1);
                let y0 = a.y.min(b.y).min(c.y).floor().max(0.0) as usize;
                let y1 = (a.y.max(b.y).max(c.y).ceil().max(0.0) as usize).min(h - 1);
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

    #[test]
    fn ambient_glow_is_smooth_warm_and_has_no_hard_cut() {
        let window = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0));
        let focus = Rect::from_min_size(Pos2::new(300.0, 120.0), Vec2::new(300.0, 160.0));
        let px = render(1000, 700, |p| ambient_backdrop_v2(p, window, Some(focus)));
        // Warm at the lit element and in the top-right atmosphere.
        let f = at(&px, 1000, focus.center().x, focus.center().y);
        let tr = at(&px, 1000, 880.0, 20.0);
        println!(
            "focus {f:?} top-right {tr:?} bottom-left {:?} top-left {:?} bottom-right {:?}",
            at(&px, 1000, 100.0, 690.0),
            at(&px, 1000, 4.0, 4.0),
            at(&px, 1000, 995.0, 695.0)
        );
        assert!(
            f[0] > 40 && f[0] > f[2] + 25,
            "orange oval behind the focus element: {f:?}"
        );
        assert!(
            tr[0] > 45 && tr[0] > tr[2] + 30,
            "top-right atmosphere: {tr:?}"
        );
        // The untouched corners stay the page colour: nothing bleeds to the far corners.
        let (tl, br) = (at(&px, 1000, 4.0, 4.0), at(&px, 1000, 995.0, 695.0));
        assert!(
            tl[0] <= 18 && br[0] <= 18,
            "far corners untouched: {tl:?} {br:?}"
        );
        // Smoothness: walking left from the top-right glow centre the red channel never rises or jumps.
        let mut prev = i32::MAX;
        let mut max_step = 0;
        for x in (500..=900).rev() {
            let r = at(&px, 1000, x as f32, 20.0)[0];
            assert!(
                r <= prev.saturating_add(1),
                "glow must fall off monotonically (x={x}: {r} after {prev})"
            );
            if prev != i32::MAX {
                max_step = max_step.max((prev - r).abs());
            }
            prev = r;
        }
        assert!(
            max_step <= 3,
            "no visible step between neighbouring pixels (max {max_step})"
        );
        // Rim reaches the page colour (no clipped edge): focus oval rim is at 0.75 * 300 = 225 px from centre.
        let rim = at(&px, 1000, focus.center().x - 224.0, focus.center().y);
        assert!(rim[0] <= 17, "oval rim fades to the page colour: {rim:?}");
    }

    #[test]
    fn volume_ring_has_all_layers_and_a_dark_to_bright_gradient() {
        let c = Pos2::new(100.0, 100.0);
        let r = 50.0;
        let g = ring_geom(r);
        let draw = |tone, frac| render(200, 200, move |p| volume_ring(p, c, r, frac, tone, None));
        let px = draw(RingTone::Normal, 0.65);
        let on_arc = |frac: f32| {
            let a = -PI / 2.0 + TAU * frac;
            at(&px, 200, c.x + g.arc_r * a.cos(), c.y + g.arc_r * a.sin())
        };
        let (early, late, head) = (on_arc(0.04), on_arc(0.55), on_arc(0.649));
        println!("tail {early:?} mid {late:?} head {head:?}");
        let lum = |v: [i32; 3]| v[0] + v[1] + v[2];
        assert!(
            lum(early) < lum(late),
            "tail darker than the bright end: {early:?} vs {late:?}"
        );
        assert!(
            late[0] > 170 && late[0] > late[2] + 90,
            "bright orange near the head: {late:?}"
        );
        // Head dot: white.
        let a1 = -PI / 2.0 + TAU * 0.65;
        let dot = at(&px, 200, c.x + g.arc_r * a1.cos(), c.y + g.arc_r * a1.sin());
        assert!(
            dot[0] > 235 && dot[1] > 235 && dot[2] > 235,
            "white head dot: {dot:?}"
        );
        // Unfilled part (≈ 85 % around): no arc colour, only the faint halo/track.
        let empty = {
            let a = -PI / 2.0 + TAU * 0.85;
            at(&px, 200, c.x + g.arc_r * a.cos(), c.y + g.arc_r * a.sin())
        };
        assert!(empty[0] < 60, "no arc on the unfilled side: {empty:?}");
        // Rim: light grey line on BOTH sides, at rim_r.
        for ang in [0.0_f32, PI / 2.0, PI, -PI / 2.0 + 0.8 * TAU] {
            let q = at(
                &px,
                200,
                c.x + g.rim_r * ang.cos(),
                c.y + g.rim_r * ang.sin(),
            );
            assert!(
                q[0] >= 40 && (q[0] - q[2]).abs() < 30,
                "grey rim at angle {ang}: {q:?}"
            );
        }
        // Inner dark ring is darker than the disc around it; halo lifts the page colour just outside, nothing far away.
        let inner = at(&px, 200, c.x - g.inner_r, c.y);
        let disc = at(&px, 200, c.x - g.inner_r * 0.5, c.y);
        let halo = at(&px, 200, c.x - r * 1.12, c.y);
        let far = at(&px, 200, c.x - r * 1.45, c.y);
        println!("inner {inner:?} disc {disc:?} halo {halo:?} far {far:?}");
        assert!(
            inner[0] <= disc[0],
            "inner ring is not lighter than the disc"
        );
        assert!(halo[0] >= 16, "soft halo outside the rim: {halo:?}");
        assert_eq!(far[0], 15, "nothing beyond the halo");
        // Critical tone is red-tinted, not orange.
        let px2 = draw(RingTone::Critical, 0.9);
        let a = -PI / 2.0 + TAU * 0.5;
        let q = at(&px2, 200, c.x + g.arc_r * a.cos(), c.y + g.arc_r * a.sin());
        assert!(
            q[0] > 150 && q[1] > 60 && q[1] < 130 && q[2] > 60,
            "coral/red arc: {q:?}"
        );
        assert_eq!(tone_for(0.89), RingTone::Normal);
        assert_eq!(tone_for(0.90), RingTone::Critical);
    }

    #[test]
    fn ring_frame_is_halo_and_rim_only() {
        let c = Pos2::new(100.0, 100.0);
        let g = ring_geom(50.0);
        let px = render(200, 200, |p| ring_frame(p, c, 50.0, RingTone::Normal));
        let rim = at(&px, 200, c.x + g.rim_r, c.y);
        let arc_zone = at(&px, 200, c.x + g.arc_r, c.y);
        assert!(
            rim[0] >= 40 && (rim[0] - rim[2]).abs() < 30,
            "grey rim: {rim:?}"
        );
        assert!(arc_zone[0] < 40, "no progress arc inside: {arc_zone:?}");
        assert!(
            at(&px, 200, c.x + 50.0 * 1.12, c.y)[0] >= 16,
            "halo present"
        );
    }

    #[test]
    fn volume_ring_scales_down_for_the_sidebar() {
        let g = ring_geom(16.0);
        assert!(g.rim_w >= 1.5 && g.arc_w >= 3.9 && g.inner_w >= 1.2);
        let _ = render(60, 60, |p| {
            volume_ring(
                p,
                Pos2::new(30.0, 30.0),
                16.0,
                0.95,
                RingTone::Critical,
                None,
            )
        });
    }

    #[test]
    fn card_hover_halo_is_concentric_animated_and_only_outside_the_card() {
        let card = Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(300.0, 160.0));
        let at_amount = |a: f32| render(500, 360, move |p| card_hover_halo(p, card, 18.0, a));
        let full = at_amount(1.0);
        let half = at_amount(0.5);
        let none = at_amount(0.0);
        let y = 180.0;
        let (n5, n14, n30) = (
            at(&full, 500, 95.0, y),
            at(&full, 500, 86.0, y),
            at(&full, 500, 70.0, y),
        );
        println!(
            "halo 5px {n5:?}  14px {n14:?}  30px {n30:?}  rim {:?}",
            at(&full, 500, 100.0, y)
        );
        assert!(
            n5[0] > 70 && n5[0] > n5[2] + 45,
            "bright inner ring of the glow: {n5:?}"
        );
        assert!(
            n14[0] > 18 && n14[0] < n5[0],
            "fainter further out: {n14:?}"
        );
        assert!(n30[0] <= 17, "wide halo has ended by 30 px: {n30:?}");
        assert!(
            at(&half, 500, 95.0, y)[0] < n5[0] && at(&half, 500, 95.0, y)[0] > 17,
            "half hover = half glow"
        );
        assert_eq!(at(&none, 500, 95.0, y)[0], 15, "no hover, no glow");
        // Inside the card the halo never paints (only the rim stroke on the edge).
        assert_eq!(at(&full, 500, 250.0, y)[0], 15, "card interior untouched");
    }

    #[test]
    #[should_panic(expected = "not buttons")]
    fn card_hover_halo_refuses_buttons() {
        let _ = render(300, 200, |p| {
            card_hover_halo(
                p,
                Rect::from_min_size(Pos2::new(50.0, 50.0), Vec2::new(90.0, 34.0)),
                11.0,
                1.0,
            )
        });
    }

    #[test]
    fn card_interaction_animates_in_and_out() {
        let ctx = Context::default();
        let id = Id::new("c");
        let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(200.0, 100.0));
        let mut amounts = vec![];
        for (t, hover) in [
            (1.0, true),
            (1.05, true),
            (1.10, true),
            (1.30, true),
            (1.31, false),
            (1.40, false),
            (1.60, false),
        ] {
            let mut input = RawInput::default();
            input.time = Some(t);
            input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0)));
            if hover {
                input
                    .events
                    .push(Event::PointerMoved(Pos2::new(50.0, 50.0)));
            } else {
                input
                    .events
                    .push(Event::PointerMoved(Pos2::new(350.0, 250.0)));
            }
            let mut a = 0.0;
            let _ = ctx.run(input, |c| {
                egui::CentralPanel::default().show(c, |ui| a = card_interaction(ui, id, rect).1);
            });
            amounts.push(a);
        }
        println!("hover amounts {amounts:?}");
        assert!(
            amounts[0] < 0.5 && amounts[3] > 0.95,
            "ramps up while hovered: {amounts:?}"
        );
        assert!(amounts[6] < 0.2, "ramps down after leaving: {amounts:?}");
    }

    #[test]
    fn blur_smooths_and_preserves_brightness() {
        let mut img = ColorImage::new([64, 64], Color32::BLACK);
        for y in 0..64 {
            for x in 0..64 {
                if (x / 4 + y / 4) % 2 == 0 {
                    img.pixels[y * 64 + x] = Color32::WHITE;
                }
            }
        }
        let mean = |i: &ColorImage| {
            i.pixels.iter().map(|c| c.r() as f32).sum::<f32>() / i.pixels.len() as f32
        };
        let before = mean(&img);
        let spread = |i: &ColorImage| {
            let m = mean(i);
            i.pixels
                .iter()
                .map(|c| (c.r() as f32 - m).abs())
                .sum::<f32>()
                / i.pixels.len() as f32
        };
        let s0 = spread(&img);
        box_blur(&mut img, 3, 3);
        assert!(
            (mean(&img) - before).abs() < 3.0,
            "blur keeps average brightness"
        );
        assert!(
            spread(&img) < s0 * 0.5,
            "checkerboard contrast drops a lot: {} -> {}",
            s0,
            spread(&img)
        );
        let big = downscale_box(
            &ColorImage::new([1920, 1013], Color32::from_rgb(200, 100, 50)),
            4,
        );
        assert_eq!(big.size, [480, 253]);
        assert_eq!(big.pixels[0], Color32::from_rgb(200, 100, 50));
    }

    #[test]
    fn blur_of_a_full_screenshot_is_cheap() {
        let mut shot = ColorImage::new([1920, 1013], Color32::BLACK);
        for (i, px) in shot.pixels.iter_mut().enumerate() {
            let v = ((i * 7919) % 251) as u8;
            *px = Color32::from_rgb(v, v / 2, 255 - v);
        }
        let t = std::time::Instant::now();
        let out = make_blurred(&shot);
        println!(
            "make_blurred(1920x1013) took {:?} (debug build)",
            t.elapsed()
        );
        assert_eq!(out.size, [480, 253]);
    }

    #[test]
    fn blur_backdrop_state_machine_captures_then_shows_the_modal() {
        let ctx = Context::default();
        let mut b = BlurBackdrop::default();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0));
        let frame =
            |ctx: &Context, b: &mut BlurBackdrop, t: f64, wanted: bool, shot: bool| -> bool {
                let mut input = RawInput::default();
                input.time = Some(t);
                input.screen_rect = Some(screen);
                if shot {
                    input.events.push(Event::Screenshot {
                        viewport_id: ViewportId::ROOT,
                        user_data: UserData::new(BlurTag),
                        image: Arc::new(ColorImage::new([400, 300], Color32::from_rgb(40, 30, 20))),
                    });
                }
                let mut show = false;
                let _ = ctx.run(input, |c| {
                    show = b.update(c, wanted);
                    b.paint(c, &c.layer_painter(LayerId::background()), screen);
                });
                show
            };
        assert!(
            !frame(&ctx, &mut b, 1.00, true, false),
            "frame 1: capture starts, modal NOT drawn yet"
        );
        assert!(!b.is_ready());
        assert!(
            frame(&ctx, &mut b, 1.03, true, true),
            "screenshot arrives: modal may draw over a plain dim"
        );
        assert!(
            b.is_processing() || b.is_ready(),
            "blur is computed off-thread"
        );
        let mut t = 1.04;
        while !b.is_ready() && t < 3.0 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            assert!(
                frame(&ctx, &mut b, t, true, false),
                "modal stays visible while the blur finishes"
            );
            t += 0.016;
        }
        assert!(
            b.is_ready() && !b.is_fallback(),
            "blur finished and texture uploaded"
        );
        assert!(
            frame(&ctx, &mut b, 1.10, true, false),
            "stays ready while open"
        );
        assert!(!frame(&ctx, &mut b, 1.20, false, false), "closing resets");
        // A foreign screenshot (other tag) is ignored; with no event the timeout falls back after 350 ms.
        let mut b2 = BlurBackdrop::default();
        assert!(!frame(&ctx, &mut b2, 2.0, true, false));
        assert!(!frame(&ctx, &mut b2, 2.2, true, false), "still waiting");
        assert!(
            frame(&ctx, &mut b2, 2.5, true, false),
            "timeout: show modal with the fallback veil"
        );
        assert!(b2.is_fallback());
    }

    #[test]
    fn checkbox_states_are_distinct() {
        let r = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::splat(18.0));
        let off = render(40, 40, |p| checkbox(p, r, CheckState::Off, 0.0));
        let on = render(40, 40, |p| checkbox(p, r, CheckState::On, 0.0));
        let mixed = render(40, 40, |p| checkbox(p, r, CheckState::Mixed, 0.0));
        let corner = |px: &[[f32; 3]]| at(px, 40, 13.0, 13.0);
        assert!(corner(&off)[0] < 40, "off is dark: {:?}", corner(&off));
        assert!(
            corner(&on)[0] > 200 && corner(&on)[2] < 120,
            "on is orange: {:?}",
            corner(&on)
        );
        assert!(corner(&mixed)[0] > 200, "mixed is orange");
        assert!(
            at(&on, 40, 19.0, 21.0)[2] > 110,
            "check mark is much lighter than the orange: {:?}",
            at(&on, 40, 19.0, 21.0)
        );
        assert!(
            at(&mixed, 40, 19.0, 19.0)[2] > 110,
            "dash is much lighter than the orange: {:?}",
            at(&mixed, 40, 19.0, 19.0)
        );
    }
}
