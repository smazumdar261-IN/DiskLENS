//! src/ui/topbar_menu.rs
//!
//! Replaces the top-right "refresh | moon | ⋮" cluster logic for the ⋮ menu.
//!  * Day/night switcher is gone: dark glass is the only theme.
//!  * Settings / About are NOT in this menu (they already live in the sidebar footer).
//!  * Four actions remain, redesigned as glass rows.

use crate::theme::liquid_glass as lg;
use crate::ui::glass_kit::{glass_card, hairline, rgbau, with_a, Material};
use egui::{
    pos2, vec2, Align2, Area, Color32, FontId, Id, Key, Order, Rect, Response, Rounding, Sense,
    Stroke, Ui,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuAction {
    SelectFolder,
    ElevateRoot,
    ExportJson,
}

/// One menu row. `switch = Some(on)` draws an orange toggle on the right instead of a plain row.
fn row(ui: &mut Ui, icon: &str, label: &str, switch: Option<bool>) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect(
            rect.shrink2(vec2(2.0, 1.0)),
            Rounding::same(8.0),
            rgbau(255, 255, 255, 18),
            Stroke::new(1.0, with_a(lg::ACCENT_ORANGE, 100)),
        );
    }
    // icon well
    let well = Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), vec2(24.0, 24.0));
    p.rect_filled(well, Rounding::same(6.0), rgbau(255, 255, 255, 12));
    p.text(
        well.center(),
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(13.0),
        lg::TEXT_SECONDARY,
    );

    p.text(
        pos2(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        lg::TEXT_PRIMARY,
    );

    if let Some(on) = switch {
        let sw =
            Rect::from_center_size(pos2(rect.right() - 26.0, rect.center().y), vec2(32.0, 18.0));
        let track = if on {
            with_a(lg::ACCENT_ORANGE, 230)
        } else {
            rgbau(255, 255, 255, 35)
        };
        p.rect_filled(sw, Rounding::same(9.0), track);
        let kx = if on {
            sw.right() - 9.0
        } else {
            sw.left() + 9.0
        };
        p.circle_filled(pos2(kx, sw.center().y), 6.5, Color32::WHITE);
    }
    resp
}

/// Draws the kebab menu anchored under `btn`.
/// `stay_on_fs` is the "Stay on one filesystem (xdev)" setting; toggles in place without dismissing the menu.
pub fn kebab_menu_at(ui: &mut Ui, btn: Rect, stay_on_fs: &mut bool) -> Option<MenuAction> {
    let id = Id::new("disklens_kebab_menu");
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);

    // trigger
    let resp = ui
        .interact(btn, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("More actions");
    let hot = open || resp.hovered();
    let p = ui.painter();
    p.rect(
        btn,
        Rounding::same(8.0),
        if hot {
            rgbau(255, 255, 255, 20)
        } else {
            Color32::TRANSPARENT
        },
        Stroke::new(
            1.0,
            if open {
                with_a(lg::ACCENT_ORANGE, 180)
            } else if hot {
                rgbau(255, 255, 255, 30)
            } else {
                Color32::TRANSPARENT
            },
        ),
    );
    for dy in [-5.5_f32, 0.0, 5.5] {
        p.circle_filled(
            btn.center() + vec2(0.0, dy),
            1.8,
            if hot {
                Color32::WHITE
            } else {
                Color32::from_gray(185)
            },
        );
    }
    let toggled_now = resp.clicked();
    if toggled_now {
        open = !open;
    }

    let mut action = None;
    if open {
        const W: f32 = 280.0;
        let left = (btn.right() - W).max(ui.ctx().screen_rect().left() + 10.0);
        let pos = pos2(left, btn.bottom() + 6.0);
        let area = Area::new(id.with("area"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ui.ctx(), |ui| {
                ui.set_width(W);
                glass_card(ui, Material::Popup, 10.0, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;

                    if row(ui, "⛁", "Stay on one filesystem (xdev)", Some(*stay_on_fs)).clicked()
                    {
                        *stay_on_fs = !*stay_on_fs; // toggle in place, keep the menu open
                    }
                    ui.add_space(4.0);
                    hairline(ui, 6.0);
                    ui.add_space(4.0);

                    if row(ui, "📂", "Select Folder to Scan…", None).clicked() {
                        action = Some(MenuAction::SelectFolder);
                    }
                    if row(ui, "🛡", "Elevate to Root (pkexec)", None).clicked() {
                        action = Some(MenuAction::ElevateRoot);
                    }
                    if row(ui, "⇪", "Export JSON Report", None).clicked() {
                        action = Some(MenuAction::ExportJson);
                    }

                    ui.add_space(4.0);
                    hairline(ui, 6.0);
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.label(crate::ui::glass_kit::caption(concat!(
                            "DiskLENS ",
                            env!("CARGO_PKG_VERSION")
                        )));
                    });
                });
            });

        let esc = ui.input(|i| i.key_pressed(Key::Escape));
        let outside_click = ui.input(|i| i.pointer.any_click())
            && !toggled_now
            && ui.input(|i| i.pointer.interact_pos()).map_or(false, |p| {
                !area.response.rect.contains(p) && !btn.contains(p)
            });
        if action.is_some() || esc || outside_click {
            open = false;
        }
    }
    ui.data_mut(|d| d.insert_temp(id, open));
    action
}

/// Convenience wrapper allocating a 32x32 button
#[allow(dead_code)]
pub fn kebab_menu(ui: &mut Ui, stay_on_fs: &mut bool) -> Option<MenuAction> {
    let (btn, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    kebab_menu_at(ui, btn, stay_on_fs)
}
