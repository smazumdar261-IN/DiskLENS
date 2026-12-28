use crate::app::ActiveTab;
use crate::theme::AppTheme;
use crate::ui::storage_view::{draw_neon_document, draw_neon_folder};
use eframe::egui::{self, Color32, CursorIcon, Margin, Pos2, RichText, Sense, Stroke, Ui, Vec2};
use std::path::PathBuf;

pub fn render_empty_scan_view(
    ui: &mut Ui,
    tab: ActiveTab,
    path_input: &mut String,
    dark_mode: bool,
    on_start_scan: &mut dyn FnMut(PathBuf),
    on_return_home: &mut dyn FnMut(),
) {
    let t = AppTheme::tokens(dark_mode);

    let (title, subtitle, icon_kind) = match tab {
        ActiveTab::Overview => (
            "Overview Explorer",
            "No storage target analyzed yet. Scan a directory to inspect folder hierarchies, file distributions, and space hogs.",
            0,
        ),
        ActiveTab::Treemap => (
            "Visual Treemap Explorer",
            "Treemap visualizer requires completed filesystem indexing. Scan a folder to generate an interactive, zoomable space map.",
            1,
        ),
        ActiveTab::DirectoryTree => (
            "Directory Hierarchy Tree",
            "Explore recursive directory sizes and structures. Run a scan to build the directory tree.",
            0,
        ),
        ActiveTab::LargestFiles => (
            "Top Largest Files",
            "Identify the heaviest files consuming your disk space. Launch a scan to reveal disk hogs.",
            2,
        ),
        ActiveTab::Categories => (
            "Category Breakdown",
            "Inspect files organized by category (Videos, Documents, Archives, VMs, Code). Start a scan to view category metrics.",
            0,
        ),
        _ => (
            "Storage Analysis Ready",
            "No filesystem analysis active. Choose a target directory to begin indexing.",
            0,
        ),
    };

    ui.vertical_centered(|ui| {
        ui.add_space(48.0_f32);

        let card_w = (ui.available_width() - 48.0_f32).clamp(320.0, 580.0);

        egui::Frame::none()
            .fill(t.bg_elevated)
            .rounding(12.0_f32)
            .stroke(Stroke::new(1.0_f32, t.border))
            .inner_margin(Margin::same(28.0))
            .show(ui, |ui| {
                ui.set_max_width(card_w);
                ui.vertical_centered(|ui| {
                    // 1. Neon Icon Badge (52x52)
                    let badge_size = 52.0_f32;
                    let (badge_rect, _) =
                        ui.allocate_exact_size(Vec2::new(badge_size, badge_size), Sense::hover());
                    ui.painter()
                        .rect_filled(badge_rect, 12.0_f32, Color32::from_rgb(18, 25, 43));
                    ui.painter().rect_stroke(
                        badge_rect,
                        12.0_f32,
                        Stroke::new(1.2_f32, Color32::from_rgb(0, 163, 255)),
                    );

                    let icon_inner = badge_rect.shrink(10.0);
                    match icon_kind {
                        1 => draw_neon_document(
                            ui.painter(),
                            icon_inner,
                            Color32::from_rgb(0, 163, 255),
                        ),
                        2 => draw_neon_folder(
                            ui.painter(),
                            icon_inner,
                            Color32::from_rgb(0, 163, 255),
                        ),
                        _ => draw_neon_folder(
                            ui.painter(),
                            icon_inner,
                            Color32::from_rgb(0, 163, 255),
                        ),
                    }

                    ui.add_space(16.0);

                    // 2. View Title
                    ui.label(
                        RichText::new(title)
                            .size(19.0)
                            .strong()
                            .color(Color32::WHITE),
                    );

                    ui.add_space(6.0);

                    // 3. Subtitle description
                    ui.label(
                        RichText::new(subtitle)
                            .size(12.0)
                            .color(Color32::from_rgb(148, 163, 184)),
                    );

                    ui.add_space(24.0);

                    // 4. Primary & Secondary CTA Buttons
                    let home_str = std::env::var("HOME").unwrap_or_else(|_| "/home".to_string());
                    let home_path = PathBuf::from(&home_str);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;

                        // Primary Blue Action: Scan Home Folder
                        let scan_home_btn = egui::Button::new(
                            RichText::new("▶ Quick Scan Home (~)")
                                .size(12.5)
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(Color32::from_rgb(37, 99, 235))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(59, 130, 246)))
                        .rounding(8.0_f32);

                        if ui.add_sized([190.0, 38.0], scan_home_btn).clicked() {
                            *path_input = home_path.display().to_string();
                            on_start_scan(home_path.clone());
                        }

                        // Secondary Action: Choose Folder...
                        let browse_btn = egui::Button::new(
                            RichText::new("📂 Choose Folder...")
                                .size(12.0)
                                .color(Color32::from_rgb(226, 232, 240)),
                        )
                        .fill(Color32::from_rgb(26, 36, 59))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(51, 65, 85)))
                        .rounding(8.0_f32);

                        if ui.add_sized([150.0, 38.0], browse_btn).clicked() {
                            if let Some(folder) = rfd::FileDialog::new()
                                .set_directory(&home_path)
                                .pick_folder()
                            {
                                *path_input = folder.display().to_string();
                                on_start_scan(folder);
                            }
                        }
                    });

                    ui.add_space(24.0);

                    // 5. Divider with label: Or analyze a quick target
                    let div_w = (card_w - 56.0).max(200.0);
                    let (sep_rect, _) =
                        ui.allocate_exact_size(Vec2::new(div_w, 1.0), Sense::hover());
                    ui.painter().line_segment(
                        [
                            Pos2::new(sep_rect.min.x, sep_rect.center().y),
                            Pos2::new(sep_rect.max.x, sep_rect.center().y),
                        ],
                        Stroke::new(1.0_f32, Color32::from_rgb(30, 41, 59)),
                    );

                    ui.add_space(12.0);

                    ui.label(
                        RichText::new("OR ANALYZE A QUICK CATEGORY TARGET")
                            .size(9.5)
                            .strong()
                            .color(Color32::from_rgb(100, 116, 139)),
                    );

                    ui.add_space(10.0);

                    // Category chips
                    let chips = [
                        ("Downloads", home_path.join("Downloads")),
                        ("Videos", home_path.join("Videos")),
                        ("Pictures", home_path.join("Pictures")),
                        ("Documents", home_path.join("Documents")),
                        ("Projects", home_path.join("Projects")),
                    ];

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;

                        for (name, path) in chips {
                            let chip_btn = egui::Button::new(
                                RichText::new(name)
                                    .size(11.0)
                                    .color(Color32::from_rgb(203, 213, 225)),
                            )
                            .fill(Color32::from_rgb(20, 28, 46))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 50, 77)))
                            .rounding(6.0_f32);

                            let resp = ui.add_sized([84.0, 28.0], chip_btn);
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if resp.clicked() {
                                let target = if path.exists() {
                                    path
                                } else {
                                    home_path.clone()
                                };
                                *path_input = target.display().to_string();
                                on_start_scan(target);
                            }
                        }
                    });

                    ui.add_space(24.0);

                    // 6. Return to Storage Home
                    let back_btn = egui::Button::new(
                        RichText::new("← Return to Storage Home")
                            .size(11.5)
                            .color(Color32::from_rgb(148, 163, 184)),
                    )
                    .fill(Color32::TRANSPARENT);

                    if ui
                        .add(back_btn)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        on_return_home();
                    }
                });
            });
    });
}
