use crate::app::ActiveTab;
use crate::models::FileNode;
use crate::theme::AppTheme;
use eframe::egui::{self, Color32, Pos2, RichText, Ui, Vec2};
use std::path::PathBuf;

#[allow(dead_code)]
pub struct HeaderProps<'a> {
    pub active_tab: &'a mut ActiveTab,
    pub is_scanning: bool,
    pub scanned_root: &'a Option<Box<FileNode>>,
    pub current_path: Option<&'a PathBuf>,
    pub on_navigate_path: Option<&'a mut dyn FnMut(PathBuf)>,
    pub dark_mode: bool,
    pub search_query: &'a mut String,
    pub one_filesystem: bool,
    pub permission_errors: usize,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub on_go_back: &'a mut dyn FnMut(),
    pub on_go_forward: &'a mut dyn FnMut(),
    pub on_refresh_storage: &'a mut dyn FnMut(),
    pub on_rescan: &'a mut dyn FnMut(PathBuf),
    pub on_reset_to_all_drives: &'a mut dyn FnMut(),
    pub on_toggle_one_fs: &'a mut dyn FnMut(),
    pub on_elevate_pkexec: &'a mut dyn FnMut(),
    pub on_export: &'a mut dyn FnMut(bool), // true = json, false = csv
    pub on_open_mounts: &'a mut dyn FnMut(),
    pub on_open_logs: &'a mut dyn FnMut(),
    pub on_open_docs: &'a mut dyn FnMut(),
    pub on_open_dir_picker: &'a mut dyn FnMut(),
    pub on_open_settings: &'a mut dyn FnMut(),
    pub on_open_command_palette: &'a mut dyn FnMut(),
}

pub fn render_header(ui: &mut Ui, props: HeaderProps) {
    let t = AppTheme::tokens(props.dark_mode);
    let available_w = ui.available_width();
    let is_compact = available_w < 720.0;

    ui.vertical(|ui| {
        // Top Application Bar (Brand, Breadcrumbs, Search, Actions)
        let header_bar_rect = ui.available_rect_before_wrap();
        let mut left_max_x = header_bar_rect.left();
        let mut right_min_x = header_bar_rect.right();

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(7.0, 0.0);

            // Optional subtle path breadcrumb only when deeply inspecting a scanned folder
            if let Some(root) = props.scanned_root {
                if let Some(curr_p) = props.current_path {
                    if curr_p != &root.path && !is_compact && available_w > 1100.0 {
                        let leaf_name = curr_p
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| curr_p.display().to_string());
                        ui.separator();
                        ui.label(RichText::new(format!("📁 {}", leaf_name)).size(11.0).color(t.text_secondary));
                    }
                }
            }

            // Record left-side boundary
            left_max_x = ui.min_rect().right();

            // Right-aligned Action Controls
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // 1. Smart More Options Menu (custom vector-painted 3 dots, never tofu)
                let menu_resp = ui.menu_button("   ", |ui| {
                    ui.set_min_width(200.0);

                    ui.label(
                        RichText::new("EXPORT & REPORTS")
                            .size(9.5)
                            .color(t.text_muted)
                            .strong(),
                    );
                    if ui.button("📊 Export Space Hogs (CSV)").clicked() {
                        (props.on_export)(false);
                        ui.close_menu();
                    }
                    if ui.button("📄 Export Scan Report (JSON)").clicked() {
                        (props.on_export)(true);
                        ui.close_menu();
                    }
                });
                let m_rect = menu_resp.response.rect;
                let is_m_hover = menu_resp.response.hovered();
                let dot_col = if is_m_hover { t.accent } else { t.text };
                let cx = m_rect.center().x;
                let cy = m_rect.center().y;
                ui.painter()
                    .circle_filled(egui::Pos2::new(cx, cy - 4.5), 1.6, dot_col);
                ui.painter()
                    .circle_filled(egui::Pos2::new(cx, cy), 1.6, dot_col);
                ui.painter()
                    .circle_filled(egui::Pos2::new(cx, cy + 4.5), 1.6, dot_col);
                menu_resp
                    .response
                    .on_hover_text("Export scan data and reports");

                // 5. Linux Mount Boundary Control: -xdev / One Filesystem toggle in rounded pill wrapper
                let xdev_label = if props.one_filesystem { "⛉ xdev: ON" } else { "⛉ xdev: OFF" };
                let xdev_col = if props.one_filesystem { t.success } else { t.text_muted };
                let xdev_bg = if props.one_filesystem { t.success.gamma_multiply(0.15) } else { t.bg_surface };
                let xdev_btn = ui.add(
                    egui::Button::new(RichText::new(xdev_label).size(10.0).monospace().color(xdev_col))
                        .fill(xdev_bg)
                        .stroke(egui::Stroke::new(1.0_f32, if props.one_filesystem { t.success } else { t.border }))
                        .rounding(12.0_f32)
                        .min_size(Vec2::new(82.0, 22.0)),
                ).on_hover_text("Mount Boundary Control (-xdev): When ON, restricts scan traversal to the same device/filesystem. Click to toggle.");
                if xdev_btn.clicked() {
                    (props.on_toggle_one_fs)();
                }

                // 6. Refresh / Rescan Button in rounded pill wrapper
                if let Some(root) = props.scanned_root {
                    let rescan_btn = ui.add_enabled(
                        !props.is_scanning,
                        egui::Button::new(RichText::new("🔄 Rescan").size(10.5))
                            .fill(t.bg_elevated)
                            .stroke(egui::Stroke::new(1.0_f32, t.border))
                            .rounding(12.0_f32)
                            .min_size(Vec2::new(76.0, 22.0)),
                    ).on_hover_text("Rescan current storage target (R)");

                    if rescan_btn.clicked() {
                        (props.on_rescan)(root.path.clone());
                    }

                    let reset_btn = ui.add_enabled(
                        !props.is_scanning,
                        egui::Button::new(
                            RichText::new("✕ Reset to All Drives")
                                .size(10.5)
                                .color(Color32::from_rgb(56, 189, 248)),
                        )
                        .fill(t.bg_elevated)
                        .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(56, 189, 248).gamma_multiply(0.4)))
                        .rounding(12.0_f32)
                        .min_size(Vec2::new(132.0, 22.0)),
                    ).on_hover_text("Clear active scan and return to global system drives overview");

                    if reset_btn.hovered() {
                        ui.output_mut(|o| o.cursor_icon = egui::CursorIcon::PointingHand);
                    }
                    if reset_btn.clicked() {
                        (props.on_reset_to_all_drives)();
                    }
                } else {
                    let refresh_btn = ui.add(
                        egui::Button::new(RichText::new("🔄 Refresh").size(10.5))
                            .fill(t.bg_elevated)
                            .stroke(egui::Stroke::new(1.0_f32, t.border))
                            .rounding(12.0_f32)
                            .min_size(Vec2::new(76.0, 22.0)),
                    ).on_hover_text("Refresh storage mounts");
                    if refresh_btn.clicked() {
                        (props.on_refresh_storage)();
                    }
                }

                // 7. Command Palette (Ctrl+K) trigger button styled with bg-slate-900/80 and rounded pill border
                let cmd_btn = ui.add(
                    egui::Button::new(
                        RichText::new("🔍 Search & Commands (Ctrl+K)")
                            .size(11.0)
                            .color(Color32::from_rgb(148, 163, 184)),
                    )
                    .fill(Color32::from_rgba_unmultiplied(15, 23, 42, 204)) // bg-slate-900/80
                    .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(51, 65, 85)))
                    .rounding(14.0_f32)
                    .min_size(Vec2::new(196.0, 24.0)),
                );
                right_min_x = cmd_btn.rect.left();
                if cmd_btn.clicked() {
                    (props.on_open_command_palette)();
                }
            });
        });

        // Cleanly center window title "DiskLENS - Disk Space Analyzer" only if there is ample clearance
        let title_text = "DiskLENS - Disk Space Analyzer";
        let font_title = egui::FontId::proportional(12.5);
        let title_galley = ui.painter().layout_no_wrap(title_text.to_string(), font_title, Color32::from_rgb(148, 163, 184));
        let title_w = title_galley.size().x;
        let bar_rect = ui.min_rect();
        let center_x = header_bar_rect.center().x;
        let center_y = bar_rect.center().y;

        let has_clearance = (center_x - title_w * 0.5 > left_max_x + 24.0)
            && (center_x + title_w * 0.5 < right_min_x - 24.0);

        if !is_compact && has_clearance {
            ui.painter().galley(
                Pos2::new(center_x - title_w * 0.5, center_y - title_galley.size().y * 0.5),
                title_galley,
                Color32::from_rgb(148, 163, 184),
            );
        }
    });
}
