use crate::metadata::METADATA;
use crate::theme::AppTheme;
use eframe::egui::{
    self, Color32, CursorIcon, Margin, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2, Window,
};
use std::sync::OnceLock;

static NEON_DISKSCAPE_IMAGE: OnceLock<egui::ColorImage> = OnceLock::new();

pub fn get_neon_diskscape_image() -> &'static egui::ColorImage {
    NEON_DISKSCAPE_IMAGE.get_or_init(|| {
        let bytes = include_bytes!("../../assets/neon_diskscape.png");
        let mut image =
            image::load_from_memory(bytes).expect("Failed to decode neon diskscape asset");
        if image.width() > 2048 || image.height() > 2048 {
            image = image.resize(2048, 2048, image::imageops::FilterType::Triangle);
        }
        let size = [image.width() as usize, image.height() as usize];
        let rgba = image.to_rgba8();
        egui::ColorImage::from_rgba_unmultiplied(size, &rgba)
    })
}

fn get_neon_diskscape_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let texture_id = egui::Id::new("disklens_about_neon_diskscape_texture");
    if let Some(handle) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(texture_id)) {
        return handle;
    }
    let color_image = get_neon_diskscape_image().clone();
    let handle = ctx.load_texture(
        "about_hero_neon_diskscape",
        color_image,
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(texture_id, handle.clone()));
    handle
}

/// Builds responsive cover-fit textured mesh and text legibility gradient overlay.
fn build_hero_background_shapes(
    texture: &egui::TextureHandle,
    hero_rect: Rect,
    dark_mode: bool,
) -> Vec<egui::Shape> {
    let mut shapes = Vec::with_capacity(4);

    let card_w = hero_rect.width();
    let card_h = hero_rect.height();
    if card_w <= 10.0 || card_h <= 10.0 {
        return shapes;
    }

    let img_w = 2048.0_f32;
    let img_h = 682.0_f32;

    // Aspect-ratio-preserving responsive cover-style fit:
    // Scale ensures both width and height fill the card completely without distortion
    let scale = (card_w / img_w).max(card_h / img_h);
    let rendered_w = img_w * scale;
    let rendered_h = img_h * scale;

    // Horizontally anchor to the right edge (focal point with drive platter & neon folders)
    let x_max = hero_rect.max.x;
    let x_min = x_max - rendered_w;

    // Vertically center within the card
    let y_center = hero_rect.center().y;
    let y_min = y_center - (rendered_h / 2.0_f32);
    let y_max = y_min + rendered_h;

    let dest_rect = Rect::from_min_max(Pos2::new(x_min, y_min), Pos2::new(x_max, y_max));

    // Calculate the visible rectangle inside hero_rect
    let visible_rect = dest_rect.intersect(hero_rect);

    if visible_rect.is_positive() {
        // Precise UV coordinates mapping to the cropped visible rectangle
        let u_min = ((visible_rect.min.x - dest_rect.min.x) / dest_rect.width()).clamp(0.0, 1.0);
        let u_max = ((visible_rect.max.x - dest_rect.min.x) / dest_rect.width()).clamp(0.0, 1.0);
        let v_min = ((visible_rect.min.y - dest_rect.min.y) / dest_rect.height()).clamp(0.0, 1.0);
        let v_max = ((visible_rect.max.y - dest_rect.min.y) / dest_rect.height()).clamp(0.0, 1.0);

        let uv_rect = Rect::from_min_max(Pos2::new(u_min, v_min), Pos2::new(u_max, v_max));

        let mut img_mesh = egui::Mesh::with_texture(texture.id());
        img_mesh.add_rect_with_uv(visible_rect, uv_rect, Color32::WHITE);
        shapes.push(egui::Shape::mesh(img_mesh));
    }

    // High-contrast legibility gradient overlay on the left side
    // Ensures title, version badge, description, and buttons remain crisp and readable
    let base_dark = if dark_mode {
        Color32::from_rgb(11, 17, 33) // Deep navy matching card background
    } else {
        Color32::from_rgb(241, 245, 249)
    };

    let solid_w = if card_w < 600.0 {
        (card_w * 0.40).min(320.0)
    } else {
        (card_w * 0.35).min(420.0)
    };

    let fade_w = if card_w < 600.0 {
        (card_w - solid_w).max(40.0)
    } else {
        (card_w * 0.35).min(360.0)
    };

    let solid_end_x = hero_rect.min.x + solid_w;
    let fade_end_x = (solid_end_x + fade_w).min(hero_rect.max.x);

    // Far left solid backing
    if solid_w > 0.0 {
        let solid_rect = Rect::from_min_max(hero_rect.min, Pos2::new(solid_end_x, hero_rect.max.y));
        shapes.push(egui::Shape::rect_filled(solid_rect, 0.0_f32, base_dark));
    }

    // Gradient transition mesh
    if fade_end_x > solid_end_x {
        let mut grad_mesh = egui::Mesh::default();
        let col_solid = base_dark;
        let col_transparent = Color32::from_rgba_premultiplied(0, 0, 0, 0);

        let p0 = Pos2::new(solid_end_x, hero_rect.min.y);
        let p1 = Pos2::new(solid_end_x, hero_rect.max.y);
        let p2 = Pos2::new(fade_end_x, hero_rect.min.y);
        let p3 = Pos2::new(fade_end_x, hero_rect.max.y);

        grad_mesh.vertices.push(egui::epaint::Vertex {
            pos: p0,
            uv: Pos2::ZERO,
            color: col_solid,
        });
        grad_mesh.vertices.push(egui::epaint::Vertex {
            pos: p1,
            uv: Pos2::ZERO,
            color: col_solid,
        });
        grad_mesh.vertices.push(egui::epaint::Vertex {
            pos: p2,
            uv: Pos2::ZERO,
            color: col_transparent,
        });
        grad_mesh.vertices.push(egui::epaint::Vertex {
            pos: p3,
            uv: Pos2::ZERO,
            color: col_transparent,
        });

        grad_mesh.indices.extend_from_slice(&[0, 1, 2, 2, 1, 3]);
        shapes.push(egui::Shape::mesh(grad_mesh));
    }

    shapes
}

/// Vector GitHub silhouette drawing that renders identically across all Linux desktop systems.
pub fn draw_github_icon(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    fg_color: Color32,
    bg_color: Color32,
) {
    let r = size * 0.44_f32;
    painter.circle_filled(center, r, fg_color);

    let ear_h = size * 0.22_f32;
    // Left ear
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x - r * 0.85_f32, center.y - r * 0.25_f32),
            Pos2::new(center.x - r * 0.65_f32, center.y - r * 0.75_f32 - ear_h),
            Pos2::new(center.x - r * 0.20_f32, center.y - r * 0.85_f32),
        ],
        fg_color,
        Stroke::NONE,
    ));
    // Right ear
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x + r * 0.20_f32, center.y - r * 0.85_f32),
            Pos2::new(center.x + r * 0.65_f32, center.y - r * 0.75_f32 - ear_h),
            Pos2::new(center.x + r * 0.85_f32, center.y - r * 0.25_f32),
        ],
        fg_color,
        Stroke::NONE,
    ));

    // Subtle face cutout for the iconic octocat look
    let eye_r = r * 0.20_f32;
    painter.circle_filled(
        Pos2::new(center.x - r * 0.38_f32, center.y + r * 0.12_f32),
        eye_r,
        bg_color,
    );
    painter.circle_filled(
        Pos2::new(center.x + r * 0.38_f32, center.y + r * 0.12_f32),
        eye_r,
        bg_color,
    );
}

pub fn render_docs_view(ui: &mut Ui, dark_mode: bool) {
    let t = AppTheme::tokens(dark_mode);

    // Persistent state in egui memory
    let modal_id = ui.id().with("license_modal_open");
    let mut is_license_open = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(modal_id).unwrap_or(false));

    let toast_id = ui.id().with("docs_toast_msg");
    let mut toast_text: Option<String> = ui.ctx().data_mut(|d| d.get_temp(toast_id));

    let texture = get_neon_diskscape_texture(ui.ctx());

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            let scrollbar_margin = ui.spacing().scroll.bar_width + 14.0_f32;
            let available_w = (ui.available_width() - scrollbar_margin).max(360.0_f32);

            ui.vertical(|ui| {
                ui.set_max_width(available_w);
                ui.add_space(8.0_f32);

                // Section Title: "ABOUT"
                ui.label(
                    RichText::new("ABOUT")
                        .size(11.0_f32)
                        .strong()
                        .color(if dark_mode { Color32::from_rgb(148, 163, 184) } else { Color32::from_rgb(100, 116, 139) }),
                );
                ui.add_space(8.0_f32);

                // ==========================================
                // 1. PRODUCT INTRODUCTION HERO CARD
                // ==========================================
                let hero_bg = if dark_mode { Color32::from_rgb(11, 17, 33) } else { Color32::from_rgb(241, 245, 249) };
                let hero_border = if dark_mode { Color32::from_rgb(30, 41, 59) } else { Color32::from_rgb(226, 232, 240) };

                let hero_frame = egui::Frame::none()
                    .fill(hero_bg)
                    .rounding(10.0_f32)
                    .stroke(Stroke::new(1.0_f32, hero_border))
                    .inner_margin(Margin::same(18.0_f32));

                let mut bg_slot = None;
                let hero_response = hero_frame.show(ui, |ui| {
                    ui.set_width(available_w - 36.0_f32);

                    // Reserve draw slot behind content widgets for background image and gradient overlay
                    let bg_idx = ui.painter().add(egui::Shape::Noop);
                    let painter = ui.painter().clone();
                    bg_slot = Some((painter, bg_idx));

                    // Limit content width so text and buttons never obstruct the glowing neon disk platter
                    let text_limit = (available_w * 0.58_f32).clamp(320.0_f32, 540.0_f32);
                    ui.allocate_ui_with_layout(Vec2::new(text_limit, 0.0_f32), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_max_width(text_limit);

                        ui.horizontal(|ui| {
                            // App Icon Squircle
                            let sq_size = 50.0_f32;
                            let (sq_rect, _) = ui.allocate_exact_size(Vec2::new(sq_size, sq_size), Sense::hover());
                            let brand_blue = Color32::from_rgb(37, 99, 235);
                            ui.painter().rect_filled(sq_rect, 10.0_f32, brand_blue);

                            // Hard drive glyph inside squircle
                            let bc = sq_rect.center();
                            let drive_rect = Rect::from_center_size(bc, Vec2::new(sq_size * 0.58_f32, sq_size * 0.54_f32));
                            ui.painter().rect_stroke(drive_rect, 2.5_f32, Stroke::new(1.6_f32, Color32::WHITE));
                            ui.painter().circle_stroke(Pos2::new(bc.x, bc.y - 1.5_f32), sq_size * 0.16_f32, Stroke::new(1.3_f32, Color32::WHITE));
                            ui.painter().circle_filled(Pos2::new(drive_rect.max.x - 3.5_f32, drive_rect.max.y - 3.5_f32), 1.1_f32, Color32::WHITE);

                            ui.add_space(12.0_f32);

                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(METADATA.app_name)
                                            .size(22.0_f32)
                                            .strong()
                                            .color(if dark_mode { Color32::WHITE } else { Color32::from_rgb(15, 23, 42) }),
                                    );

                                    ui.add_space(8.0_f32);

                                    // Version Badge Pill
                                    let ver_bg = if dark_mode { Color32::from_rgb(23, 37, 84) } else { Color32::from_rgb(224, 231, 255) };
                                    let ver_fg = if dark_mode { Color32::from_rgb(96, 165, 250) } else { Color32::from_rgb(29, 78, 216) };
                                    let (badge_rect, _) = ui.allocate_exact_size(Vec2::new(66.0_f32, 20.0_f32), Sense::hover());
                                    ui.painter().rect_filled(badge_rect, 6.0_f32, ver_bg);
                                    ui.painter().rect_stroke(badge_rect, 6.0_f32, Stroke::new(1.0_f32, ver_fg.gamma_multiply(0.35_f32)));
                                    ui.painter().text(
                                        badge_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        METADATA.version,
                                        egui::FontId::monospace(10.5_f32),
                                        ver_fg,
                                    );
                                });

                                ui.add_space(2.0_f32);
                                ui.label(
                                    RichText::new(METADATA.subtitle)
                                        .size(13.0_f32)
                                        .color(if dark_mode { Color32::from_rgb(148, 163, 184) } else { Color32::from_rgb(100, 116, 139) }),
                                );
                            });
                        });

                        ui.add_space(12.0_f32);

                        // Descriptions
                        ui.label(
                            RichText::new(METADATA.description_primary)
                                .size(12.5_f32)
                                .color(if dark_mode { Color32::from_rgb(226, 232, 240) } else { Color32::from_rgb(30, 41, 59) }),
                        );
                        ui.add_space(2.0_f32);
                        ui.label(
                            RichText::new(METADATA.description_secondary)
                                .size(12.0_f32)
                                .color(if dark_mode { Color32::from_rgb(148, 163, 184) } else { Color32::from_rgb(100, 116, 139) }),
                        );

                        ui.add_space(14.0_f32);

                        // Action Buttons Row: View on GitHub, Documentation, License (GPL-3.0)
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(10.0_f32, 6.0_f32);

                            // 1. View on GitHub (Custom button with vector GitHub logo)
                            let gh_url = METADATA.repository_url;
                            let (gh_rect, gh_resp) = ui.allocate_exact_size(Vec2::new(144.0_f32, 32.0_f32), Sense::click());
                            let btn_bg = if gh_resp.hovered() {
                                Color32::from_rgb(29, 78, 216)
                            } else {
                                Color32::from_rgb(37, 99, 235)
                            };
                            ui.painter().rect_filled(gh_rect, 5.0_f32, btn_bg);

                            draw_github_icon(
                                ui.painter(),
                                Pos2::new(gh_rect.min.x + 18.0_f32, gh_rect.center().y),
                                13.0_f32,
                                Color32::WHITE,
                                btn_bg,
                            );

                            ui.painter().text(
                                Pos2::new(gh_rect.min.x + 34.0_f32, gh_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                "View on GitHub",
                                egui::FontId::proportional(12.0_f32),
                                Color32::WHITE,
                            );

                            if let Some(url) = gh_url {
                                let gh_resp = gh_resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(url);
                                if gh_resp.clicked() {
                                    let _ = open::that(url);
                                }
                            } else {
                                let gh_resp = gh_resp.on_hover_cursor(CursorIcon::NotAllowed).on_hover_text("Not published yet — repository will be made available upon public release");
                                if gh_resp.clicked() {
                                    toast_text = Some("Repository has not been published yet. Check back soon!".to_string());
                                }
                            }

                            // 2. Documentation
                            let docs_url = METADATA.documentation_url;
                            let (doc_rect, doc_resp) = ui.allocate_exact_size(Vec2::new(130.0_f32, 32.0_f32), Sense::click());
                            let doc_bg = if doc_resp.hovered() {
                                if dark_mode { Color32::from_rgb(38, 51, 73) } else { Color32::from_rgb(219, 227, 237) }
                            } else {
                                if dark_mode { Color32::from_rgb(30, 41, 59) } else { Color32::from_rgb(226, 232, 240) }
                            };
                            let doc_stroke = if dark_mode { Color32::from_rgb(51, 65, 85) } else { Color32::from_rgb(203, 213, 225) };
                            ui.painter().rect_filled(doc_rect, 5.0_f32, doc_bg);
                            ui.painter().rect_stroke(doc_rect, 5.0_f32, Stroke::new(1.0_f32, doc_stroke));

                            ui.painter().text(
                                Pos2::new(doc_rect.center().x, doc_rect.center().y),
                                egui::Align2::CENTER_CENTER,
                                "📖  Documentation",
                                egui::FontId::proportional(12.0_f32),
                                if dark_mode { Color32::from_rgb(226, 232, 240) } else { Color32::from_rgb(30, 41, 59) },
                            );

                            if let Some(url) = docs_url {
                                let doc_resp = doc_resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(url);
                                if doc_resp.clicked() {
                                    let _ = open::that(url);
                                }
                            } else {
                                let doc_resp = doc_resp.on_hover_cursor(CursorIcon::NotAllowed).on_hover_text("Documentation will be published alongside the public release");
                                if doc_resp.clicked() {
                                    toast_text = Some("Documentation is bundled in this release. Online docs coming soon.".to_string());
                                }
                            }

                            // 3. License (GPL-3.0)
                            let (lic_rect, lic_resp) = ui.allocate_exact_size(Vec2::new(140.0_f32, 32.0_f32), Sense::click());
                            let lic_bg = if lic_resp.hovered() {
                                if dark_mode { Color32::from_rgb(38, 51, 73) } else { Color32::from_rgb(219, 227, 237) }
                            } else {
                                if dark_mode { Color32::from_rgb(30, 41, 59) } else { Color32::from_rgb(226, 232, 240) }
                            };
                            let lic_stroke = if dark_mode { Color32::from_rgb(51, 65, 85) } else { Color32::from_rgb(203, 213, 225) };
                            ui.painter().rect_filled(lic_rect, 5.0_f32, lic_bg);
                            ui.painter().rect_stroke(lic_rect, 5.0_f32, Stroke::new(1.0_f32, lic_stroke));

                            ui.painter().text(
                                Pos2::new(lic_rect.center().x, lic_rect.center().y),
                                egui::Align2::CENTER_CENTER,
                                "</>  License (GPL-3.0)",
                                egui::FontId::proportional(12.0_f32),
                                if dark_mode { Color32::from_rgb(226, 232, 240) } else { Color32::from_rgb(30, 41, 59) },
                            );

                            let lic_resp = lic_resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("View open-source GNU General Public License terms");
                            if lic_resp.clicked() {
                                is_license_open = true;
                            }
                        });
                    });
                });

                // Render background artwork & legibility overlay with true content dimensions
                let hero_rect = hero_response.response.rect;
                if let Some((painter, bg_idx)) = bg_slot {
                    let shapes = build_hero_background_shapes(&texture, hero_rect, dark_mode);
                    painter.set(bg_idx, egui::Shape::Vec(shapes));
                }

                ui.add_space(20.0_f32);

                // ==========================================
                // 2. CAPABILITY HIGHLIGHTS ROW (Open layout)
                // ==========================================
                let num_caps = if available_w >= 700.0_f32 { 3 } else { 1 };
                let cap_col_w = if num_caps == 3 {
                    ((available_w - 24.0_f32) / 3.0_f32).floor()
                } else {
                    available_w
                };

                let capabilities: [(&str, Color32, &str, &str); 3] = [
                    (
                        "lightning",
                        Color32::from_rgb(168, 85, 247), // #A855F7 Purple
                        "Fast Analysis",
                        "Multi-core scanning with near-instant directory indexing.",
                    ),
                    (
                        "shield",
                        Color32::from_rgb(16, 185, 129), // #10B981 Emerald
                        "Safe by Design",
                        "Non-destructive workflows where supported.",
                    ),
                    (
                        "monitor",
                        Color32::from_rgb(56, 189, 248), // #38BDF8 Sky Blue
                        "Native Linux",
                        "Built in Rust with egui for a smooth, lightweight experience.",
                    ),
                ];

                if num_caps == 3 {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0_f32;
                        for (icon_id, color, title, desc) in capabilities {
                            ui.allocate_ui_with_layout(
                                Vec2::new(cap_col_w, 56.0_f32),
                                egui::Layout::left_to_right(egui::Align::Min),
                                |ui| {
                                    render_capability_summary(ui, icon_id, color, title, desc, cap_col_w, dark_mode);
                                },
                            );
                        }
                    });
                } else {
                    for (icon_id, color, title, desc) in capabilities {
                        render_capability_summary(ui, icon_id, color, title, desc, cap_col_w, dark_mode);
                        ui.add_space(8.0_f32);
                    }
                }

                ui.add_space(20.0_f32);

                // ==========================================
                // 3. DEVELOPER SECTION
                // ==========================================
                ui.label(
                    RichText::new("Developer")
                        .size(13.5_f32)
                        .strong()
                        .color(if dark_mode { Color32::WHITE } else { Color32::from_rgb(15, 23, 42) }),
                );
                ui.add_space(8.0_f32);

                let is_wide = available_w >= 740.0_f32;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(14.0_f32, 0.0_f32);

                    // Avatar Circle with letter "S"
                    let av_size = 44.0_f32;
                    let (av_rect, _) = ui.allocate_exact_size(Vec2::new(av_size, av_size), Sense::hover());
                    ui.painter().circle_filled(av_rect.center(), av_size / 2.0_f32, Color32::from_rgb(37, 99, 235));
                    ui.painter().text(
                        av_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "S",
                        egui::FontId::proportional(19.0_f32),
                        Color32::WHITE,
                    );

                    // Developer Name & Role
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(METADATA.developer_name)
                                .size(13.5_f32)
                                .strong()
                                .color(if dark_mode { Color32::WHITE } else { Color32::from_rgb(15, 23, 42) }),
                        );
                        ui.add_space(1.0_f32);
                        ui.label(
                            RichText::new(METADATA.developer_role)
                                .size(11.5_f32)
                                .color(if dark_mode { Color32::from_rgb(148, 163, 184) } else { Color32::from_rgb(100, 116, 139) }),
                        );
                    });

                    // Divider & Bio (on wider screens)
                    if is_wide {
                        ui.add_space(6.0_f32);
                        let div_x = ui.cursor().min.x;
                        let cy = av_rect.center().y;
                        ui.painter().line_segment(
                            [Pos2::new(div_x, cy - 18.0_f32), Pos2::new(div_x, cy + 18.0_f32)],
                            Stroke::new(1.0_f32, if dark_mode { Color32::from_rgb(30, 41, 59) } else { Color32::from_rgb(226, 232, 240) }),
                        );
                        ui.add_space(14.0_f32);

                        let bio_w = (available_w - 420.0_f32).max(180.0_f32);
                        ui.allocate_ui_with_layout(Vec2::new(bio_w, 0.0_f32), egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.set_max_width(bio_w);
                            ui.label(
                                RichText::new(METADATA.developer_bio)
                                    .size(11.5_f32)
                                    .color(if dark_mode { Color32::from_rgb(148, 163, 184) } else { Color32::from_rgb(100, 116, 139) }),
                            );
                        });
                    }

                    // Social Actions (Right aligned)
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0_f32, 0.0_f32);

                        // Email
                        render_social_btn(
                            ui,
                            "email",
                            "Email",
                            METADATA.email_url,
                            dark_mode,
                            &mut toast_text,
                        );

                        // LinkedIn
                        render_social_btn(
                            ui,
                            "linkedin",
                            "LinkedIn",
                            METADATA.linkedin_url,
                            dark_mode,
                            &mut toast_text,
                        );

                        // GitHub
                        render_social_btn(
                            ui,
                            "github",
                            "GitHub",
                            METADATA.github_url,
                            dark_mode,
                            &mut toast_text,
                        );
                    });
                });

                if !is_wide {
                    ui.add_space(6.0_f32);
                    ui.label(
                        RichText::new(METADATA.developer_bio)
                            .size(11.5_f32)
                            .color(if dark_mode { Color32::from_rgb(148, 163, 184) } else { Color32::from_rgb(100, 116, 139) }),
                    );
                }

                ui.add_space(20.0_f32);

                // ==========================================
                // 4. APPLICATION INFORMATION (Single 4-col card)
                // ==========================================
                ui.label(
                    RichText::new("Application Information")
                        .size(13.5_f32)
                        .strong()
                        .color(if dark_mode { Color32::WHITE } else { Color32::from_rgb(15, 23, 42) }),
                );
                ui.add_space(8.0_f32);

                let info_bg = if dark_mode { Color32::from_rgb(15, 23, 42) } else { Color32::from_rgb(248, 250, 252) };
                let info_border = if dark_mode { Color32::from_rgb(30, 41, 59) } else { Color32::from_rgb(226, 232, 240) };
                let info_h = 58.0_f32;

                let (card_rect, _) = ui.allocate_exact_size(Vec2::new(available_w, info_h), Sense::hover());
                ui.painter().rect_filled(card_rect, 8.0_f32, info_bg);
                ui.painter().rect_stroke(card_rect, 8.0_f32, Stroke::new(1.0_f32, info_border));

                let build_tgt = METADATA.build_target();
                let columns = [
                    ("Version", METADATA.version),
                    ("Build Target", build_tgt.as_str()),
                    ("Engine", METADATA.engine),
                    ("License", METADATA.license),
                ];

                let col_count = if available_w >= 640.0_f32 { 4 } else { 2 };
                let col_w = (card_rect.width() / col_count as f32).floor();

                for (idx, (label, val)) in columns.iter().enumerate() {
                    let col_left = card_rect.min.x + (idx as f32 * col_w);

                    if idx > 0 && col_count == 4 {
                        // Subtle vertical separator line
                        ui.painter().line_segment(
                            [Pos2::new(col_left, card_rect.min.y + 12.0_f32), Pos2::new(col_left, card_rect.max.y - 12.0_f32)],
                            Stroke::new(1.0_f32, info_border),
                        );
                    }

                    let text_x = col_left + 16.0_f32;
                    ui.painter().text(
                        Pos2::new(text_x, card_rect.min.y + 13.0_f32),
                        egui::Align2::LEFT_TOP,
                        *label,
                        egui::FontId::proportional(11.0_f32),
                        if dark_mode { Color32::from_rgb(148, 163, 184) } else { Color32::from_rgb(100, 116, 139) },
                    );

                    ui.painter().text(
                        Pos2::new(text_x, card_rect.min.y + 30.0_f32),
                        egui::Align2::LEFT_TOP,
                        *val,
                        egui::FontId::proportional(12.5_f32),
                        if dark_mode { Color32::WHITE } else { Color32::from_rgb(15, 23, 42) },
                    );
                }

                ui.add_space(16.0_f32);

                // Inline toast notification banner if present
                if let Some(msg) = &toast_text {
                    let (toast_rect, _) = ui.allocate_exact_size(Vec2::new(available_w, 32.0_f32), Sense::hover());
                    ui.painter().rect_filled(toast_rect, 6.0_f32, Color32::from_rgb(30, 41, 59));
                    ui.painter().rect_stroke(toast_rect, 6.0_f32, Stroke::new(1.0_f32, Color32::from_rgb(37, 99, 235)));
                    ui.painter().text(
                        toast_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        msg,
                        egui::FontId::proportional(11.5_f32),
                        Color32::from_rgb(224, 231, 255),
                    );
                    ui.add_space(8.0_f32);
                }
            });
        });

    // Update state in egui memory
    ui.ctx().data_mut(|d| {
        d.insert_temp(modal_id, is_license_open);
        d.insert_temp(toast_id, toast_text);
    });

    // ==========================================
    // LICENSE MODAL DIALOG
    // ==========================================
    if is_license_open {
        Window::new("DiskLENS License — GNU General Public License v3.0")
            .collapsible(false)
            .resizable(false)
            .min_width(520.0_f32)
            .anchor(egui::Align2::CENTER_CENTER, [0.0_f32, 0.0_f32])
            .show(ui.ctx(), |ui| {
                ui.add_space(6.0_f32);
                ui.label(
                    RichText::new(
                        "DiskLENS is free and open-source software licensed under GPL-3.0.",
                    )
                    .size(12.5_f32)
                    .strong()
                    .color(t.text),
                );
                ui.add_space(8.0_f32);

                egui::Frame::none()
                    .fill(if dark_mode {
                        Color32::from_rgb(15, 23, 42)
                    } else {
                        Color32::from_rgb(241, 245, 249)
                    })
                    .rounding(6.0_f32)
                    .stroke(Stroke::new(1.0_f32, t.border))
                    .inner_margin(Margin::same(12.0_f32))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(260.0_f32)
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(METADATA.license_text())
                                        .size(11.0_f32)
                                        .monospace()
                                        .color(t.text_secondary),
                                );
                            });
                    });

                ui.add_space(10.0_f32);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(RichText::new("Close").size(12.0_f32)).clicked() {
                            ui.ctx().data_mut(|d| d.insert_temp(modal_id, false));
                        }
                    });
                });
                ui.add_space(4.0_f32);
            });
    }
}

/// Helper function to render a capability summary column in the open layout.
fn render_capability_summary(
    ui: &mut Ui,
    icon_type: &str,
    color: Color32,
    title: &str,
    desc: &str,
    width: f32,
    dark_mode: bool,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(10.0_f32, 0.0_f32);

        // Vector icon glyph
        let (icon_rect, _) = ui.allocate_exact_size(Vec2::new(28.0_f32, 28.0_f32), Sense::hover());
        let ic = icon_rect.center();

        match icon_type {
            "lightning" => {
                // Purple lightning bolt
                let stroke = Stroke::new(1.6_f32, color);
                ui.painter().line_segment(
                    [
                        Pos2::new(ic.x + 2.0_f32, ic.y - 8.0_f32),
                        Pos2::new(ic.x - 4.0_f32, ic.y + 0.5_f32),
                    ],
                    stroke,
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(ic.x - 4.0_f32, ic.y + 0.5_f32),
                        Pos2::new(ic.x + 1.0_f32, ic.y + 0.5_f32),
                    ],
                    stroke,
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(ic.x + 1.0_f32, ic.y + 0.5_f32),
                        Pos2::new(ic.x - 2.0_f32, ic.y + 8.0_f32),
                    ],
                    stroke,
                );
            }
            "shield" => {
                // Emerald shield check
                let stroke = Stroke::new(1.6_f32, color);
                // Shield outline
                ui.painter().line_segment(
                    [
                        Pos2::new(ic.x - 6.0_f32, ic.y - 6.0_f32),
                        Pos2::new(ic.x + 6.0_f32, ic.y - 6.0_f32),
                    ],
                    stroke,
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(ic.x + 6.0_f32, ic.y - 6.0_f32),
                        Pos2::new(ic.x + 6.0_f32, ic.y + 1.0_f32),
                    ],
                    stroke,
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(ic.x + 6.0_f32, ic.y + 1.0_f32),
                        Pos2::new(ic.x, ic.y + 7.5_f32),
                    ],
                    stroke,
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(ic.x, ic.y + 7.5_f32),
                        Pos2::new(ic.x - 6.0_f32, ic.y + 1.0_f32),
                    ],
                    stroke,
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(ic.x - 6.0_f32, ic.y + 1.0_f32),
                        Pos2::new(ic.x - 6.0_f32, ic.y - 6.0_f32),
                    ],
                    stroke,
                );
                // Checkmark inside
                ui.painter().line_segment(
                    [
                        Pos2::new(ic.x - 2.5_f32, ic.y + 0.5_f32),
                        Pos2::new(ic.x - 0.5_f32, ic.y + 2.5_f32),
                    ],
                    stroke,
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(ic.x - 0.5_f32, ic.y + 2.5_f32),
                        Pos2::new(ic.x + 3.0_f32, ic.y - 1.5_f32),
                    ],
                    stroke,
                );
            }
            "monitor" => {
                // Desktop monitor
                let stroke = Stroke::new(1.6_f32, color);
                let screen = Rect::from_center_size(
                    Pos2::new(ic.x, ic.y - 2.0_f32),
                    Vec2::new(15.0_f32, 10.0_f32),
                );
                ui.painter().rect_stroke(screen, 1.5_f32, stroke);
                // Stand stem and base
                ui.painter().line_segment(
                    [
                        Pos2::new(ic.x, screen.max.y),
                        Pos2::new(ic.x, screen.max.y + 3.5_f32),
                    ],
                    stroke,
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(ic.x - 4.5_f32, screen.max.y + 3.5_f32),
                        Pos2::new(ic.x + 4.5_f32, screen.max.y + 3.5_f32),
                    ],
                    stroke,
                );
            }
            _ => {}
        }

        let text_w = (width - 42.0_f32).max(120.0_f32);
        ui.allocate_ui_with_layout(
            Vec2::new(text_w, 0.0_f32),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_max_width(text_w);
                ui.label(
                    RichText::new(title)
                        .size(13.0_f32)
                        .strong()
                        .color(if dark_mode {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(15, 23, 42)
                        }),
                );
                ui.add_space(2.0_f32);
                ui.label(RichText::new(desc).size(11.5_f32).color(if dark_mode {
                    Color32::from_rgb(148, 163, 184)
                } else {
                    Color32::from_rgb(100, 116, 139)
                }));
            },
        );
    });
}

/// Helper function to render developer social action button.
fn render_social_btn(
    ui: &mut Ui,
    icon_type: &str,
    platform: &str,
    url_opt: Option<&str>,
    dark_mode: bool,
    toast_text: &mut Option<String>,
) {
    let btn_bg = if dark_mode {
        Color32::from_rgb(30, 41, 59)
    } else {
        Color32::from_rgb(241, 245, 249)
    };
    let btn_border = if dark_mode {
        Color32::from_rgb(51, 65, 85)
    } else {
        Color32::from_rgb(203, 213, 225)
    };

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(32.0_f32, 30.0_f32), Sense::click());
    let is_hovered = resp.hovered();

    let bg = if is_hovered {
        if dark_mode {
            Color32::from_rgb(38, 51, 73)
        } else {
            Color32::from_rgb(226, 232, 240)
        }
    } else {
        btn_bg
    };
    ui.painter().rect_filled(rect, 5.0_f32, bg);
    ui.painter()
        .rect_stroke(rect, 5.0_f32, Stroke::new(1.0_f32, btn_border));

    let fg = if dark_mode {
        Color32::from_rgb(226, 232, 240)
    } else {
        Color32::from_rgb(71, 85, 105)
    };

    match icon_type {
        "github" => {
            draw_github_icon(ui.painter(), rect.center(), 14.0_f32, fg, bg);
        }
        "linkedin" => {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "in",
                egui::FontId::proportional(12.5_f32),
                fg,
            );
        }
        "email" => {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "✉",
                egui::FontId::proportional(13.0_f32),
                fg,
            );
        }
        _ => {}
    }

    if let Some(url) = url_opt {
        let resp = resp
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("Open {} profile", platform));
        if resp.clicked() {
            let _ = open::that(url);
        }
    } else {
        let tooltip = format!("{} profile will be linked here once published", platform);
        let resp = resp
            .on_hover_cursor(CursorIcon::NotAllowed)
            .on_hover_text(tooltip);
        if resp.clicked() {
            *toast_text = Some(format!(
                "Sayantan Mazumdar's {} profile is not configured yet.",
                platform
            ));
        }
    }
}
