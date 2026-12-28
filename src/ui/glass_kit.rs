//! src/ui/glass_kit.rs
//!
//! Presentational building blocks for the liquid-glass theme (egui 0.30).
//! No application state or filesystem logic lives here: every function takes plain values
//! and returns a `Response` / action, so your existing scan + data code stays untouched.
//!
//! Depends on (from the previous step): `ui_kit::{round_rect_pts, mixc_a, radial_glow}`
//! and `theme::liquid_glass`.

use crate::theme::liquid_glass as lg;
use crate::ui::ui_kit::{mixc_a, radial_glow, round_rect_pts};
use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    pos2, vec2, Align2, Color32, CursorIcon, FontId, Frame, InnerResponse, Margin, Pos2, Rect,
    Response, RichText, Rounding, Sense, Shape, Stroke, TextEdit, Ui,
};

// ───────────────────────── helpers ─────────────────────────

/// Unmultiplied RGBA (the one you almost always want for translucent UI colours).
pub fn rgbau(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

pub fn with_a(c: Color32, a: u8) -> Color32 {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

fn vtx(pos: Pos2, color: Color32) -> Vertex {
    Vertex {
        pos,
        uv: WHITE_UV,
        color,
    }
}

/// Convex fan mesh with a per-vertex colour function.
fn fan(pts: &[Pos2], center: Pos2, color: impl Fn(Pos2) -> Color32) -> Shape {
    let mut m = Mesh::default();
    m.vertices.push(vtx(center, color(center)));
    for &p in pts {
        m.vertices.push(vtx(p, color(p)));
    }
    let n = pts.len() as u32;
    for i in 0..n {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    Shape::mesh(m)
}

// ───────────────────────── materials ─────────────────────────

#[derive(Clone, Copy)]
pub enum Material {
    /// Main content panels, tables, chart containers.
    Primary,
    /// Metric cards, tiles, secondary content.
    Elevated,
    /// Recessed wells: stat tiles, inputs, code/log areas.
    Inset,
    /// Selected / focused / status-tinted surfaces.
    Accent(Color32),
    /// Menus and modals. Near-opaque so text never fights the aurora behind it.
    Popup,
}

struct Spec {
    top: Color32,
    bottom: Color32,
    border: Color32,
    specular: Color32,
}

impl Material {
    fn spec(self) -> Spec {
        match self {
            Material::Primary => Spec {
                top: rgbau(20, 32, 62, 208),
                bottom: rgbau(9, 16, 34, 226),
                border: rgbau(83, 109, 155, 70),
                specular: rgbau(185, 215, 250, 55),
            },
            Material::Elevated => Spec {
                top: rgbau(30, 48, 88, 216),
                bottom: rgbau(13, 22, 46, 228),
                border: rgbau(110, 140, 200, 95),
                specular: rgbau(200, 225, 255, 80),
            },
            Material::Inset => Spec {
                top: rgbau(6, 10, 22, 196),
                bottom: rgbau(9, 14, 29, 210),
                border: rgbau(83, 109, 155, 42),
                specular: Color32::TRANSPARENT,
            },
            Material::Accent(c) => Spec {
                top: mixc_a(rgbau(30, 48, 88, 216), with_a(c, 216), 0.24),
                bottom: rgbau(10, 18, 38, 228),
                border: with_a(c, 160),
                specular: with_a(c, 150),
            },
            Material::Popup => Spec {
                top: rgbau(26, 26, 30, 252),
                bottom: rgbau(16, 16, 18, 254),
                border: rgbau(255, 255, 255, 32),
                specular: rgbau(255, 255, 255, 20),
            },
        }
    }
}

/// The five glass layers (body gradient, sheen, border, specular) as shapes.
pub fn glass_shapes(rect: Rect, mat: Material, hovered: bool, radius: f32) -> Vec<Shape> {
    let s = mat.spec();
    let r = radius.min(rect.height() * 0.5).min(rect.width() * 0.5);
    let pts = round_rect_pts(rect, r);

    let top = if hovered {
        mixc_a(s.top, lg::glass_hover(), 0.40)
    } else {
        s.top
    };
    let h = rect.height().max(1.0);
    let body = fan(&pts, rect.center(), |p| {
        mixc_a(top, s.bottom, ((p.y - rect.top()) / h).clamp(0.0, 1.0))
    });

    let mut out = vec![body];

    // soft top sheen
    let sheen_h = (rect.height() * 0.22).clamp(8.0, 24.0);
    out.push(Shape::rect_filled(
        Rect::from_min_size(rect.min, vec2(rect.width(), sheen_h)),
        Rounding {
            nw: r,
            ne: r,
            sw: 0.0,
            se: 0.0,
        },
        rgbau(255, 255, 255, if hovered { 11 } else { 6 }),
    ));

    out.push(Shape::closed_line(pts, Stroke::new(1.0, s.border)));

    let inset = r.min(14.0);
    if s.specular.a() > 0 && rect.width() > inset * 2.0 {
        out.push(Shape::line_segment(
            [
                pos2(rect.left() + inset, rect.top() + 1.0),
                pos2(rect.right() - inset, rect.top() + 1.0),
            ],
            Stroke::new(1.0, s.specular),
        ));
    }
    out
}

/// Glass container that wraps arbitrary content. The background is painted *behind* the content
/// after layout, so the card always hugs what's inside it.
pub fn glass_card<R>(
    ui: &mut Ui,
    mat: Material,
    margin: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let idx = ui.painter().add(Shape::Noop);
    let out = Frame::none()
        .inner_margin(Margin::same(margin))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    ui.painter().set(
        idx,
        Shape::Vec(glass_shapes(out.response.rect, mat, false, lg::R_CARD)),
    );
    out
}

/// Same as `glass_card` but fills the remaining height of the parent (log table, tall panels).
pub fn glass_card_fill<R>(
    ui: &mut Ui,
    mat: Material,
    margin: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let min_h = (ui.available_height() - margin * 2.0).max(0.0);
    glass_card(ui, mat, margin, |ui| {
        ui.set_min_height(min_h);
        add(ui)
    })
}

// ───────────────────────── text ─────────────────────────

pub fn eyebrow(text: &str, color: Color32) -> RichText {
    RichText::new(text.to_uppercase())
        .size(10.5)
        .strong()
        .color(color)
}

pub fn card_title(text: &str) -> RichText {
    RichText::new(text)
        .size(15.0)
        .strong()
        .color(lg::TEXT_PRIMARY)
}

pub fn caption(text: &str) -> RichText {
    RichText::new(text).size(11.5).color(lg::TEXT_MUTED)
}

/// Truncating single-line label with "…" and a full-text tooltip when elided.
pub fn ellipsis_label(
    ui: &mut Ui,
    text: &str,
    width: f32,
    font: FontId,
    color: Color32,
) -> Response {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping {
        max_width: width.max(8.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = ui.fonts(|f| f.layout_job(job));
    let elided = galley.elided;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::hover());
    ui.painter().galley(rect.min, galley, color);
    if elided {
        resp.on_hover_text(text)
    } else {
        resp
    }
}

// ───────────────────────── chips / badges / buttons ─────────────────────────

/// Selectable filter chip (replaces drop-downs for short enums).
pub fn chip(ui: &mut Ui, label: &str, selected: bool, accent: Color32) -> Response {
    let font = FontId::proportional(12.5);
    let w = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x;
    let (rect, resp) = ui.allocate_exact_size(vec2(w + 24.0, 26.0), Sense::click());
    let hov = resp.hovered();
    let fill = if selected {
        with_a(accent, 58)
    } else if hov {
        rgbau(60, 85, 140, 70)
    } else {
        rgbau(20, 32, 62, 120)
    };
    let stroke = if selected {
        Stroke::new(1.0, with_a(accent, 190))
    } else {
        Stroke::new(1.0, rgbau(83, 109, 155, if hov { 120 } else { 60 }))
    };
    ui.painter().rect(rect, Rounding::same(13.0), fill, stroke);
    let col = if selected {
        lg::TEXT_PRIMARY
    } else {
        lg::TEXT_SECONDARY
    };
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, label, font, col);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Non-interactive status pill.
pub fn badge(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let font = FontId::monospace(10.5);
    let w = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x;
    let (rect, resp) = ui.allocate_exact_size(vec2(w + 16.0, 18.0), Sense::hover());
    ui.painter().rect(
        rect,
        Rounding::same(9.0),
        with_a(color, 34),
        Stroke::new(1.0, with_a(color, 105)),
    );
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, text, font, color);
    resp
}

/// Badge with a leading dot (optionally pulsing). Use for LIVE / PAUSED.
pub fn status_pill(ui: &mut Ui, text: &str, color: Color32, pulse: bool) -> Response {
    let font = FontId::proportional(11.5);
    let w = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x;
    let (rect, resp) = ui.allocate_exact_size(vec2(w + 32.0, 22.0), Sense::hover());
    let p = ui.painter();
    p.rect(
        rect,
        Rounding::same(11.0),
        with_a(color, 28),
        Stroke::new(1.0, with_a(color, 90)),
    );
    let dot = pos2(rect.left() + 12.0, rect.center().y);
    let k = if pulse {
        0.55 + 0.45 * ((ui.input(|i| i.time) as f32) * 4.0).sin().abs()
    } else {
        1.0
    };
    p.circle_filled(dot, 6.0, with_a(color, (50.0 * k) as u8));
    p.circle_filled(dot, 3.0, color);
    p.text(
        pos2(rect.left() + 22.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        lg::TEXT_PRIMARY,
    );
    if pulse {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(60));
    }
    resp
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Neutral,
    Primary,
    Info,
    Warning,
    Danger,
}

impl Tone {
    fn color(self) -> Color32 {
        match self {
            Tone::Neutral => rgbau(120, 150, 210, 255),
            Tone::Primary => lg::ACCENT_BLUE,
            Tone::Info => lg::ACCENT_CYAN,
            Tone::Warning => lg::ACCENT_AMBER,
            Tone::Danger => lg::ACCENT_RED,
        }
    }
}

/// Glass button. Height 30, tone-tinted fill, illuminated border, clear hover/pressed states.
pub fn glass_button(ui: &mut Ui, label: &str, tone: Tone) -> Response {
    let font = FontId::proportional(13.0);
    let w = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x;
    let (rect, resp) = ui.allocate_exact_size(vec2(w + 28.0, 30.0), Sense::click());
    let c = tone.color();
    let base = if tone == Tone::Primary { 120 } else { 36 };
    let (fa, ba) = if resp.is_pointer_button_down_on() {
        (base + 70, 230)
    } else if resp.hovered() {
        (base + 38, 210)
    } else {
        (base, if tone == Tone::Neutral { 80 } else { 140 })
    };
    ui.painter().rect(
        rect,
        Rounding::same(lg::R_CONTROL),
        with_a(c, fa),
        Stroke::new(1.0, with_a(c, ba)),
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        lg::TEXT_PRIMARY,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Square icon button with a custom painter closure (draw lines/dots yourself, no glyph fonts needed).
pub fn icon_button(
    ui: &mut Ui,
    size: f32,
    paint: impl FnOnce(&egui::Painter, Rect, Color32),
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let fill = if resp.is_pointer_button_down_on() {
        rgbau(57, 123, 255, 80)
    } else if resp.hovered() {
        rgbau(60, 90, 150, 80)
    } else {
        rgbau(20, 32, 62, 110)
    };
    ui.painter().rect(
        rect,
        Rounding::same(lg::R_CONTROL),
        fill,
        Stroke::new(1.0, rgbau(83, 109, 155, 80)),
    );
    let ink = if resp.hovered() {
        Color32::WHITE
    } else {
        lg::TEXT_SECONDARY
    };
    paint(ui.painter(), rect, ink);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

// ───────────────────────── progress ─────────────────────────

fn h_gradient(rect: Rect, r: f32, c0: Color32, c1: Color32) -> Shape {
    let pts = round_rect_pts(rect, r);
    let w = rect.width().max(1.0);
    fan(&pts, rect.center(), |p| {
        mixc_a(c0, c1, ((p.x - rect.left()) / w).clamp(0.0, 1.0))
    })
}

/// Rounded progress bar with gradient fill and a soft glow at the leading edge.
pub fn glow_progress(ui: &mut Ui, frac: f32, height: f32, c0: Color32, c1: Color32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let r = height / 2.0;
    let p = ui.painter();
    p.rect(
        rect,
        Rounding::same(r),
        rgbau(5, 9, 20, 215),
        Stroke::new(1.0, rgbau(83, 109, 155, 50)),
    );
    let frac = frac.clamp(0.0, 1.0);
    if frac > 0.0 {
        let w = (rect.width() * frac).max(height);
        let fill = Rect::from_min_size(rect.min, vec2(w, height));
        p.add(h_gradient(fill, r, c0, c1));
        let head = pos2(fill.right() - r, rect.center().y);
        radial_glow(
            &p.with_clip_rect(rect.expand2(vec2(14.0, 6.0))),
            head,
            height * 2.2,
            with_a(c1, 110),
        );
    }
    rect
}

// ───────────────────────── inputs ─────────────────────────

/// Pill search field with magnifier icon and a cyan focus ring (replaces the white-outlined default).
pub fn search_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let idx = ui.painter().add(Shape::Noop);
    let out = Frame::none()
        .inner_margin(Margin::symmetric(12.0, 5.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (ir, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                let p = ui.painter();
                let c = ir.center() - vec2(1.0, 1.0);
                p.circle_stroke(c, 4.5, Stroke::new(1.4, lg::TEXT_MUTED));
                p.line_segment(
                    [c + vec2(3.3, 3.3), c + vec2(6.5, 6.5)],
                    Stroke::new(1.4, lg::TEXT_MUTED),
                );
                ui.add_sized(
                    vec2(width - 44.0, 20.0),
                    TextEdit::singleline(text)
                        .hint_text(hint)
                        .frame(false)
                        .text_color(lg::TEXT_PRIMARY),
                )
            })
            .inner
        });
    let focused = out.inner.has_focus();
    let rect = out.response.rect;
    let stroke = if focused {
        Stroke::new(1.3, with_a(lg::ACCENT_CYAN, 200))
    } else {
        Stroke::new(1.0, rgbau(83, 109, 155, 85))
    };
    ui.painter().set(
        idx,
        Shape::Vec(vec![
            Shape::rect_filled(
                rect,
                Rounding::same(rect.height() / 2.0),
                rgbau(5, 9, 20, 205),
            ),
            Shape::rect_stroke(rect, Rounding::same(rect.height() / 2.0), stroke),
        ]),
    );
    out.inner
}

// ───────────────────────── misc ─────────────────────────

pub fn hairline(ui: &mut Ui, inset: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .rect_filled(r.shrink2(vec2(inset, 0.0)), 0.0, rgbau(83, 109, 155, 60));
}

/// Centered empty-state used inside cards ("No matching skipped locations yet.").
pub fn empty_state(ui: &mut Ui, title: &str, hint: &str, min_h: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), min_h), Sense::hover());
    let p = ui.painter();
    let c = pos2(rect.center().x, rect.center().y - 14.0);
    p.circle_stroke(c, 14.0, Stroke::new(1.2, rgbau(83, 109, 155, 120)));
    p.line_segment(
        [c + vec2(-5.0, 0.5), c + vec2(-1.5, 4.0)],
        Stroke::new(1.6, lg::ACCENT_EMERALD),
    );
    p.line_segment(
        [c + vec2(-1.5, 4.0), c + vec2(5.5, -4.0)],
        Stroke::new(1.6, lg::ACCENT_EMERALD),
    );
    p.text(
        pos2(c.x, c.y + 28.0),
        Align2::CENTER_CENTER,
        title,
        FontId::proportional(13.0),
        lg::TEXT_SECONDARY,
    );
    p.text(
        pos2(c.x, c.y + 46.0),
        Align2::CENTER_CENTER,
        hint,
        FontId::proportional(11.5),
        lg::TEXT_MUTED,
    );
}
