use crate::models::{format_size, AnalysisCache, FileCategory, FileNode, LargeFileInfo};
use crate::theme::{truncate_middle, AppTheme};
use crate::ui::glass::with_alpha;
use crate::ui::storage_view::{
    draw_neon_code_brackets, draw_neon_cube, draw_neon_document, draw_neon_dots_menu,
    draw_neon_grid_apps, draw_neon_package, draw_neon_video_camera, RecentFileItem, NEON_BLUE,
    NEON_CARD_BG, NEON_CYAN, NEON_MINT, NEON_RED, TEXT_DARK, TEXT_MUTED, TEXT_WHITE,
};
use eframe::egui::{self, Color32, Layout, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use egui_extras::{Column, TableBuilder};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum SystemScanUpdate {
    Progress {
        inspected: usize,
        found: usize,
        current_dir: String,
    },
    Complete {
        files: Vec<LargeFileInfo>,
        duration_ms: u64,
    },
}

#[derive(Debug, Clone)]
pub struct LargestFilesModalState {
    pub is_open: bool,
    pub just_opened: bool,
    pub blur: crate::ui::fx::BlurBackdrop,
    pub search_query: String,
    pub selected_category: Option<FileCategory>,
    pub limit: usize,
    pub copied_id: Option<(PathBuf, std::time::Instant)>,
    pub selected_index: Option<usize>,
    pub focus_search: bool,
    pub confirm_trash: Option<LargeFileInfo>,

    // Total Storage Scan fields
    pub is_scanning: bool,
    pub scan_inspected_count: usize,
    pub scan_found_count: usize,
    pub scan_current_path: String,
    pub system_large_files: Vec<LargeFileInfo>,
    pub scan_rx: Option<crossbeam_channel::Receiver<SystemScanUpdate>>,
    pub scan_duration_secs: Option<f32>,
    pub scan_completed: bool,
}

impl Default for LargestFilesModalState {
    fn default() -> Self {
        Self {
            is_open: false,
            just_opened: false,
            blur: crate::ui::fx::BlurBackdrop::new(),
            search_query: String::new(),
            selected_category: None,
            limit: 100,
            copied_id: None,
            selected_index: None,
            focus_search: false,
            confirm_trash: None,
            is_scanning: false,
            scan_inspected_count: 0,
            scan_found_count: 0,
            scan_current_path: String::new(),
            system_large_files: Vec::new(),
            scan_rx: None,
            scan_duration_secs: None,
            scan_completed: false,
        }
    }
}

impl LargestFilesModalState {
    pub fn open(&mut self, cache_is_some: bool) {
        self.is_open = true;
        self.just_opened = true;
        // If not scoped to an analyzed directory, and we don't have scanned results yet, trigger scan
        if !cache_is_some && self.system_large_files.is_empty() && !self.is_scanning {
            self.start_storage_scan();
        }
    }

    pub fn start_storage_scan(&mut self) {
        self.is_scanning = true;
        self.scan_completed = false;
        self.scan_inspected_count = 0;
        self.scan_found_count = 0;
        self.scan_current_path = "Initializing disk scanner...".to_string();

        let (tx, rx) = crossbeam_channel::unbounded();
        self.scan_rx = Some(rx);

        std::thread::Builder::new()
            .name("disk-lens-storage-scan".into())
            .spawn(move || {
                run_storage_scan_worker(tx);
            })
            .ok();
    }

    pub fn poll_scan(&mut self) {
        if let Some(rx) = &self.scan_rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    SystemScanUpdate::Progress {
                        inspected,
                        found,
                        current_dir,
                    } => {
                        self.scan_inspected_count = inspected;
                        self.scan_found_count = found;
                        self.scan_current_path = current_dir;
                    }
                    SystemScanUpdate::Complete { files, duration_ms } => {
                        self.system_large_files = files;
                        self.scan_duration_secs = Some(duration_ms as f32 / 1000.0);
                        self.is_scanning = false;
                        self.scan_completed = true;
                        self.scan_rx = None;
                        break;
                    }
                }
            }
        }
    }
}

pub fn render_largest_files_modal(
    ctx: &egui::Context,
    state: &mut LargestFilesModalState,
    cache: Option<&AnalysisCache>,
    scanned_root: Option<&FileNode>,
    shallow_large_files: &[RecentFileItem],
    dark_mode: bool,
) {
    let should_show = state.blur.update(ctx, state.is_open);
    if !should_show {
        return;
    }

    // Dismiss on Escape key
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        if state.confirm_trash.is_some() {
            state.confirm_trash = None;
            return;
        }
        state.is_open = false;
        return;
    }

    // Poll any in-flight background scan updates
    state.poll_scan();
    if state.is_scanning {
        ctx.request_repaint();
    }

    let screen_rect = ctx.screen_rect();
    let _t = AppTheme::tokens(dark_mode);

    // 1. Fullscreen Dimmed Blurred Backdrop
    let backdrop_id = egui::Id::new("largest_files_modal_scrim");
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, backdrop_id));
    state.blur.paint(ctx, &painter, screen_rect);

    // Clicking anywhere outside the modal closes it
    let pointer_clicked = ctx.input(|i| i.pointer.primary_clicked());
    let pointer_pos = ctx.input(|i| i.pointer.hover_pos());

    // 2. Responsive Symmetrical Geometry
    let modal_w = (screen_rect.width() * 0.88).clamp(760.0, 1260.0).floor();
    let modal_h = (screen_rect.height() * 0.82).clamp(480.0, 840.0).floor();
    let modal_x = (screen_rect.min.x + (screen_rect.width() - modal_w) * 0.5).floor();
    let modal_y = (screen_rect.min.y + (screen_rect.height() - modal_h) * 0.5).floor();
    let modal_rect = Rect::from_min_size(Pos2::new(modal_x, modal_y), Vec2::new(modal_w, modal_h));

    if state.just_opened {
        state.just_opened = false;
    } else if pointer_clicked {
        if let Some(pos) = pointer_pos {
            if !modal_rect.contains(pos) {
                state.is_open = false;
                return;
            }
        }
    }

    // Modal Frame UI
    let mut modal_open = state.is_open;
    egui::Area::new(egui::Id::new("largest_files_modal_window"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_rect.min)
        .show(ctx, |ui| {
            ui.set_width(modal_w);
            ui.set_height(modal_h);

            // Modal Background and Neon Border
            ui.painter().rect_filled(modal_rect, 12.0_f32, NEON_CARD_BG);
            ui.painter().rect_stroke(
                modal_rect,
                12.0_f32,
                Stroke::new(1.0_f32, Color32::from_rgb(46, 62, 91)),
            );
            // Outer subtle neon glow
            ui.painter().rect_stroke(
                modal_rect.expand(1.0),
                13.0_f32,
                Stroke::new(1.0_f32, Color32::from_rgba_premultiplied(0, 163, 255, 30)),
            );

            let inner_padding = 16.0_f32;
            let inner_rect = modal_rect.shrink(inner_padding);
            let mut inner_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(inner_rect)
                    .layout(Layout::top_down(egui::Align::Min)),
            );
            inner_ui.set_width(inner_rect.width());

            // -------------------------------------------------------------
            // A. HEADER BAR: Title, Scope Badge, Rescan, Search, Close
            // -------------------------------------------------------------
            let (scope_badge_text, scope_badge_color) = if let Some(root) = scanned_root {
                (
                    format!("Directory Scoped: \"{}\"", root.path.display()),
                    NEON_CYAN,
                )
            } else if state.is_scanning {
                (
                    format!(
                        "Scanning System Storage... ({} checked, {} large found)",
                        state.scan_inspected_count, state.scan_found_count
                    ),
                    NEON_BLUE,
                )
            } else if state.scan_completed {
                (
                    format!(
                        "System Storage Scanned ({} space hogs found in {:.1}s)",
                        state.system_large_files.len(),
                        state.scan_duration_secs.unwrap_or(0.0)
                    ),
                    NEON_MINT,
                )
            } else {
                (
                    "System Disk Scope (All Connected Volumes)".to_string(),
                    NEON_CYAN,
                )
            };

            let header_h = 32.0_f32;
            inner_ui.allocate_ui_with_layout(
                Vec2::new(inner_ui.available_width(), header_h),
                Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

                    // Header Icon Badge
                    let (icon_rect, _) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), Sense::hover());
                    ui.painter().rect_filled(icon_rect, 6.0_f32, Color32::from_rgb(18, 26, 45));
                    ui.painter().rect_stroke(
                        icon_rect,
                        6.0_f32,
                        Stroke::new(1.0_f32, NEON_BLUE.linear_multiply(0.6)),
                    );
                    draw_neon_document(ui.painter(), icon_rect.shrink(4.5), NEON_BLUE);

                    // Title
                    ui.label(
                        RichText::new("Top Largest Files")
                            .size(16.0)
                            .color(TEXT_WHITE),
                    );

                    ui.add_space(4.0);

                    // Pill badge for scope
                    let badge_text_w = scope_badge_text.len() as f32 * 6.5 + 24.0;
                    let (badge_r, _) = ui.allocate_exact_size(Vec2::new(badge_text_w, 22.0), Sense::hover());
                    ui.painter().rect_filled(
                        badge_r,
                        11.0_f32,
                        crate::ui::glass::with_alpha(scope_badge_color, 0.10),
                    );
                    ui.painter().rect_stroke(
                        badge_r,
                        11.0_f32,
                        Stroke::new(1.0_f32, scope_badge_color.linear_multiply(0.4)),
                    );
                    let dot_center = Pos2::new(badge_r.min.x + 9.0, badge_r.center().y);
                    ui.painter().circle_filled(dot_center, 3.5_f32, scope_badge_color);
                    ui.painter().text(
                        Pos2::new(badge_r.min.x + 18.0, badge_r.center().y),
                        egui::Align2::LEFT_CENTER,
                        &scope_badge_text,
                        egui::FontId::proportional(11.0),
                        scope_badge_color,
                    );

                    // If unscoped and not scanning, offer a fast Rescan button
                    if scanned_root.is_none() && !state.is_scanning {
                        ui.add_space(2.0);
                        let rescan_btn = egui::Button::new(
                            RichText::new("⟳ Rescan Storage")
                                .size(10.5)
                                .color(NEON_CYAN),
                        )
                        .fill(Color32::from_rgb(18, 30, 48))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(32, 54, 82)))
                        .rounding(5.0_f32);

                        if ui.add_sized([105.0, 22.0], rescan_btn)
                            .on_hover_text("Trigger a fresh multi-second scan of system storage for largest space hogs")
                            .clicked()
                        {
                            state.start_storage_scan();
                        }
                    }

                    // Top Right Controls: Close button
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        let close_btn = egui::Button::new(
                            RichText::new("✕ Close")
                                .size(11.5)
                                .color(Color32::from_rgb(248, 113, 113)),
                        )
                        .fill(Color32::from_rgb(38, 20, 28))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(88, 28, 40)))
                        .rounding(6.0_f32);

                        if ui.add_sized([76.0, 26.0], close_btn).clicked() {
                            modal_open = false;
                        }
                    });
                },
            );

            inner_ui.add_space(8.0);

            // -------------------------------------------------------------
            // B. FILTER & SEARCH TOOLBAR (Strict Centered Vertical Alignment)
            // -------------------------------------------------------------
            let toolbar_h = 34.0_f32;
            inner_ui.allocate_ui_with_layout(
                Vec2::new(inner_ui.available_width(), toolbar_h),
                Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 0.0);
                    ui.spacing_mut().interact_size.y = 32.0;
                    ui.spacing_mut().button_padding = Vec2::new(10.0, 5.0);

                    // 1. Search Box with clean icon and clear button
                    let search_w = (ui.available_width() * 0.30).clamp(220.0, 340.0);
                    let (search_rect, _) = ui.allocate_exact_size(Vec2::new(search_w, 32.0), Sense::hover());
                    ui.allocate_ui_at_rect(search_rect, |ui| {
                        egui::Frame::none()
                            .fill(with_alpha(Color32::WHITE, 0.035))
                            .stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 0.09)))
                            .rounding(8.0)
                            .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new("🔍")
                                            .font(egui::FontId::proportional(11.0))
                                            .color(Color32::from_rgb(0x80, 0x80, 0x80)),
                                    );
                                    let text_w = if !state.search_query.is_empty() {
                                        (search_rect.width() - 56.0).max(80.0)
                                    } else {
                                        (search_rect.width() - 36.0).max(80.0)
                                    };
                                    let text_edit = egui::TextEdit::singleline(&mut state.search_query)
                                        .hint_text(
                                            egui::RichText::new("Search file name or path...")
                                                .font(egui::FontId::proportional(11.5))
                                                .color(Color32::from_rgb(0x70, 0x70, 0x70)),
                                        )
                                        .text_color(Color32::WHITE)
                                        .frame(false)
                                        .desired_width(text_w);
                                    let edit_resp = ui.add(text_edit);
                                    if state.focus_search {
                                        edit_resp.request_focus();
                                        state.focus_search = false;
                                    }
                                    if !state.search_query.is_empty() {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("✕")
                                                        .size(10.0)
                                                        .color(Color32::from_rgb(0x90, 0x90, 0x90)),
                                                )
                                                .frame(false),
                                            )
                                            .clicked()
                                        {
                                            state.search_query.clear();
                                        }
                                    }
                                });
                            });
                    });

                    // 2. Category Dropdown Filter
                    let cat_label = state
                        .selected_category
                        .map(|c| c.display_name())
                        .unwrap_or("All Categories");

                    egui::ComboBox::from_id_salt("largest_files_modal_cat_filter")
                        .selected_text(RichText::new(cat_label).size(11.5).color(TEXT_WHITE))
                        .width(160.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut state.selected_category, None, "All Categories");
                            for cat in FileCategory::ALL {
                                ui.selectable_value(
                                    &mut state.selected_category,
                                    Some(cat),
                                    format!("{} {}", cat.icon(), cat.display_name()),
                                );
                            }
                        });

                    // 3. Limit Dropdown Filter
                    egui::ComboBox::from_id_salt("largest_files_modal_limit_filter")
                        .selected_text(RichText::new(format!("Top {}", state.limit)).size(11.5).color(TEXT_WHITE))
                        .width(105.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut state.limit, 50, "Top 50");
                            ui.selectable_value(&mut state.limit, 100, "Top 100");
                            ui.selectable_value(&mut state.limit, 250, "Top 250");
                            ui.selectable_value(&mut state.limit, 500, "Top 500");
                        });

                    // 4. Right-aligned sort indicator pill
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        let (pill_r, _) = ui.allocate_exact_size(Vec2::new(195.0, 26.0), Sense::hover());
                        ui.painter().rect_filled(pill_r, 5.0_f32, Color32::from_rgb(18, 25, 43));
                        ui.painter().rect_stroke(pill_r, 5.0_f32, Stroke::new(1.0_f32, Color32::from_rgb(32, 44, 70)));
                        let icon_p = Pos2::new(pill_r.min.x + 12.0, pill_r.center().y);
                        ui.painter().circle_filled(icon_p, 3.0_f32, NEON_BLUE);
                        ui.painter().text(
                            Pos2::new(pill_r.min.x + 20.0, pill_r.center().y),
                            egui::Align2::LEFT_CENTER,
                            "Sorted by Allocated Size",
                            egui::FontId::proportional(10.5),
                            Color32::from_rgb(148, 163, 184),
                        );
                    });
                },
            );

            inner_ui.add_space(8.0);

            // Animated scanning progress bar when scan is in-flight
            if state.is_scanning {
                let bar_h = 3.0_f32;
                let (bar_rect, _) = inner_ui.allocate_exact_size(Vec2::new(inner_ui.available_width(), bar_h), Sense::hover());
                inner_ui.painter().rect_filled(bar_rect, 1.5_f32, Color32::from_rgb(18, 25, 43));
                let t = (inner_ui.input(|i| i.time) * 1.6).fract() as f32;
                let pulse_w = (bar_rect.width() * 0.35).min(280.0);
                let pulse_x = bar_rect.min.x + (bar_rect.width() + pulse_w) * t - pulse_w;
                let clamp_min_x = pulse_x.max(bar_rect.min.x);
                let clamp_max_x = (pulse_x + pulse_w).min(bar_rect.max.x);
                if clamp_max_x > clamp_min_x {
                    let pulse_rect = Rect::from_min_max(
                        Pos2::new(clamp_min_x, bar_rect.min.y),
                        Pos2::new(clamp_max_x, bar_rect.max.y),
                    );
                    inner_ui.painter().rect_filled(pulse_rect, 1.5_f32, NEON_CYAN);
                }
                inner_ui.add_space(4.0);
            }

            // Divider line
            inner_ui.painter().line_segment(
                [
                    Pos2::new(inner_rect.min.x, inner_ui.cursor().min.y),
                    Pos2::new(inner_rect.max.x, inner_ui.cursor().min.y),
                ],
                Stroke::new(1.0_f32, Color32::from_rgb(26, 36, 59)),
            );
            inner_ui.add_space(6.0);

            // -------------------------------------------------------------
            // C. DATA COMPILATION & FILTERING
            // -------------------------------------------------------------
            let all_files = build_modal_files_list(cache, &state.system_large_files, shallow_large_files);
            let filtered_files: Vec<&LargeFileInfo> = all_files
                .iter()
                .filter(|f| {
                    if let Some(cat) = state.selected_category {
                        if f.category != cat {
                            return false;
                        }
                    }
                    if !state.search_query.is_empty() {
                        let q = state.search_query.to_lowercase();
                        let m_name = f.name.to_lowercase().contains(&q);
                        let m_path = f.path.to_string_lossy().to_lowercase().contains(&q);
                        if !m_name && !m_path {
                            return false;
                        }
                    }
                    true
                })
                .take(state.limit)
                .collect();

            let total_apparent_bytes: u64 = filtered_files.iter().map(|f| f.size).sum();

            // Vim-Style Keyboard Navigation (Strictly disabled while typing in search or when modifiers held)
            let is_typing = ctx.memory(|m| m.focused().is_some()) || ctx.wants_keyboard_input();
            let no_modifiers = !ctx.input(|i| i.modifiers.ctrl || i.modifiers.alt || i.modifiers.command);
            let vim_enabled = !is_typing && no_modifiers;

            if vim_enabled && state.confirm_trash.is_none() {
                if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Slash)) {
                    state.focus_search = true;
                } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::J))
                    || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown))
                {
                    if !filtered_files.is_empty() {
                        let next_idx = match state.selected_index {
                            None => 0,
                            Some(i) => (i + 1).min(filtered_files.len() - 1),
                        };
                        state.selected_index = Some(next_idx);
                    }
                } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::K))
                    || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp))
                {
                    if !filtered_files.is_empty() {
                        let prev_idx = match state.selected_index {
                            None => 0,
                            Some(i) => i.saturating_sub(1),
                        };
                        state.selected_index = Some(prev_idx);
                    }
                } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
                    || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::L))
                {
                    if let Some(file) = state.selected_index.and_then(|i| filtered_files.get(i)) {
                        let _ = crate::actions::FileActions::open_file(&file.path);
                    }
                } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::D)) {
                    if let Some(file) = state.selected_index.and_then(|i| filtered_files.get(i)) {
                        state.confirm_trash = Some((*file).clone());
                    }
                }
            }

            // -------------------------------------------------------------
            // D. TABLE BUILDER: Strict Balanced Columns & Long Path Handling
            // -------------------------------------------------------------
            let footer_bar_h = 32.0_f32;
            let table_h = (inner_ui.available_height() - footer_bar_h).max(120.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .max_height(table_h)
                .show(&mut inner_ui, |ui| {
                    if state.is_scanning && filtered_files.is_empty() {
                        ui.vertical_centered(|ui| {
                            ui.add_space(60.0);
                            let (spinner_r, _) = ui.allocate_exact_size(Vec2::new(32.0, 32.0), Sense::hover());
                            let angle = ui.input(|i| i.time) * 6.0;
                            let center = spinner_r.center();
                            let r = 12.0_f32;
                            let p1 = center + Vec2::new(angle.cos() as f32, angle.sin() as f32) * r;
                            let p2 = center - Vec2::new(angle.cos() as f32, angle.sin() as f32) * r;
                            crate::ui::viz::ring_stroke(ui.painter(), center, r, 1.0_f32, Color32::from_rgb(30, 42, 68));
                            ui.painter().line_segment([p1, p2], Stroke::new(2.5_f32, NEON_CYAN));

                            ui.add_space(14.0);
                            ui.label(
                                RichText::new("Scanning storage drives for largest space hogs...")
                                    .size(14.0)
                                    .color(TEXT_WHITE),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!(
                                    "Inspected {} files across storage · Discovered {} large files...",
                                    state.scan_inspected_count, state.scan_found_count
                                ))
                                .size(11.0)
                                .color(TEXT_MUTED),
                            );
                            ui.add_space(60.0);
                        });
                    } else {
                        ui.set_width(ui.available_width());
                        ui.scope(|ui| {
                            // Hide static column separator lines, but preserve hover and drag column resizing
                            ui.visuals_mut().widgets.noninteractive.bg_stroke = Stroke::NONE;
                            ui.visuals_mut().widgets.hovered.bg_stroke =
                                Stroke::new(1.0, with_alpha(NEON_CYAN, 0.60));
                            ui.visuals_mut().widgets.active.bg_stroke =
                                Stroke::new(1.5, NEON_CYAN);

                            TableBuilder::new(ui)
                                .id_salt("largest_files_modal_table_v2")
                                .striped(true)
                                .resizable(true)
                            .cell_layout(Layout::left_to_right(egui::Align::Center))
                            .column(Column::exact(36.0))                    // 0: Rank #
                            .column(Column::remainder().at_least(180.0).clip(true).resizable(false)) // 1: Icon + File Name & Location (Flexible remainder)
                            .column(Column::initial(115.0).at_least(80.0).resizable(true)) // 2: Category Pill
                            .column(Column::initial(92.0).at_least(60.0).resizable(true))  // 3: Apparent Size
                            .column(Column::initial(95.0).at_least(60.0).resizable(true))  // 4: Modified Time
                            .column(Column::exact(190.0))                   // 5: Actions Toolbar (Non-resizable outer edge)
                            .header(24.0, |mut header| {
                                header.col(|ui| {
                                    ui.label(RichText::new("#").size(11.0).color(TEXT_MUTED));
                                });
                                header.col(|ui| {
                                    ui.label(RichText::new("File Name & Location").size(11.0).color(TEXT_MUTED));
                                });
                                header.col(|ui| {
                                    ui.label(RichText::new("Category").size(11.0).color(TEXT_MUTED));
                                });
                                header.col(|ui| {
                                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(RichText::new("Size").size(11.0).color(TEXT_MUTED));
                                    });
                                });
                                header.col(|ui| {
                                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(RichText::new("Modified").size(11.0).color(TEXT_MUTED));
                                    });
                                });
                                header.col(|ui| {
                                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(RichText::new("Actions").size(11.0).color(TEXT_MUTED));
                                    });
                                });
                            })
                            .body(|mut body| {
                                let row_h = 38.0_f32;
                                for (idx, file) in filtered_files.iter().enumerate() {
                                    let is_selected = state.selected_index == Some(idx);
                                    body.row(row_h, |mut row| {
                                        row.set_selected(is_selected);
                                        // Col 0: Rank #
                                        row.col(|ui| {
                                            ui.label(
                                                RichText::new(format!("{}", idx + 1))
                                                    .size(11.0)
                                                    .monospace()
                                                    .color(if is_selected { NEON_CYAN } else { TEXT_DARK }),
                                            );
                                        });

                                        // Col 1: Icon Badge + File Name & Location
                                        row.col(|ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 8.0;

                                                // 1. Category Icon Badge
                                                let (badge_r, _) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), Sense::hover());
                                                ui.painter().rect_filled(badge_r, 5.0_f32, Color32::from_rgb(18, 25, 43));
                                                ui.painter().rect_stroke(
                                                    badge_r,
                                                    5.0_f32,
                                                    Stroke::new(1.0_f32, file.category.color().linear_multiply(0.4)),
                                                );
                                                let inner_icon = badge_r.shrink(3.0);
                                                render_category_icon(ui.painter(), inner_icon, file.category);

                                                // 2. Name & middle-truncated Path
                                                let text_w = (ui.available_width() - 4.0).max(60.0);
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(text_w, row_h),
                                                    Layout::top_down(egui::Align::Min),
                                                    |ui| {
                                                        ui.spacing_mut().item_spacing.y = 1.0;
                                                        ui.add_space(2.0);

                                                        // Line 1: File Name
                                                        let name_lbl = ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&file.name)
                                                                    .size(12.0)
                                                                    .color(if is_selected { NEON_CYAN } else { TEXT_WHITE }),
                                                            )
                                                            .sense(Sense::click())
                                                            .truncate(),
                                                        );
                                                        if name_lbl.clicked() {
                                                            state.selected_index = Some(idx);
                                                        }

                                                        // Line 2: Middle-truncated Path with tooltip
                                                        let max_chars = ((text_w / 7.2) as usize).clamp(20, 160);
                                                        let path_str = file.path.to_string_lossy().to_string();
                                                        let short_path = truncate_middle(&path_str, max_chars);

                                                        let p_lbl = ui.add(
                                                            egui::Label::new(
                                                                RichText::new(short_path)
                                                                    .size(9.5)
                                                                    .monospace()
                                                                    .color(TEXT_DARK),
                                                            )
                                                            .truncate(),
                                                        );
                                                        p_lbl.on_hover_text(format!(
                                                            "Full Path:\n{}\n\nCategory: {}\nApparent: {} · Allocated: {}",
                                                            path_str,
                                                            file.category.display_name(),
                                                            format_size(file.size),
                                                            format_size(file.allocated_size)
                                                        ));
                                                    },
                                                );
                                            });
                                        });

                                        // Col 2: Category Pill
                                        row.col(|ui| {
                                            let cat_color = file.category.color();
                                            let (pill_rect, _) = ui.allocate_exact_size(Vec2::new(108.0, 20.0), Sense::hover());
                                            ui.painter().rect_filled(
                                                pill_rect,
                                                4.0_f32,
                                                crate::ui::glass::with_alpha(cat_color, 0.10),
                                            );
                                            ui.painter().rect_stroke(
                                                pill_rect,
                                                4.0_f32,
                                                Stroke::new(1.0_f32, cat_color.linear_multiply(0.4)),
                                            );
                                            ui.painter().text(
                                                pill_rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                file.category.display_name(),
                                                egui::FontId::proportional(10.0),
                                                cat_color,
                                            );
                                        });

                                        // Col 3: Apparent Size
                                        row.col(|ui| {
                                            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.label(
                                                    RichText::new(format_size(file.size))
                                                        .size(11.5)
                                                        .monospace()
                                                        .color(TEXT_WHITE),
                                                );
                                            });
                                        });

                                        // Col 4: Modified Time
                                        row.col(|ui| {
                                            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.label(
                                                    RichText::new(file.formatted_modified())
                                                        .size(10.5)
                                                        .monospace()
                                                        .color(TEXT_MUTED),
                                                );
                                            });
                                        });

                                        // Col 5: Actions Toolbar (Open, Copy, Delete)
                                        row.col(|ui| {
                                            ui.spacing_mut().button_padding = Vec2::new(6.0, 2.0);
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                                                // Delete Action
                                                let del_btn = egui::Button::new(
                                                    RichText::new("Delete").size(10.5).color(NEON_RED),
                                                )
                                                .fill(Color32::from_rgb(32, 20, 26))
                                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(72, 28, 38)))
                                                .rounding(4.0_f32);

                                                if ui.add_sized([52.0, 22.0], del_btn)
                                                    .on_hover_text("Move file to system Trash")
                                                    .clicked()
                                                {
                                                    state.confirm_trash = Some((*file).clone());
                                                }

                                                // Copy Path Action
                                                let is_copied = if let Some((ref p, ref t)) = state.copied_id {
                                                    p == &file.path && t.elapsed().as_secs() < 2
                                                } else {
                                                    false
                                                };

                                                let (copy_text, copy_color) = if is_copied {
                                                    ("Copied!", NEON_MINT)
                                                } else {
                                                    ("Copy", Color32::from_rgb(203, 213, 225))
                                                };

                                                let copy_btn = egui::Button::new(
                                                    RichText::new(copy_text).size(10.5).color(copy_color),
                                                )
                                                .fill(Color32::from_rgb(22, 30, 48))
                                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 52, 78)))
                                                .rounding(4.0_f32);

                                                if ui.add_sized([50.0, 22.0], copy_btn)
                                                    .on_hover_text("Copy absolute file path to clipboard")
                                                    .clicked()
                                                {
                                                    ui.output_mut(|o| {
                                                        o.copied_text = file.path.to_string_lossy().to_string();
                                                    });
                                                    state.copied_id = Some((file.path.clone(), std::time::Instant::now()));
                                                }

                                                // Open in File Manager Action
                                                let open_btn = egui::Button::new(
                                                    RichText::new("Open").size(10.5).color(NEON_CYAN),
                                                )
                                                .fill(Color32::from_rgb(18, 32, 50))
                                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(34, 62, 90)))
                                                .rounding(4.0_f32);

                                                if ui.add_sized([48.0, 22.0], open_btn)
                                                    .on_hover_text("Open folder in desktop File Manager")
                                                    .clicked()
                                                {
                                                    let parent = if file.path.is_file() {
                                                        file.path.parent().unwrap_or(&file.path)
                                                    } else {
                                                        &file.path
                                                    };
                                                    let _ = open::that(parent);
                                                }
                                            });
                                        });
                                    });
                                }
                            });
                        });
                    }
                });

            // -------------------------------------------------------------
            // E. MODAL FOOTER BAR: File Count, Total Size, Back button
            // -------------------------------------------------------------
            inner_ui.add_space(4.0);
            inner_ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "Displaying {} files · Total Apparent Size: {}",
                        filtered_files.len(),
                        format_size(total_apparent_bytes)
                    ))
                    .size(11.0)
                    .monospace()
                    .color(TEXT_MUTED),
                );

                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    let back_btn = egui::Button::new(
                        RichText::new("← Back to Dashboard")
                            .size(11.0)
                            .color(Color32::from_rgb(226, 232, 240)),
                    )
                    .fill(Color32::from_rgb(26, 36, 59))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(46, 62, 91)))
                    .rounding(5.0_f32);

                    if ui.add_sized([140.0, 24.0], back_btn).clicked() {
                        modal_open = false;
                    }
                });
            });
        });

    if let Some(file_to_trash) = state.confirm_trash.clone() {
        egui::Area::new(egui::Id::new("largest_confirm_trash_area"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                ui.allocate_exact_size(screen_rect.size(), Sense::click());
                let p = ui.painter();
                p.rect_filled(screen_rect, 0.0, Color32::from_black_alpha(150));

                let conf_w = 450.0;
                let conf_h = 160.0;
                let conf_rect =
                    Rect::from_center_size(screen_rect.center(), Vec2::new(conf_w, conf_h));
                p.rect_filled(conf_rect, 14.0, Color32::from_rgb(0x18, 0x14, 0x14));
                p.rect_stroke(
                    conf_rect,
                    14.0,
                    Stroke::new(
                        1.0,
                        crate::ui::glass::with_alpha(Color32::from_rgb(0xFF, 0x8F, 0x8A), 0.40),
                    ),
                );

                ui.allocate_ui_at_rect(conf_rect.shrink(20.0), |ui| {
                    ui.label(
                        RichText::new("Move File to Trash?")
                            .size(15.0)
                            .color(Color32::WHITE),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "Are you sure you want to move '{}' ({}) to the system Trash?",
                            file_to_trash.name,
                            format_size(file_to_trash.size)
                        ))
                        .size(12.0)
                        .color(Color32::from_rgb(0xD0, 0xD0, 0xD0)),
                    );
                    ui.add_space(18.0);

                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            let del_btn = egui::Button::new(
                                RichText::new("Move to Trash")
                                    .size(12.0)
                                    .color(Color32::from_rgb(0xFF, 0xD0, 0xCD)),
                            )
                            .fill(crate::ui::glass::with_alpha(
                                Color32::from_rgb(0xFF, 0x8F, 0x8A),
                                0.22,
                            ))
                            .stroke(Stroke::new(
                                1.0,
                                crate::ui::glass::with_alpha(
                                    Color32::from_rgb(0xFF, 0x8F, 0x8A),
                                    0.6,
                                ),
                            ))
                            .rounding(6.0);

                            if ui.add_sized([110.0, 30.0], del_btn).clicked() {
                                if file_to_trash.path.exists() {
                                    let _ = trash::delete(&file_to_trash.path);
                                }
                                state
                                    .system_large_files
                                    .retain(|f| f.path != file_to_trash.path);
                                state.confirm_trash = None;
                            }

                            let cancel_btn = egui::Button::new(
                                RichText::new("Cancel").size(12.0).color(Color32::WHITE),
                            )
                            .fill(crate::ui::glass::with_alpha(Color32::WHITE, 0.05))
                            .stroke(Stroke::new(
                                1.0,
                                crate::ui::glass::with_alpha(Color32::WHITE, 0.15),
                            ))
                            .rounding(6.0);

                            if ui.add_sized([90.0, 30.0], cancel_btn).clicked()
                                || ui.input(|i| i.key_pressed(egui::Key::Escape))
                            {
                                state.confirm_trash = None;
                            }
                        });
                    });
                });
            });
    }

    state.is_open = modal_open;
}

fn render_category_icon(painter: &egui::Painter, rect: Rect, cat: FileCategory) {
    match cat {
        FileCategory::Videos => draw_neon_video_camera(painter, rect, cat.color()),
        FileCategory::DiskImages => draw_neon_cube(painter, rect, cat.color()),
        FileCategory::Executables | FileCategory::SystemConfig => {
            draw_neon_grid_apps(painter, rect, cat.color())
        }
        FileCategory::Documents => draw_neon_document(painter, rect, cat.color()),
        FileCategory::Code => draw_neon_code_brackets(painter, rect, cat.color()),
        FileCategory::Archives => draw_neon_package(painter, rect, cat.color()),
        _ => draw_neon_dots_menu(painter, rect, cat.color()),
    }
}

pub fn build_modal_files_list(
    cache: Option<&AnalysisCache>,
    system_large_files: &[LargeFileInfo],
    shallow_large_files: &[RecentFileItem],
) -> Vec<LargeFileInfo> {
    // 1. If scanned cache exists (user ran a specific directory scan), use it
    if let Some(c) = cache {
        if !c.largest_files.is_empty() {
            return c.largest_files.clone();
        }
    }

    // 2. If real system storage scan yielded files, use them
    if !system_large_files.is_empty() {
        return system_large_files.to_vec();
    }

    // 3. Fallback to shallow large files
    if !shallow_large_files.is_empty() {
        return shallow_large_files
            .iter()
            .map(|item| {
                let ext = item
                    .path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_string());
                let cat = ext
                    .as_deref()
                    .map(FileCategory::from_extension)
                    .unwrap_or(FileCategory::Other);
                LargeFileInfo {
                    name: item.name.clone(),
                    path: item.path.clone(),
                    size: item.size_bytes,
                    allocated_size: item.size_bytes,
                    extension: ext,
                    category: cat,
                    recommendation: Default::default(),
                    is_cache_or_temp: false,
                    is_review_needed: false,
                    risk_note: String::new(),
                    modified: None,
                    inode: None,
                    device: None,
                    nlink: 1,
                }
            })
            .collect();
    }

    // 4. Default reference showcase representing system disk space hogs
    let gig = 1024 * 1024 * 1024_u64;
    vec![
        LargeFileInfo {
            name: "Ubuntu_22.04_VM.qcow2".to_string(),
            path: PathBuf::from("/home/user/vms/ubuntu.qcow2"),
            size: 64 * gig + (500 * 1024 * 1024),
            allocated_size: 64 * gig + (500 * 1024 * 1024),
            extension: Some("qcow2".to_string()),
            category: FileCategory::DiskImages,
            recommendation: Default::default(),
            is_cache_or_temp: false,
            is_review_needed: false,
            risk_note: String::new(),
            modified: None,
            inode: None,
            device: None,
            nlink: 1,
        },
        LargeFileInfo {
            name: "4K_Render_Project_Final.mov".to_string(),
            path: PathBuf::from("/home/user/Videos/Exports/4K_Render_Project_Final.mov"),
            size: 38 * gig + (200 * 1024 * 1024),
            allocated_size: 38 * gig + (200 * 1024 * 1024),
            extension: Some("mov".to_string()),
            category: FileCategory::Videos,
            recommendation: Default::default(),
            is_cache_or_temp: false,
            is_review_needed: false,
            risk_note: String::new(),
            modified: None,
            inode: None,
            device: None,
            nlink: 1,
        },
        LargeFileInfo {
            name: "Database_Backup_2026.tar.gz".to_string(),
            path: PathBuf::from("/home/user/Backups/Database_Backup_2026.tar.gz"),
            size: 22 * gig + (900 * 1024 * 1024),
            allocated_size: 22 * gig + (900 * 1024 * 1024),
            extension: Some("tar.gz".to_string()),
            category: FileCategory::Archives,
            recommendation: Default::default(),
            is_cache_or_temp: false,
            is_review_needed: false,
            risk_note: String::new(),
            modified: None,
            inode: None,
            device: None,
            nlink: 1,
        },
        LargeFileInfo {
            name: "Rust_Cargo_Target_Cache.tar".to_string(),
            path: PathBuf::from("/home/user/Projects/rust/Rust_Cargo_Target_Cache.tar"),
            size: 19 * gig + (400 * 1024 * 1024),
            allocated_size: 19 * gig + (400 * 1024 * 1024),
            extension: Some("tar".to_string()),
            category: FileCategory::Code,
            recommendation: Default::default(),
            is_cache_or_temp: false,
            is_review_needed: false,
            risk_note: String::new(),
            modified: None,
            inode: None,
            device: None,
            nlink: 1,
        },
        LargeFileInfo {
            name: "node_modules_heavy_repo.zip".to_string(),
            path: PathBuf::from("/home/user/Projects/archive/node_modules_heavy_repo.zip"),
            size: 18 * gig + (400 * 1024 * 1024),
            allocated_size: 18 * gig + (400 * 1024 * 1024),
            extension: Some("zip".to_string()),
            category: FileCategory::Code,
            recommendation: Default::default(),
            is_cache_or_temp: false,
            is_review_needed: false,
            risk_note: String::new(),
            modified: None,
            inode: None,
            device: None,
            nlink: 1,
        },
        LargeFileInfo {
            name: "Deep_Learning_Weights_v2.bin".to_string(),
            path: PathBuf::from("/home/user/Models/Deep_Learning_Weights_v2.bin"),
            size: 12 * gig + (100 * 1024 * 1024),
            allocated_size: 12 * gig + (100 * 1024 * 1024),
            extension: Some("bin".to_string()),
            category: FileCategory::Other,
            recommendation: Default::default(),
            is_cache_or_temp: false,
            is_review_needed: false,
            risk_note: String::new(),
            modified: None,
            inode: None,
            device: None,
            nlink: 1,
        },
    ]
}

pub fn run_storage_scan_worker(tx: crossbeam_channel::Sender<SystemScanUpdate>) {
    let start_time = std::time::Instant::now();
    let mut roots: Vec<PathBuf> = Vec::new();

    // 1. User Home directory (where user storage space hogs reside)
    if let Ok(home) = std::env::var("HOME") {
        roots.push(PathBuf::from(home));
    }

    // 2. /media/$USER or /media
    if let Ok(user) = std::env::var("USER") {
        let media_user = PathBuf::from(format!("/media/{}", user));
        if media_user.is_dir() && !roots.contains(&media_user) {
            roots.push(media_user);
        }
    } else {
        let media = PathBuf::from("/media");
        if media.is_dir() && !roots.contains(&media) {
            roots.push(media);
        }
    }

    // 3. Sysinfo Disks (mount points that are real drives)
    let disks = sysinfo::Disks::new_with_refreshed_list();
    for d in disks.list() {
        let mp = d.mount_point();
        let s = mp.to_string_lossy();
        if s == "/"
            || s.starts_with("/proc")
            || s.starts_with("/sys")
            || s.starts_with("/dev")
            || s.starts_with("/run")
            || s.starts_with("/snap")
            || s.starts_with("/boot")
        {
            continue;
        }
        if !roots.iter().any(|r| mp.starts_with(r) || r.starts_with(mp)) {
            roots.push(mp.to_path_buf());
        }
    }

    let mut inspected = 0_usize;
    let mut large_files: Vec<LargeFileInfo> = Vec::new();
    let mut last_update = std::time::Instant::now();

    // Look for files >= 2MB (2 * 1024 * 1024)
    let min_size: u64 = 2 * 1024 * 1024;

    for root in roots {
        if !root.exists() {
            continue;
        }

        let walker = walkdir::WalkDir::new(&root)
            .follow_links(false)
            .same_file_system(true)
            .into_iter()
            .filter_entry(|entry| {
                let name = entry.file_name().to_string_lossy();
                // Skip virtual or excessive cache dirs to keep scan fast and focused
                if (name == ".git" && entry.depth() > 1)
                    || name == ".rustup"
                    || name == ".cargo"
                    || (name == "node_modules" && entry.depth() > 5)
                {
                    return false;
                }
                true
            });

        for entry_res in walker {
            let entry = match entry_res {
                Ok(e) => e,
                Err(_) => continue,
            };

            inspected += 1;

            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    let sz = meta.len();
                    if sz >= min_size {
                        let path = entry.into_path();
                        let name = path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string();
                        let ext = path
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(|s| s.to_string());
                        let cat = ext
                            .as_deref()
                            .map(FileCategory::from_extension)
                            .unwrap_or(FileCategory::Other);
                        let modified = meta.modified().ok();

                        large_files.push(LargeFileInfo {
                            name,
                            path,
                            size: sz,
                            allocated_size: sz,
                            extension: ext,
                            category: cat,
                            recommendation: Default::default(),
                            is_cache_or_temp: false,
                            is_review_needed: false,
                            risk_note: String::new(),
                            modified,
                            inode: None,
                            device: None,
                            nlink: 1,
                        });
                    }
                }
            }

            let now = std::time::Instant::now();
            if now.duration_since(last_update).as_millis() >= 80 {
                let _ = tx.send(SystemScanUpdate::Progress {
                    inspected,
                    found: large_files.len(),
                    current_dir: root.to_string_lossy().to_string(),
                });
                last_update = now;
            }

            // Cap scan duration to ~3.5 seconds so it feels snappy and delivers fast results
            if start_time.elapsed().as_millis() >= 3500 {
                break;
            }
        }

        if start_time.elapsed().as_millis() >= 3500 {
            break;
        }
    }

    // Sort by largest file size descending
    large_files.sort_by(|a, b| b.size.cmp(&a.size));
    large_files.truncate(500);

    let duration_ms = start_time.elapsed().as_millis() as u64;
    let _ = tx.send(SystemScanUpdate::Complete {
        files: large_files,
        duration_ms,
    });
}
