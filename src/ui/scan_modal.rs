//! src/ui/scan_modal.rs
//!
//! Presentation layer for the "DiskLENS Active Scan" modal. Your scan engine, pause/cancel logic,
//! telemetry channel and chart painter stay where they are; call these helpers from the existing
//! modal function and wire the returned `ModalAction`s to the handlers you already have.
//!
//! What changes vs. the current modal:
//!  * Scrim lets the aurora show through (dimmed), modal body is glass, not flat navy.
//!  * Header is sticky with a divider + the scroll area fades under it (no more cut-off titles).
//!  * Progress bar: gradient + leading glow; amber when paused.
//!  * Stat tiles are recessed wells with big monospace numbers.
//!  * Empty cards collapse to a compact, centered empty-state instead of a 250px void.

use crate::theme::liquid_glass as lg;
use crate::ui::glass_kit::*;
use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{
    pos2, vec2, Align, Align2, Area, Color32, Context, FontId, Id, Layout, Order, Rect, RichText,
    Rounding, ScrollArea, Sense, Shape, Stroke, Ui, Window,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModalAction {
    Minimize,
    Close,
    TogglePause,
    Cancel,
    CopyPath,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ModalStatus {
    Live,
    Paused,
}

// ───────────────────────── shell ─────────────────────────

/// Dim scrim (aurora still visible) + centered glass window. Responsive: 92% of the window, capped.
pub fn modal_shell(ctx: &Context, add: impl FnOnce(&mut Ui)) {
    let screen = ctx.screen_rect();

    // scrim: swallows clicks so the page underneath is inert while the modal is open
    Area::new(Id::new("scan_modal_scrim"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.allocate_rect(screen, Sense::click_and_drag());
            ui.painter().rect_filled(screen, 0.0, rgbau(4, 8, 18, 170));
        });

    let size = vec2(
        (screen.width() * 0.92).min(1180.0),
        (screen.height() * 0.90).min(740.0),
    );
    Window::new("scan_modal")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .fixed_size(size)
        .frame(egui::Frame::none())
        .show(ctx, |ui| {
            let rect = Rect::from_min_size(ui.max_rect().min, size);
            let idx = ui.painter().add(Shape::Noop);
            ui.set_clip_rect(rect);
            ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
                ui.set_min_size(size);
                egui::Frame::none()
                    .inner_margin(egui::Margin::symmetric(20.0, 14.0))
                    .show(ui, |ui| {
                        ui.set_width(size.x - 40.0);
                        ui.set_height(size.y - 28.0);
                        add(ui);
                    });
            });
            ui.painter().set(
                idx,
                Shape::Vec(glass_shapes(rect, Material::Popup, false, 18.0)),
            );
        });
}

// ───────────────────────── header ─────────────────────────

pub fn modal_header(ui: &mut Ui, status: ModalStatus) -> Option<ModalAction> {
    let mut act = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        // drive icon tile
        let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
        let p = ui.painter();
        p.rect(
            r,
            Rounding::same(9.0),
            with_a(lg::ACCENT_CYAN, 30),
            Stroke::new(1.2, with_a(lg::ACCENT_CYAN, 170)),
        );
        p.rect_stroke(
            Rect::from_center_size(r.center(), vec2(15.0, 11.0)),
            Rounding::same(3.0),
            Stroke::new(1.4, lg::TEXT_PRIMARY),
        );
        p.circle_filled(r.center() + vec2(4.0, 2.5), 1.4, lg::ACCENT_CYAN);

        ui.label(
            RichText::new("DiskLENS Active Scan")
                .size(15.0)
                .strong()
                .color(lg::TEXT_PRIMARY),
        );
        match status {
            ModalStatus::Live => status_pill(ui, "Live telemetry", lg::ACCENT_EMERALD, true),
            ModalStatus::Paused => status_pill(ui, "Paused", lg::ACCENT_AMBER, false),
        };

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(ui, 30.0, |p, r, ink| {
                let c = r.center();
                p.line_segment(
                    [c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)],
                    Stroke::new(1.6, ink),
                );
                p.line_segment(
                    [c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)],
                    Stroke::new(1.6, ink),
                );
            })
            .on_hover_text("Close")
            .clicked()
            {
                act = Some(ModalAction::Close);
            }
            if icon_button(ui, 30.0, |p, r, ink| {
                let c = r.center();
                p.line_segment(
                    [c + vec2(-6.0, 0.0), c + vec2(6.0, 0.0)],
                    Stroke::new(1.6, ink),
                );
            })
            .on_hover_text("Minimize to status bar")
            .clicked()
            {
                act = Some(ModalAction::Minimize);
            }
        });
    });
    ui.add_space(10.0);
    hairline(ui, 0.0);
    ui.add_space(12.0);
    act
}

/// Title row: "Scanning your drive" + Pause/Cancel.
pub fn modal_title_row(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    paused: bool,
) -> Option<ModalAction> {
    let mut act = None;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .size(24.0)
                    .strong()
                    .color(lg::TEXT_PRIMARY),
            );
            ui.label(RichText::new(subtitle).size(13.0).color(lg::TEXT_SECONDARY));
        });
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if glass_button(ui, "Cancel scan", Tone::Danger).clicked() {
                act = Some(ModalAction::Cancel);
            }
            if glass_button(
                ui,
                if paused { "Resume scan" } else { "Pause scan" },
                if paused { Tone::Primary } else { Tone::Neutral },
            )
            .clicked()
            {
                act = Some(ModalAction::TogglePause);
            }
        });
    });
    ui.add_space(12.0);
    act
}

/// Soft fade where scrolled content passes under the sticky header. Call right after the ScrollArea.
pub fn scroll_fade_top(ui: &Ui, scroll_rect: Rect) {
    let h = 18.0;
    let top = rgbau(18, 30, 58, 250);
    let mut m = Mesh::default();
    let r = Rect::from_min_size(scroll_rect.min, vec2(scroll_rect.width(), h));
    let v = |pos, color| Vertex {
        pos,
        uv: WHITE_UV,
        color,
    };
    m.vertices.push(v(r.left_top(), top));
    m.vertices.push(v(r.right_top(), top));
    m.vertices.push(v(r.right_bottom(), Color32::TRANSPARENT));
    m.vertices.push(v(r.left_bottom(), Color32::TRANSPARENT));
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    ui.painter().add(Shape::mesh(m));
}

/// Convenience: sticky-header-friendly scroll body.
pub fn modal_scroll_body(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let rect = ui.available_rect_before_wrap();
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(6.0);
            add(ui);
            ui.add_space(8.0);
        });
    scroll_fade_top(ui, rect);
}

// ───────────────────────── progress card ─────────────────────────

pub struct ScanProgressView<'a> {
    pub target: &'a str,
    pub current_path: &'a str,
    pub frac: f32,           // 0..=1
    pub left_text: &'a str,  // "2.9% · 2.98 GB scanned of 102.40 GB target used"
    pub right_text: &'a str, // "~2m 20s remaining · live"
    pub paused: bool,
    pub tiles: [(&'a str, String); 4], // SPACE SCANNED / FILES / FOLDERS / ELAPSED (already formatted)
}

pub fn scan_progress_card(ui: &mut Ui, v: &ScanProgressView) -> Option<ModalAction> {
    let mut act = None;
    glass_card(ui, Material::Elevated, 18.0, |ui| {
        ui.horizontal(|ui| {
            ui.label(card_title("Scan progress"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if v.paused {
                    status_pill(ui, "Paused", lg::ACCENT_AMBER, false);
                } else {
                    status_pill(ui, "Live", lg::ACCENT_EMERALD, true);
                }
            });
        });
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new("Target").size(12.5).color(lg::TEXT_MUTED));
            ui.label(
                RichText::new(v.target)
                    .monospace()
                    .size(12.5)
                    .color(lg::TEXT_PRIMARY),
            );
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Currently scanning")
                    .size(12.5)
                    .color(lg::TEXT_MUTED),
            );
            let w = (ui.available_width() - 76.0).max(80.0);
            ellipsis_label(
                ui,
                v.current_path,
                w,
                FontId::monospace(12.0),
                lg::TEXT_SECONDARY,
            );
            if glass_button(ui, "Copy", Tone::Neutral).clicked() {
                act = Some(ModalAction::CopyPath);
            }
        });
        ui.add_space(10.0);

        let (c0, c1) = if v.paused {
            (lg::ACCENT_AMBER, lg::ACCENT_AMBER)
        } else {
            (lg::ACCENT_CYAN, lg::ACCENT_VIOLET)
        };
        glow_progress(ui, v.frac, 10.0, c0, c1);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(caption(v.left_text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(caption(v.right_text));
            });
        });
        ui.add_space(12.0);

        ui.columns(4, |cols| {
            for (i, (label, value)) in v.tiles.iter().enumerate() {
                stat_tile(&mut cols[i], label, value);
            }
        });
    });
    act
}

pub fn stat_tile(ui: &mut Ui, label: &str, value: &str) {
    glass_card(ui, Material::Inset, 12.0, |ui| {
        ui.label(eyebrow(label, lg::TEXT_MUTED));
        ui.add_space(2.0);
        ui.label(
            RichText::new(value)
                .monospace()
                .size(19.0)
                .color(lg::TEXT_PRIMARY),
        );
    });
}

// ───────────────────────── cards & rows ─────────────────────────

/// Titled secondary card (Skipped locations, Scanning activity, Drive details, ...).
pub fn info_card<R>(
    ui: &mut Ui,
    title: &str,
    subtitle: Option<&str>,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    glass_card(ui, Material::Primary, 16.0, |ui| {
        ui.label(card_title(title));
        if let Some(s) = subtitle {
            ui.label(caption(s));
        }
        ui.add_space(10.0);
        add(ui)
    })
    .inner
}

/// "/home/user/src/..." row with folder glyph and right-aligned relative time. Full path on hover.
pub fn activity_row(ui: &mut Ui, path: &str, when: &str) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, Rounding::same(6.0), rgbau(57, 123, 255, 30));
    }
    // folder glyph
    let g = Rect::from_center_size(pos2(rect.left() + 12.0, rect.center().y), vec2(11.0, 8.0));
    p.rect(
        g,
        Rounding::same(2.0),
        with_a(lg::ACCENT_BLUE, 60),
        Stroke::new(1.0, lg::ACCENT_BLUE),
    );
    p.text(
        pos2(rect.right() - 8.0, rect.center().y),
        Align2::RIGHT_CENTER,
        when,
        FontId::monospace(11.0),
        lg::TEXT_MUTED,
    );

    let w = rect.width() - 24.0 - 70.0;
    let mut child = ui.child_ui(
        Rect::from_min_size(pos2(rect.left() + 26.0, rect.top()), vec2(w, rect.height())),
        Layout::left_to_right(Align::Center),
        None,
    );
    ellipsis_label(
        &mut child,
        path,
        w,
        FontId::monospace(11.5),
        lg::TEXT_SECONDARY,
    );
    resp.on_hover_text(path);
}

/// Label ... value row used in "Drive details".
pub fn kv_row(ui: &mut Ui, k: &str, v: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(k).size(12.5).color(lg::TEXT_MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(v)
                    .monospace()
                    .size(12.5)
                    .color(lg::TEXT_PRIMARY),
            );
        });
    });
}

/// Capacity bar: turns amber >= 80 %, red >= 95 %.
pub fn capacity_bar(ui: &mut Ui, used_frac: f32, left: &str, right: &str) {
    let c = if used_frac >= 0.95 {
        lg::ACCENT_RED
    } else if used_frac >= 0.80 {
        lg::ACCENT_AMBER
    } else {
        lg::ACCENT_CYAN
    };
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Capacity used")
                .size(12.5)
                .color(lg::TEXT_MUTED),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{:.1}%", used_frac * 100.0))
                    .monospace()
                    .size(12.5)
                    .color(c),
            );
        });
    });
    ui.add_space(4.0);
    glow_progress(ui, used_frac, 8.0, with_a(c, 200), c);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(caption(left));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(caption(right));
        });
    });
}

/// "After the scan" navigation tile.
pub fn nav_tile(ui: &mut Ui, title: &str, subtitle: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
    let shapes = glass_shapes(rect, Material::Elevated, resp.hovered(), 10.0);
    let p = ui.painter();
    p.extend(shapes);
    p.text(
        pos2(rect.left() + 14.0, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(13.0),
        lg::TEXT_PRIMARY,
    );
    p.text(
        pos2(rect.left() + 14.0, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        subtitle,
        FontId::proportional(11.0),
        lg::TEXT_MUTED,
    );
    let c = pos2(rect.right() - 16.0, rect.center().y);
    let k = if resp.hovered() {
        lg::ACCENT_CYAN
    } else {
        lg::TEXT_MUTED
    };
    p.line_segment(
        [c + vec2(-2.5, -4.0), c + vec2(1.5, 0.0)],
        Stroke::new(1.6, k),
    );
    p.line_segment(
        [c + vec2(1.5, 0.0), c + vec2(-2.5, 4.0)],
        Stroke::new(1.6, k),
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
