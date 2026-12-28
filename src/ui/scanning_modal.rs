use crate::app::ActiveTab;
use crate::models::{format_number_commas, format_rate_human, ScanIssueType, ScanProgress};
use crate::theme::AppTheme;
use crate::ui::fx::{volume_ring, volume_ring_indeterminate, BlurBackdrop, RingTone};
use crate::ui::glass::{
    glass_card, with_alpha, CARD_PAD_X, CARD_PAD_Y, CARD_RADIUS, ORANGE, ORANGE_HI,
};
use crate::ui::layout_kit::{
    text_centered, text_row_left, text_row_right, BUTTON, CAPTION, EYEBROW, ITEM, MONO, TITLE,
};
use crate::ui::scan_ui::{
    ellipsize_path, estimate_total, eta_seconds, progress_fraction, scan_progress_bar, stat_tile,
    EstimateSource, RateMeter, Sparkline,
};
use crate::ui::storage_view::draw_neon_hard_drive;
use crate::ui::viz::{donut, fmt_size, ramp, segmented};
use eframe::egui::{self, Color32, Id, Key, Layout, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use std::path::Path;
use std::time::{Duration, Instant};
use sysinfo::Disks;

const GAP: f32 = 12.0;

fn grey(v: u8) -> Color32 {
    Color32::from_gray(v)
}

#[derive(Debug, Clone)]
pub struct ScanTelemetry {
    pub rate_meter: RateMeter,
    pub sparkline: Sparkline,
    pub cached_detail: String,
    pub cached_path: String,
    pub cached_path_ellipsized: String,
}

impl Default for ScanTelemetry {
    fn default() -> Self {
        Self {
            rate_meter: RateMeter::new(1.5),
            sparkline: Sparkline::new(120),
            cached_detail: String::new(),
            cached_path: String::new(),
            cached_path_ellipsized: String::new(),
        }
    }
}

impl ScanTelemetry {
    pub fn reset(&mut self) {
        self.rate_meter = RateMeter::new(1.5);
        self.sparkline = Sparkline::new(120);
        self.cached_detail.clear();
        self.cached_path.clear();
        self.cached_path_ellipsized.clear();
    }
}

#[derive(Debug, Clone, Default)]
pub struct ScanningModalState {
    pub is_open: bool,
    pub just_opened: bool,
    pub blur: BlurBackdrop,
    pub telemetry: ScanTelemetry,
    pub activity_tab: usize, // 0 = Recent, 1 = Largest so far
    pub skipped_expanded: bool,
    pub cached_last_scan: Option<(String, Option<u64>)>,
}

impl ScanningModalState {
    pub fn open(&mut self) {
        self.is_open = true;
        self.just_opened = true;
    }

    pub fn close(&mut self) {
        self.is_open = false;
    }
}

fn cached_drive_details(ui: &Ui, target: &str) -> (String, String, Option<(u64, u64)>) {
    let id = egui::Id::new(("scan-modal-drive-details", target));
    let now = Instant::now();
    if let Some((updated, fs, mount, used)) = ui
        .ctx()
        .data(|d| d.get_temp::<(Instant, String, String, Option<(u64, u64)>)>(id))
    {
        if now.duration_since(updated) < Duration::from_secs(60) {
            return (fs, mount, used);
        }
    }
    let mut disks = Disks::new_with_refreshed_list();
    disks.refresh(true);
    let target_path = Path::new(target);
    let found = disks
        .list()
        .iter()
        .filter(|d| target_path.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len());
    let (fs, mount, used) = found
        .map(|d| {
            let fs = d
                .file_system()
                .to_string_lossy()
                .trim_matches(char::from(0))
                .to_string();
            let used = d.total_space().saturating_sub(d.available_space());
            (
                if fs.is_empty() {
                    "ext4".to_string()
                } else {
                    fs
                },
                d.mount_point().display().to_string(),
                Some((used, d.total_space())),
            )
        })
        .unwrap_or_else(|| {
            (
                "ext4".to_string(),
                "/".to_string(),
                Some((64_000_000_000, 128_000_000_000)),
            )
        });

    ui.ctx()
        .data_mut(|d| d.insert_temp(id, (now, fs.clone(), mount.clone(), used)));
    (fs, mount, used)
}

fn format_duration(seconds: f64) -> String {
    let s = seconds as u64;
    let m = s / 60;
    let sec = s % 60;
    if m >= 60 {
        let h = m / 60;
        let rem_m = m % 60;
        format!("{}h {}m {}s", h, rem_m, sec)
    } else if m > 0 {
        format!("{}m {}s", m, sec)
    } else {
        format!("{}s", sec)
    }
}

pub fn render_scanning_modal(
    ctx: &egui::Context,
    state: &mut ScanningModalState,
    target_path: &str,
    progress: &ScanProgress,
    dark_mode: bool,
    issue_filter: &mut Option<ScanIssueType>,
    on_toggle_pause: &mut dyn FnMut(),
    on_cancel: &mut dyn FnMut(),
    on_elevate: &mut dyn FnMut(),
    on_navigate: &mut dyn FnMut(ActiveTab),
) {
    let should_show = state.blur.update(ctx, state.is_open);
    if !should_show {
        return;
    }

    // Dismiss on Escape key minimizes the modal
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.is_open = false;
        return;
    }

    let screen_rect = ctx.screen_rect();
    let _t = AppTheme::tokens(dark_mode);

    // 1. Fullscreen Dimmed Blurred Backdrop
    let backdrop_id = Id::new("scanning_modal_scrim");
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, backdrop_id));
    state.blur.paint(ctx, &painter, screen_rect);

    // Clicking outside the modal minimizes it (never cancels the scan)
    let pointer_clicked = ctx.input(|i| i.pointer.primary_clicked());
    let pointer_pos = ctx.input(|i| i.pointer.hover_pos());

    // 2. Responsive Symmetrical Geometry:
    // Modal content height is ~612 px (Header 56 + Hero 138 + Panels 195 + Bottom 140 + Gaps 24 + Padding 36).
    // On displays >= 650px height, fit snugly at 612px so there is ZERO dead bottom space.
    // On smaller displays, clamp down to 92% of screen and let ScrollArea handle vertical scrolling.
    let modal_w = (screen_rect.width() * 0.94).clamp(780.0, 1100.0).floor();
    let ideal_content_h = 612.0_f32;
    let modal_h = ideal_content_h
        .min((screen_rect.height() * 0.92).floor())
        .max(500.0);
    let modal_rect = Rect::from_center_size(screen_rect.center(), Vec2::new(modal_w, modal_h));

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

    // 3. Modal Frame UI (near-opaque #151515 @ 96%, radius 20, stroke WHITE @ 10%)
    egui::Area::new(Id::new("scanning_modal_window"))
        .order(egui::Order::Foreground)
        .fixed_pos(modal_rect.min)
        .show(ctx, |ui| {
            ui.set_width(modal_w);
            ui.set_height(modal_h);

            let p = ui.painter().clone();
            p.rect_filled(
                modal_rect,
                20.0,
                with_alpha(Color32::from_rgb(21, 21, 21), 0.96),
            );
            p.rect_stroke(
                modal_rect,
                20.0,
                Stroke::new(1.0, with_alpha(Color32::WHITE, 0.10)),
            );

            // Scroll area spans the modal height, positioned adjacent to the modal right edge
            let scroll_rect = Rect::from_min_max(
                Pos2::new(modal_rect.left(), modal_rect.top() + 6.0),
                Pos2::new(modal_rect.right() - 2.0, modal_rect.bottom() - 6.0),
            );
            let mut inner_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(scroll_rect)
                    .layout(Layout::top_down(egui::Align::Min)),
            );

            // Configure ultra-sleek floating scrollbar adjacent to the modal right edge
            let scroll = &mut inner_ui.spacing_mut().scroll;
            scroll.bar_width = 4.0;
            scroll.floating_width = 3.0;
            scroll.handle_min_length = 32.0;
            scroll.bar_inner_margin = 0.0;
            scroll.bar_outer_margin = 1.0;
            scroll.floating = true;
            scroll.foreground_color = true;
            scroll.dormant_background_opacity = 0.0;
            scroll.active_background_opacity = 0.0;
            scroll.interact_background_opacity = 0.04;
            scroll.dormant_handle_opacity = 0.25;
            scroll.active_handle_opacity = 0.55;
            scroll.interact_handle_opacity = 0.85;

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(&mut inner_ui, |ui| {
                    let pad_left = 18.0;
                    let right_gap = 20.0; // Clean gap between the grid's right side border and the scrollbar
                    let content_w = (modal_w - pad_left - right_gap).max(320.0);

                    let mut close_modal = false;
                    let mut navigate_to = None;

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(pad_left);

                        ui.vertical(|ui| {
                            ui.set_width(content_w);
                            ui.set_max_width(content_w);
                            ui.spacing_mut().item_spacing = Vec2::ZERO;

                            let total_w = content_w;
                            let home_dir = std::env::var("HOME").ok();

                            // ───────────── 1. Header (60px) ─────────────
                            let header_h = 56.0;
                            let (header_r, _) = ui
                                .allocate_exact_size(Vec2::new(total_w, header_h), Sense::hover());
                            let p = ui.painter().clone();

                            // 34px icon tile
                            let icon_r = Rect::from_min_size(
                                header_r.min + Vec2::new(0.0, 11.0),
                                Vec2::splat(34.0),
                            );
                            p.rect_filled(icon_r, 8.0, with_alpha(ORANGE, 0.14));
                            p.rect_stroke(icon_r, 8.0, Stroke::new(1.0, with_alpha(ORANGE, 0.35)));
                            draw_neon_hard_drive(&p, icon_r.shrink(5.0), ORANGE);

                            // Title & Pill
                            let text_left = icon_r.right() + 12.0;
                            let title_text = if progress.is_complete {
                                "Scan complete".to_string()
                            } else {
                                format!(
                                    "Scanning {}",
                                    ellipsize_path(target_path, home_dir.as_deref(), 34)
                                )
                            };
                            let title_row = Rect::from_min_size(
                                Pos2::new(text_left, header_r.top() + 8.0),
                                Vec2::new(420.0, 22.0),
                            );
                            let t_rect = text_row_left(
                                &p,
                                "modal_title",
                                &title_text,
                                TITLE,
                                Color32::WHITE,
                                text_left,
                                title_row,
                                Some(340.0),
                            );

                            // Status Pill next to title
                            let pill_x = t_rect.right() + 10.0;
                            let (pill_text, pill_bg, pill_fg) = if progress.is_complete {
                                (
                                    "● Complete",
                                    with_alpha(Color32::from_rgb(0x6F, 0xD9, 0x8A), 0.16),
                                    Color32::from_rgb(0x6F, 0xD9, 0x8A),
                                )
                            } else if progress.is_paused {
                                (
                                    "● Paused",
                                    with_alpha(Color32::from_rgb(0xF6, 0xAD, 0x55), 0.16),
                                    Color32::from_rgb(0xF6, 0xAD, 0x55),
                                )
                            } else {
                                (
                                    "● Live",
                                    with_alpha(Color32::from_rgb(0x6F, 0xD9, 0x8A), 0.16),
                                    Color32::from_rgb(0x6F, 0xD9, 0x8A),
                                )
                            };
                            let pill_w = 64.0;
                            let pill_r = Rect::from_min_size(
                                Pos2::new(pill_x, header_r.top() + 9.0),
                                Vec2::new(pill_w, 20.0),
                            );
                            p.rect_filled(pill_r, 10.0, pill_bg);
                            p.rect_stroke(pill_r, 10.0, Stroke::new(1.0, pill_fg));
                            text_centered(
                                &p,
                                "status_pill_txt",
                                pill_text,
                                CAPTION,
                                pill_fg,
                                pill_r,
                            );

                            // Caption
                            let caption_row = Rect::from_min_size(
                                Pos2::new(text_left, header_r.top() + 32.0),
                                Vec2::new(420.0, 16.0),
                            );
                            text_row_left(
                                &p,
                                "modal_caption",
                                "Closing this window keeps the scan running in the background",
                                CAPTION,
                                grey(150),
                                text_left,
                                caption_row,
                                Some(400.0),
                            );

                            // Right header controls
                            if progress.is_complete {
                                let view_btn_w = 114.0;
                                let close_btn_w = 70.0;
                                let close_r = Rect::from_min_size(
                                    Pos2::new(
                                        header_r.right() - close_btn_w,
                                        header_r.top() + 13.0,
                                    ),
                                    Vec2::new(close_btn_w, 30.0),
                                );
                                let view_r = Rect::from_min_size(
                                    Pos2::new(
                                        close_r.left() - 8.0 - view_btn_w,
                                        header_r.top() + 13.0,
                                    ),
                                    Vec2::new(view_btn_w, 30.0),
                                );

                                let view_resp = ui
                                    .interact(view_r, Id::new("modal_view_res"), Sense::click())
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                let close_resp = ui
                                    .interact(close_r, Id::new("modal_close_btn"), Sense::click())
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);

                                p.rect_filled(
                                    view_r,
                                    6.0,
                                    if view_resp.hovered() {
                                        ORANGE_HI
                                    } else {
                                        ORANGE
                                    },
                                );
                                text_centered(
                                    &p,
                                    "view_txt",
                                    "View results",
                                    BUTTON,
                                    Color32::WHITE,
                                    view_r,
                                );

                                p.rect_filled(
                                    close_r,
                                    6.0,
                                    with_alpha(
                                        Color32::WHITE,
                                        if close_resp.hovered() { 0.12 } else { 0.06 },
                                    ),
                                );
                                p.rect_stroke(
                                    close_r,
                                    6.0,
                                    Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12)),
                                );
                                text_centered(
                                    &p,
                                    "close_txt",
                                    "Close",
                                    BUTTON,
                                    Color32::WHITE,
                                    close_r,
                                );

                                if view_resp.clicked() {
                                    navigate_to = Some(ActiveTab::Overview);
                                    close_modal = true;
                                }
                                if close_resp.clicked() {
                                    close_modal = true;
                                }
                            } else {
                                // Pause / Resume (glass), Cancel scan (error tint), Minimise icon (—)
                                let min_w = 32.0;
                                let cancel_w = 98.0;
                                let pause_label = if progress.is_paused {
                                    "Resume"
                                } else {
                                    "Pause"
                                };
                                let pause_w = 76.0;

                                let min_r = Rect::from_min_size(
                                    Pos2::new(header_r.right() - min_w, header_r.top() + 13.0),
                                    Vec2::new(min_w, 30.0),
                                );
                                let cancel_r = Rect::from_min_size(
                                    Pos2::new(min_r.left() - 8.0 - cancel_w, header_r.top() + 13.0),
                                    Vec2::new(cancel_w, 30.0),
                                );
                                let pause_r = Rect::from_min_size(
                                    Pos2::new(
                                        cancel_r.left() - 8.0 - pause_w,
                                        header_r.top() + 13.0,
                                    ),
                                    Vec2::new(pause_w, 30.0),
                                );

                                let pause_resp = ui
                                    .interact(pause_r, Id::new("modal_pause_btn"), Sense::click())
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                let cancel_resp = ui
                                    .interact(cancel_r, Id::new("modal_cancel_btn"), Sense::click())
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                let min_resp = ui
                                    .interact(min_r, Id::new("modal_min_btn"), Sense::click())
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text("Minimise (scan continues in background)");

                                p.rect_filled(
                                    pause_r,
                                    6.0,
                                    with_alpha(
                                        Color32::WHITE,
                                        if pause_resp.hovered() { 0.12 } else { 0.06 },
                                    ),
                                );
                                p.rect_stroke(
                                    pause_r,
                                    6.0,
                                    Stroke::new(1.0, with_alpha(Color32::WHITE, 0.14)),
                                );
                                text_centered(
                                    &p,
                                    "pause_txt",
                                    pause_label,
                                    BUTTON,
                                    Color32::WHITE,
                                    pause_r,
                                );

                                let err_col = Color32::from_rgb(0xFF, 0x8F, 0x8A);
                                p.rect_filled(
                                    cancel_r,
                                    6.0,
                                    with_alpha(
                                        err_col,
                                        if cancel_resp.hovered() { 0.18 } else { 0.10 },
                                    ),
                                );
                                p.rect_stroke(
                                    cancel_r,
                                    6.0,
                                    Stroke::new(1.0, with_alpha(err_col, 0.35)),
                                );
                                text_centered(
                                    &p,
                                    "cancel_txt",
                                    "Cancel scan",
                                    BUTTON,
                                    err_col,
                                    cancel_r,
                                );

                                p.rect_filled(
                                    min_r,
                                    6.0,
                                    with_alpha(
                                        Color32::WHITE,
                                        if min_resp.hovered() { 0.12 } else { 0.06 },
                                    ),
                                );
                                p.rect_stroke(
                                    min_r,
                                    6.0,
                                    Stroke::new(1.0, with_alpha(Color32::WHITE, 0.14)),
                                );
                                text_centered(&p, "min_txt", "—", BUTTON, Color32::WHITE, min_r);

                                if pause_resp.clicked() {
                                    on_toggle_pause();
                                }
                                if cancel_resp.clicked() {
                                    on_cancel();
                                }
                                if min_resp.clicked() {
                                    close_modal = true;
                                }
                            }

                            ui.add_space(8.0);
                            p.hline(
                                header_r.x_range(),
                                header_r.bottom() + 4.0,
                                Stroke::new(1.0, with_alpha(Color32::WHITE, 0.06)),
                            );
                            ui.add_space(8.0);

                            // ───────────── 2. Hero Card (Lit Element) ─────────────
                            let hero_h = 138.0;
                            let (hero_r, _) =
                                ui.allocate_exact_size(Vec2::new(total_w, hero_h), Sense::hover());
                            glass_card(&p, hero_r, 16.0, true, 0.12);

                            // Estimate denominator & honest progress
                            let (drive_fs, drive_mount, drive_cap) =
                                cached_drive_details(ui, target_path);
                            let target_is_mount_root =
                                target_path == "/" || target_path == drive_mount;
                            let drive_used_bytes = drive_cap.map(|(used, _)| used);

                            let target_p = Path::new(target_path);
                            let last_scan_bytes = if let Some((ref cached_target, bytes)) =
                                state.cached_last_scan
                            {
                                if cached_target == target_path {
                                    bytes
                                } else {
                                    let bytes =
                                        crate::history::StorageHistoryManager::load_snapshots()
                                            .into_iter()
                                            .find(|s| Path::new(&s.root_path) == target_p)
                                            .map(|s| s.total_size_bytes);
                                    state.cached_last_scan = Some((target_path.to_string(), bytes));
                                    bytes
                                }
                            } else {
                                let bytes = crate::history::StorageHistoryManager::load_snapshots()
                                    .into_iter()
                                    .find(|s| Path::new(&s.root_path) == target_p)
                                    .map(|s| s.total_size_bytes);
                                state.cached_last_scan = Some((target_path.to_string(), bytes));
                                bytes
                            };
                            let est = estimate_total(
                                last_scan_bytes,
                                target_is_mount_root,
                                drive_used_bytes,
                            );
                            let frac = progress_fraction(
                                progress.scanned_bytes,
                                &est,
                                progress.is_complete,
                            );

                            // Volume ring on the left (radius 54)
                            let ring_center =
                                Pos2::new(hero_r.left() + CARD_PAD_X + 54.0, hero_r.center().y);
                            let phase = (ui.input(|i| i.time) * 1.5) as f32 % 1.0;
                            let pct_label =
                                frac.map(|f| format!("{}%", (f * 100.0).round() as u32));
                            let ring_label = if let Some(ref s) = pct_label {
                                (s.as_str(), "SCANNED")
                            } else if progress.is_complete {
                                ("100%", "COMPLETE")
                            } else {
                                ("…", "SCANNING")
                            };
                            if let Some(f) = frac {
                                volume_ring(
                                    &p,
                                    ring_center,
                                    54.0,
                                    f,
                                    RingTone::Normal,
                                    Some(ring_label),
                                );
                            } else {
                                volume_ring_indeterminate(
                                    &p,
                                    ring_center,
                                    54.0,
                                    phase,
                                    RingTone::Normal,
                                    Some(ring_label),
                                );
                            }

                            // Right side of hero card
                            let hero_right_x = ring_center.x + 54.0 + 20.0;
                            let hero_right_w =
                                (hero_r.right() - CARD_PAD_X - hero_right_x).max(100.0);

                            // Eyebrow + path + copy button
                            let eye_r = Rect::from_min_size(
                                Pos2::new(hero_right_x, hero_r.top() + 14.0),
                                Vec2::new(hero_right_w, 16.0),
                            );
                            text_row_left(
                                &p,
                                "hero_eye",
                                if progress.is_complete {
                                    "SCAN COMPLETE"
                                } else {
                                    "CURRENTLY SCANNING"
                                },
                                EYEBROW,
                                grey(140),
                                hero_right_x,
                                eye_r,
                                Some(140.0),
                            );

                            let path_text =
                                ellipsize_path(&progress.current_path, home_dir.as_deref(), 50);
                            let path_r = Rect::from_min_size(
                                Pos2::new(hero_right_x + 140.0, hero_r.top() + 14.0),
                                Vec2::new(hero_right_w - 170.0, 16.0),
                            );
                            text_row_left(
                                &p,
                                "hero_curr_path",
                                &path_text,
                                MONO,
                                Color32::WHITE,
                                hero_right_x + 140.0,
                                path_r,
                                Some(hero_right_w - 170.0),
                            );

                            let copy_r = Rect::from_min_size(
                                Pos2::new(hero_r.right() - CARD_PAD_X - 22.0, hero_r.top() + 12.0),
                                Vec2::splat(20.0),
                            );
                            let copy_resp = ui
                                .interact(copy_r, Id::new("hero_copy_path"), Sense::click())
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Copy path to clipboard");
                            if copy_resp.hovered() {
                                p.rect_filled(copy_r, 4.0, with_alpha(Color32::WHITE, 0.08));
                            }
                            text_centered(&p, "copy_glyph", "📋", CAPTION, Color32::WHITE, copy_r);
                            if copy_resp.clicked() {
                                ui.ctx().copy_text(progress.current_path.clone());
                            }

                            // Progress bar
                            let bar_y = hero_r.top() + 38.0;
                            let bar_r = Rect::from_min_size(
                                Pos2::new(hero_right_x, bar_y),
                                Vec2::new(hero_right_w, 8.0),
                            );
                            scan_progress_bar(&p, bar_r, frac, phase);

                            // Line below progress bar: sizes + source tag + ETA
                            let meta_y = bar_y + 12.0;
                            let size_str = if let Some(tot) = est.total_bytes {
                                if progress.scanned_bytes >= tot && !progress.is_complete {
                                    format!("{} scanned", fmt_size(progress.scanned_bytes))
                                } else {
                                    format!(
                                        "{} of ~{}",
                                        fmt_size(progress.scanned_bytes),
                                        fmt_size(tot)
                                    )
                                }
                            } else {
                                format!("{} scanned", fmt_size(progress.scanned_bytes))
                            };
                            let meta_r = Rect::from_min_size(
                                Pos2::new(hero_right_x, meta_y),
                                Vec2::new(200.0, 16.0),
                            );
                            let s_rect = text_row_left(
                                &p,
                                "meta_size",
                                &size_str,
                                ITEM,
                                Color32::WHITE,
                                hero_right_x,
                                meta_r,
                                Some(180.0),
                            );

                            // Source pill
                            let tag_x = s_rect.right() + 8.0;
                            let (tag_str, tag_w) = if progress.scanned_bytes
                                >= est.total_bytes.unwrap_or(u64::MAX)
                                && !progress.is_complete
                            {
                                ("indexing remainder…", 136.0)
                            } else {
                                match est.source {
                                    EstimateSource::LastScan => {
                                        ("estimated from your last scan", 176.0)
                                    }
                                    EstimateSource::DriveUsed => {
                                        ("estimated from drive usage", 164.0)
                                    }
                                    EstimateSource::Unknown => ("estimating…", 88.0),
                                }
                            };
                            let tag_r = Rect::from_min_size(
                                Pos2::new(tag_x, meta_y),
                                Vec2::new(tag_w, 16.0),
                            );
                            p.rect_filled(tag_r, 8.0, with_alpha(ORANGE, 0.12));
                            p.rect_stroke(tag_r, 8.0, Stroke::new(1.0, with_alpha(ORANGE, 0.28)));
                            text_centered(&p, "source_tag", tag_str, CAPTION, ORANGE_HI, tag_r);

                            // ETA (right aligned)
                            let eta_val = eta_seconds(
                                progress.scanned_bytes,
                                &est,
                                state.telemetry.rate_meter.current_bps(),
                                progress.elapsed_secs,
                            );
                            let eta_str = if progress.is_complete {
                                "Complete".to_string()
                            } else if let Some(sec) = eta_val {
                                format!("~{:.0}s left", sec)
                            } else {
                                "estimating…".to_string()
                            };
                            let eta_r = Rect::from_min_size(
                                Pos2::new(hero_r.right() - CARD_PAD_X - 120.0, meta_y),
                                Vec2::new(120.0, 16.0),
                            );
                            text_row_right(
                                &p,
                                "eta_txt",
                                &eta_str,
                                ITEM,
                                grey(180),
                                hero_r.right() - CARD_PAD_X,
                                eta_r,
                            );

                            // Four Stat Tiles
                            let tiles_y = hero_r.top() + 74.0;
                            let tile_h = 48.0;
                            let tile_gap = 10.0;
                            let tile_w = (hero_right_w - 3.0 * tile_gap) / 4.0;
                            let t1 = Rect::from_min_size(
                                Pos2::new(hero_right_x, tiles_y),
                                Vec2::new(tile_w, tile_h),
                            );
                            let t2 = Rect::from_min_size(
                                Pos2::new(t1.right() + tile_gap, tiles_y),
                                Vec2::new(tile_w, tile_h),
                            );
                            let t3 = Rect::from_min_size(
                                Pos2::new(t2.right() + tile_gap, tiles_y),
                                Vec2::new(tile_w, tile_h),
                            );
                            let t4 = Rect::from_min_size(
                                Pos2::new(t3.right() + tile_gap, tiles_y),
                                Vec2::new(tile_w, tile_h),
                            );

                            stat_tile(&p, t1, "SPACE SCANNED", &fmt_size(progress.scanned_bytes));
                            stat_tile(
                                &p,
                                t2,
                                "FILES",
                                &format_number_commas(progress.scanned_files),
                            );
                            stat_tile(
                                &p,
                                t3,
                                "FOLDERS",
                                &format_number_commas(progress.scanned_dirs),
                            );
                            stat_tile(&p, t4, "ELAPSED", &format_duration(progress.elapsed_secs));

                            ui.add_space(GAP);

                            // ───────────── 3. Three Equal Panels ─────────────
                            let is_wide = total_w >= 880.0;
                            let panel_h = 195.0;

                            if is_wide {
                                let col_w = (total_w - 2.0 * GAP) / 3.0;
                                let p1_r =
                                    Rect::from_min_size(ui.cursor().min, Vec2::new(col_w, panel_h));
                                let p2_r = Rect::from_min_size(
                                    Pos2::new(p1_r.right() + GAP, p1_r.top()),
                                    Vec2::new(col_w, panel_h),
                                );
                                let p3_r = Rect::from_min_size(
                                    Pos2::new(p2_r.right() + GAP, p1_r.top()),
                                    Vec2::new(col_w, panel_h),
                                );

                                render_throughput_panel(ui, p1_r, progress, &state.telemetry);
                                render_found_so_far_panel(ui, p2_r, progress);
                                render_activity_panel(
                                    ui,
                                    p3_r,
                                    progress,
                                    state.activity_tab,
                                    &mut state.activity_tab,
                                );

                                ui.advance_cursor_after_rect(Rect::from_min_size(
                                    p1_r.min,
                                    Vec2::new(total_w, panel_h),
                                ));
                            } else {
                                let (p1_r, _) = ui.allocate_exact_size(
                                    Vec2::new(total_w, panel_h),
                                    Sense::hover(),
                                );
                                render_throughput_panel(ui, p1_r, progress, &state.telemetry);
                                ui.add_space(GAP);

                                let (p2_r, _) = ui.allocate_exact_size(
                                    Vec2::new(total_w, panel_h),
                                    Sense::hover(),
                                );
                                render_found_so_far_panel(ui, p2_r, progress);
                                ui.add_space(GAP);

                                let (p3_r, _) = ui.allocate_exact_size(
                                    Vec2::new(total_w, panel_h),
                                    Sense::hover(),
                                );
                                render_activity_panel(
                                    ui,
                                    p3_r,
                                    progress,
                                    state.activity_tab,
                                    &mut state.activity_tab,
                                );
                            }

                            ui.add_space(GAP);

                            // ───────────── 4. Bottom Strip (3 Compact Cards) ─────────────
                            let strip_h = 140.0;

                            if is_wide {
                                let col_w = (total_w - 2.0 * GAP) / 3.0;
                                let b1_r =
                                    Rect::from_min_size(ui.cursor().min, Vec2::new(col_w, strip_h));
                                let b2_r = Rect::from_min_size(
                                    Pos2::new(b1_r.right() + GAP, b1_r.top()),
                                    Vec2::new(col_w, strip_h),
                                );
                                let b3_r = Rect::from_min_size(
                                    Pos2::new(b2_r.right() + GAP, b1_r.top()),
                                    Vec2::new(col_w, strip_h),
                                );

                                render_drive_card(ui, b1_r, &drive_fs, &drive_mount, drive_cap);
                                render_skipped_card(ui, b2_r, progress, on_elevate);
                                render_after_scan_card(
                                    ui,
                                    b3_r,
                                    progress.is_complete,
                                    &mut navigate_to,
                                    &mut close_modal,
                                );

                                ui.advance_cursor_after_rect(Rect::from_min_size(
                                    b1_r.min,
                                    Vec2::new(total_w, strip_h),
                                ));
                            } else {
                                let (b1_r, _) = ui.allocate_exact_size(
                                    Vec2::new(total_w, strip_h),
                                    Sense::hover(),
                                );
                                render_drive_card(ui, b1_r, &drive_fs, &drive_mount, drive_cap);
                                ui.add_space(GAP);

                                let (b2_r, _) = ui.allocate_exact_size(
                                    Vec2::new(total_w, strip_h),
                                    Sense::hover(),
                                );
                                render_skipped_card(ui, b2_r, progress, on_elevate);
                                ui.add_space(GAP);

                                let (b3_r, _) = ui.allocate_exact_size(
                                    Vec2::new(total_w, strip_h),
                                    Sense::hover(),
                                );
                                render_after_scan_card(
                                    ui,
                                    b3_r,
                                    progress.is_complete,
                                    &mut navigate_to,
                                    &mut close_modal,
                                );
                            }

                            ui.add_space(14.0);
                        });
                    });

                    if close_modal {
                        state.is_open = false;
                    }
                    if let Some(tab) = navigate_to {
                        state.is_open = false;
                        on_navigate(tab);
                    }
                });
        });
}

// ─────────────────────────────────────────────────────────────────────────────
// Sub-panels
// ─────────────────────────────────────────────────────────────────────────────

fn render_throughput_panel(
    ui: &mut Ui,
    rect: Rect,
    progress: &ScanProgress,
    telemetry: &ScanTelemetry,
) {
    let p = ui.painter().clone();
    glass_card(&p, rect, CARD_RADIUS, false, 0.0);

    let inner_x = rect.left() + CARD_PAD_X;
    let inner_w = rect.width() - 2.0 * CARD_PAD_X;
    let top_y = rect.top() + CARD_PAD_Y;

    let title_r = Rect::from_min_size(Pos2::new(inner_x, top_y), Vec2::new(inner_w, 18.0));
    text_row_left(
        &p,
        "tp_title",
        "Live Throughput",
        TITLE,
        Color32::WHITE,
        inner_x,
        title_r,
        Some(inner_w),
    );

    // Big numbers: current & average rate
    let cur_bps = telemetry.rate_meter.current_bps();
    let avg_bps = if progress.elapsed_secs > 0.05 {
        progress.scanned_bytes as f64 / progress.elapsed_secs
    } else {
        0.0
    };

    let cur_str = format_rate_human(cur_bps);
    let avg_str = format!("avg: {}", format_rate_human(avg_bps));

    let stat_y = top_y + 24.0;
    let cur_r = Rect::from_min_size(Pos2::new(inner_x, stat_y), Vec2::new(140.0, 22.0));
    let t_rect = text_row_left(
        &p,
        "cur_tp",
        &cur_str,
        TITLE,
        ORANGE_HI,
        inner_x,
        cur_r,
        Some(140.0),
    );

    let avg_r = Rect::from_min_size(
        Pos2::new(t_rect.right() + 10.0, stat_y + 2.0),
        Vec2::new(140.0, 16.0),
    );
    text_row_left(
        &p,
        "avg_tp",
        &avg_str,
        CAPTION,
        grey(150),
        t_rect.right() + 10.0,
        avg_r,
        Some(140.0),
    );

    // Sparkline Graph
    let chart_y = stat_y + 26.0;
    let chart_h = 60.0;
    let chart_r = Rect::from_min_size(Pos2::new(inner_x, chart_y), Vec2::new(inner_w, chart_h));

    p.rect_filled(chart_r, 6.0, with_alpha(Color32::BLACK, 0.25));
    p.rect_stroke(
        chart_r,
        6.0,
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.06)),
    );

    let samples: Vec<f32> = telemetry.sparkline.iter().collect();
    if samples.len() >= 2 {
        let max_val = samples.iter().copied().fold(1024.0_f32, f32::max);
        let n = samples.len();
        let step_x = chart_r.width() / (n - 1) as f32;

        let pts: Vec<Pos2> = samples
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let x = chart_r.left() + i as f32 * step_x;
                let norm = (v / max_val).clamp(0.0, 1.0);
                let y = chart_r.bottom() - 4.0 - norm * (chart_h - 10.0);
                Pos2::new(x, y)
            })
            .collect();

        // Area mesh
        let mut mesh = egui::epaint::Mesh::default();
        for i in 0..pts.len() - 1 {
            let p0 = pts[i];
            let p1 = pts[i + 1];
            let b0 = Pos2::new(p0.x, chart_r.bottom() - 2.0);
            let b1 = Pos2::new(p1.x, chart_r.bottom() - 2.0);

            let idx = mesh.vertices.len() as u32;
            mesh.vertices.push(egui::epaint::Vertex {
                pos: p0,
                uv: Pos2::ZERO,
                color: with_alpha(ORANGE, 0.35),
            });
            mesh.vertices.push(egui::epaint::Vertex {
                pos: p1,
                uv: Pos2::ZERO,
                color: with_alpha(ORANGE, 0.35),
            });
            mesh.vertices.push(egui::epaint::Vertex {
                pos: b1,
                uv: Pos2::ZERO,
                color: with_alpha(ORANGE, 0.02),
            });
            mesh.vertices.push(egui::epaint::Vertex {
                pos: b0,
                uv: Pos2::ZERO,
                color: with_alpha(ORANGE, 0.02),
            });
            mesh.add_triangle(idx, idx + 1, idx + 2);
            mesh.add_triangle(idx, idx + 2, idx + 3);
        }
        p.add(mesh);

        // Line stroke
        for i in 0..pts.len() - 1 {
            p.line_segment([pts[i], pts[i + 1]], Stroke::new(1.8, ORANGE));
        }

        // Lit last point
        if let Some(&last_p) = pts.last() {
            p.circle_filled(last_p, 6.0, with_alpha(ORANGE, 0.20));
            p.circle_filled(last_p, 3.5, with_alpha(ORANGE, 0.40));
            p.circle_filled(last_p, 2.0, Color32::WHITE);
        }
    }

    // Bottom sub-stats
    let sub_y = chart_r.bottom() + 8.0;
    let files_per_sec = if progress.elapsed_secs > 0.1 {
        progress.scanned_files as f64 / progress.elapsed_secs
    } else {
        0.0
    };
    let dirs_per_sec = if progress.elapsed_secs > 0.1 {
        progress.scanned_dirs as f64 / progress.elapsed_secs
    } else {
        0.0
    };

    let rate_desc = format!(
        "{:.0} files/s · {:.0} folders/s",
        files_per_sec, dirs_per_sec
    );
    let sub_r = Rect::from_min_size(Pos2::new(inner_x, sub_y), Vec2::new(inner_w, 16.0));
    text_row_left(
        &p,
        "tp_rates",
        &rate_desc,
        MONO,
        grey(150),
        inner_x,
        sub_r,
        Some(inner_w),
    );
}

fn render_found_so_far_panel(ui: &mut Ui, rect: Rect, progress: &ScanProgress) {
    let p = ui.painter().clone();
    glass_card(&p, rect, CARD_RADIUS, false, 0.0);

    let inner_x = rect.left() + CARD_PAD_X;
    let inner_w = rect.width() - 2.0 * CARD_PAD_X;
    let top_y = rect.top() + CARD_PAD_Y;

    let title_r = Rect::from_min_size(Pos2::new(inner_x, top_y), Vec2::new(inner_w, 18.0));
    text_row_left(
        &p,
        "found_title",
        "Found So Far",
        TITLE,
        Color32::WHITE,
        inner_x,
        title_r,
        Some(inner_w),
    );

    let cap_r = Rect::from_min_size(Pos2::new(inner_x, top_y + 18.0), Vec2::new(inner_w, 14.0));
    text_row_left(
        &p,
        "found_cap",
        "Bytes indexed so far, not total drive usage",
        CAPTION,
        grey(140),
        inner_x,
        cap_r,
        Some(inner_w),
    );

    // Donut & Legend
    let content_y = top_y + 38.0;
    let donut_c = Pos2::new(inner_x + 42.0, content_y + 44.0);

    // Prepare slices from category_bytes
    let total_cat_bytes: u64 = progress.category_bytes.iter().map(|(_, b)| *b).sum();
    let mut segs: Vec<(f32, Color32)> = Vec::new();
    let mut legend_items: Vec<(String, u64, Color32)> = Vec::new();

    for (i, (cat, bytes)) in progress.category_bytes.iter().take(6).enumerate() {
        let col = ramp(i);
        segs.push((*bytes as f32, col));
        legend_items.push((cat.display_name().to_string(), *bytes, col));
    }

    if segs.is_empty() {
        segs.push((1.0, with_alpha(Color32::WHITE, 0.15)));
    }

    donut(&p, donut_c, 36.0, 8.0, &segs, 0.04, None, None);

    // Legend on right of donut
    let leg_x = donut_c.x + 46.0;
    let leg_w = (rect.right() - CARD_PAD_X - leg_x).max(80.0);

    for (i, (name, bytes, col)) in legend_items.iter().enumerate() {
        let row_y = content_y + i as f32 * 16.0;
        let dot_r = Rect::from_min_size(Pos2::new(leg_x, row_y + 4.0), Vec2::splat(6.0));
        p.rect_filled(dot_r, 3.0, *col);

        let name_r = Rect::from_min_size(
            Pos2::new(leg_x + 12.0, row_y),
            Vec2::new(leg_w - 70.0, 14.0),
        );
        text_row_left(
            &p,
            "leg_name",
            name,
            CAPTION,
            Color32::WHITE,
            leg_x + 12.0,
            name_r,
            Some(leg_w - 70.0),
        );

        let size_str = fmt_size(*bytes);
        let val_r = Rect::from_min_size(
            Pos2::new(rect.right() - CARD_PAD_X - 60.0, row_y),
            Vec2::new(60.0, 14.0),
        );
        text_row_right(
            &p,
            "leg_val",
            &size_str,
            MONO,
            grey(160),
            rect.right() - CARD_PAD_X,
            val_r,
        );
    }
}

fn render_activity_panel(
    ui: &mut Ui,
    rect: Rect,
    progress: &ScanProgress,
    active_tab: usize,
    set_tab: &mut usize,
) {
    let p = ui.painter().clone();
    glass_card(&p, rect, CARD_RADIUS, false, 0.0);

    let inner_x = rect.left() + CARD_PAD_X;
    let inner_w = rect.width() - 2.0 * CARD_PAD_X;
    let top_y = rect.top() + CARD_PAD_Y;

    // Segmented tab: ["Recent", "Largest so far"]
    let seg_w = 190.0;
    let seg_rects = segmented(
        &p,
        Pos2::new(inner_x, top_y),
        &["Recent", "Largest so far"],
        active_tab,
    );
    for (i, sr) in seg_rects.iter().enumerate() {
        let resp = ui
            .interact(*sr, Id::new(("act_tab", i)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            *set_tab = i;
        }
    }

    let rows_y = top_y + 36.0;
    let home_dir = std::env::var("HOME").ok();

    if active_tab == 0 {
        // Recent paths
        if progress.recent_paths.is_empty() {
            let empty_r =
                Rect::from_min_size(Pos2::new(inner_x, rows_y + 20.0), Vec2::new(inner_w, 20.0));
            text_centered(
                &p,
                "empty_rec",
                "No recent activity yet",
                CAPTION,
                grey(140),
                empty_r,
            );
        } else {
            for (i, (path, age)) in progress.recent_paths.iter().take(6).enumerate() {
                let row_y = rows_y + i as f32 * 17.0;
                let path_str = ellipsize_path(path, home_dir.as_deref(), 34);
                let row_r =
                    Rect::from_min_size(Pos2::new(inner_x, row_y), Vec2::new(inner_w - 55.0, 16.0));
                text_row_left(
                    &p,
                    "rec_p",
                    &path_str,
                    MONO,
                    Color32::WHITE,
                    inner_x,
                    row_r,
                    Some(inner_w - 55.0),
                );

                let age_str = if *age > 0.0 {
                    format!("{:.0}s ago", age)
                } else {
                    "".to_string()
                };
                let age_r = Rect::from_min_size(
                    Pos2::new(rect.right() - CARD_PAD_X - 50.0, row_y),
                    Vec2::new(50.0, 16.0),
                );
                text_row_right(
                    &p,
                    "rec_age",
                    &age_str,
                    MONO,
                    grey(140),
                    rect.right() - CARD_PAD_X,
                    age_r,
                );
            }
        }
    } else {
        // Largest so far
        if progress.top_dirs.is_empty() {
            let empty_r =
                Rect::from_min_size(Pos2::new(inner_x, rows_y + 20.0), Vec2::new(inner_w, 20.0));
            text_centered(
                &p,
                "empty_top",
                "No high-capacity directories discovered yet",
                CAPTION,
                grey(140),
                empty_r,
            );
        } else {
            for (i, (path, bytes)) in progress.top_dirs.iter().take(6).enumerate() {
                let row_y = rows_y + i as f32 * 17.0;
                let path_str = ellipsize_path(path, home_dir.as_deref(), 34);
                let row_r =
                    Rect::from_min_size(Pos2::new(inner_x, row_y), Vec2::new(inner_w - 65.0, 16.0));
                text_row_left(
                    &p,
                    "top_p",
                    &path_str,
                    MONO,
                    Color32::WHITE,
                    inner_x,
                    row_r,
                    Some(inner_w - 65.0),
                );

                let size_str = fmt_size(*bytes);
                let val_r = Rect::from_min_size(
                    Pos2::new(rect.right() - CARD_PAD_X - 60.0, row_y),
                    Vec2::new(60.0, 16.0),
                );
                text_row_right(
                    &p,
                    "top_val",
                    &size_str,
                    MONO,
                    grey(160),
                    rect.right() - CARD_PAD_X,
                    val_r,
                );
            }
        }
    }
}

fn render_drive_card(ui: &mut Ui, rect: Rect, fs: &str, mount: &str, cap: Option<(u64, u64)>) {
    let p = ui.painter().clone();
    glass_card(&p, rect, CARD_RADIUS, false, 0.0);

    let inner_x = rect.left() + CARD_PAD_X;
    let inner_w = rect.width() - 2.0 * CARD_PAD_X;
    let top_y = rect.top() + CARD_PAD_Y;

    let title_str = format!("Drive ({})", fs);
    let title_r = Rect::from_min_size(Pos2::new(inner_x, top_y), Vec2::new(inner_w, 18.0));
    text_row_left(
        &p,
        "drv_title",
        &title_str,
        TITLE,
        Color32::WHITE,
        inner_x,
        title_r,
        Some(inner_w),
    );

    let mount_r = Rect::from_min_size(Pos2::new(inner_x, top_y + 18.0), Vec2::new(inner_w, 14.0));
    text_row_left(
        &p,
        "drv_mount",
        mount,
        MONO,
        grey(150),
        inner_x,
        mount_r,
        Some(inner_w),
    );

    if let Some((used, total)) = cap {
        let frac = if total > 0 {
            (used as f32 / total as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let free = total.saturating_sub(used);

        let bar_y = top_y + 40.0;
        let bar_r = Rect::from_min_size(Pos2::new(inner_x, bar_y), Vec2::new(inner_w, 8.0));
        p.rect_filled(bar_r, 4.0, with_alpha(Color32::WHITE, 0.10));

        let used_r =
            Rect::from_min_size(bar_r.min, Vec2::new(bar_r.width() * frac, bar_r.height()));
        let col = if frac >= 0.90 {
            Color32::from_rgb(0xFF, 0x8F, 0x8A)
        } else {
            ORANGE
        };
        p.rect_filled(used_r, 4.0, col);

        // Stats row: used / total
        let stat_y = bar_y + 14.0;
        let used_str = format!("{} used of {}", fmt_size(used), fmt_size(total));
        let stat_r =
            Rect::from_min_size(Pos2::new(inner_x, stat_y), Vec2::new(inner_w - 70.0, 16.0));
        text_row_left(
            &p,
            "drv_used",
            &used_str,
            CAPTION,
            grey(160),
            inner_x,
            stat_r,
            Some(inner_w - 70.0),
        );

        // Free pill
        let free_str = format!("{} free", fmt_size(free));
        let pill_w = 76.0;
        let pill_r = Rect::from_min_size(
            Pos2::new(rect.right() - CARD_PAD_X - pill_w, stat_y - 2.0),
            Vec2::new(pill_w, 18.0),
        );
        let pill_col = if frac >= 0.90 {
            Color32::from_rgb(0xFF, 0x8F, 0x8A)
        } else {
            Color32::from_rgb(0x6F, 0xD9, 0x8A)
        };
        p.rect_filled(pill_r, 9.0, with_alpha(pill_col, 0.14));
        p.rect_stroke(pill_r, 9.0, Stroke::new(1.0, with_alpha(pill_col, 0.35)));
        text_centered(&p, "free_pill", &free_str, CAPTION, pill_col, pill_r);
    }
}

fn render_skipped_card(
    ui: &mut Ui,
    rect: Rect,
    progress: &ScanProgress,
    on_elevate: &mut dyn FnMut(),
) {
    let p = ui.painter().clone();
    glass_card(&p, rect, CARD_RADIUS, false, 0.0);

    let inner_x = rect.left() + CARD_PAD_X;
    let inner_w = rect.width() - 2.0 * CARD_PAD_X;
    let top_y = rect.top() + CARD_PAD_Y;

    let title_r = Rect::from_min_size(Pos2::new(inner_x, top_y), Vec2::new(inner_w - 70.0, 18.0));
    text_row_left(
        &p,
        "skip_title",
        "Skipped Locations",
        TITLE,
        Color32::WHITE,
        inner_x,
        title_r,
        Some(inner_w - 70.0),
    );

    if progress.total_issues == 0 {
        // Compact 1-line state
        let pill_r = Rect::from_min_size(
            Pos2::new(rect.right() - CARD_PAD_X - 60.0, top_y),
            Vec2::new(60.0, 18.0),
        );
        p.rect_filled(
            pill_r,
            9.0,
            with_alpha(Color32::from_rgb(0x6F, 0xD9, 0x8A), 0.14),
        );
        text_centered(
            &p,
            "ok_iss",
            "0 issues",
            CAPTION,
            Color32::from_rgb(0x6F, 0xD9, 0x8A),
            pill_r,
        );

        let msg_y = top_y + 36.0;
        let msg_r = Rect::from_min_size(Pos2::new(inner_x, msg_y), Vec2::new(inner_w, 24.0));
        text_row_left(
            &p,
            "ok_msg",
            "✓ All scanned locations accessible. No permission or I/O timeouts.",
            CAPTION,
            grey(150),
            inner_x,
            msg_r,
            Some(inner_w),
        );
    } else {
        // Expandable / issue summary
        let pill_str = format!("{} issues", progress.total_issues);
        let pill_r = Rect::from_min_size(
            Pos2::new(rect.right() - CARD_PAD_X - 74.0, top_y),
            Vec2::new(74.0, 18.0),
        );
        let warn_col = Color32::from_rgb(0xF6, 0xAD, 0x55);
        p.rect_filled(pill_r, 9.0, with_alpha(warn_col, 0.14));
        p.rect_stroke(pill_r, 9.0, Stroke::new(1.0, with_alpha(warn_col, 0.35)));
        text_centered(&p, "iss_pill", &pill_str, CAPTION, warn_col, pill_r);

        let mut has_perm = false;
        let mut row_idx = 0;
        for issue in progress.issues.iter().take(3) {
            if issue.issue_type == ScanIssueType::PermissionDenied {
                has_perm = true;
            }
            let row_y = top_y + 24.0 + row_idx as f32 * 16.0;
            let path_str = issue.path.display().to_string();
            let row_r = Rect::from_min_size(Pos2::new(inner_x, row_y), Vec2::new(inner_w, 14.0));
            text_row_left(
                &p,
                "iss_row",
                &path_str,
                MONO,
                grey(150),
                inner_x,
                row_r,
                Some(inner_w),
            );
            row_idx += 1;
        }

        if has_perm {
            let btn_y = rect.bottom() - CARD_PAD_Y - 24.0;
            let btn_r = Rect::from_min_size(Pos2::new(inner_x, btn_y), Vec2::new(inner_w, 24.0));
            let btn_resp = ui
                .interact(btn_r, Id::new("modal_elevate_btn"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            p.rect_filled(
                btn_r,
                6.0,
                with_alpha(ORANGE, if btn_resp.hovered() { 0.22 } else { 0.12 }),
            );
            p.rect_stroke(btn_r, 6.0, Stroke::new(1.0, with_alpha(ORANGE, 0.35)));
            text_centered(
                &p,
                "elev_txt",
                "Elevate scan with administrator privileges",
                BUTTON,
                ORANGE_HI,
                btn_r,
            );
            if btn_resp.clicked() {
                on_elevate();
            }
        }
    }
}

fn render_after_scan_card(
    ui: &mut Ui,
    rect: Rect,
    complete: bool,
    navigate_to: &mut Option<ActiveTab>,
    close_modal: &mut bool,
) {
    let p = ui.painter().clone();
    glass_card(&p, rect, CARD_RADIUS, false, 0.0);

    let inner_x = rect.left() + CARD_PAD_X;
    let inner_w = rect.width() - 2.0 * CARD_PAD_X;
    let top_y = rect.top() + CARD_PAD_Y;

    let title_r = Rect::from_min_size(Pos2::new(inner_x, top_y), Vec2::new(inner_w, 18.0));
    text_row_left(
        &p,
        "after_title",
        "After the scan",
        TITLE,
        Color32::WHITE,
        inner_x,
        title_r,
        Some(inner_w),
    );

    let cap_text = if complete {
        "Jump straight to results"
    } else {
        "Available when scan completes"
    };
    let cap_r = Rect::from_min_size(Pos2::new(inner_x, top_y + 18.0), Vec2::new(inner_w, 14.0));
    text_row_left(
        &p,
        "after_cap",
        cap_text,
        CAPTION,
        grey(140),
        inner_x,
        cap_r,
        Some(inner_w),
    );

    // 4 action buttons (2x2 grid)
    let btn_grid_y = top_y + 38.0;
    let btn_h = 28.0;
    let btn_gap = 8.0;
    let btn_w = (inner_w - btn_gap) * 0.5;

    let actions = [
        ("Storage Overview", ActiveTab::Overview),
        ("Duplicate Finder", ActiveTab::Duplicates),
        ("Cleanup & Trash", ActiveTab::SafeTrash),
        ("Volumes & Health", ActiveTab::MountPoints),
    ];

    for (idx, (label, tab)) in actions.iter().enumerate() {
        let col = idx % 2;
        let row = idx / 2;
        let x = inner_x + col as f32 * (btn_w + btn_gap);
        let y = btn_grid_y + row as f32 * (btn_h + btn_gap);
        let btn_r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(btn_w, btn_h));

        if complete {
            let resp = ui
                .interact(btn_r, Id::new(("after_btn", idx)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            p.rect_filled(
                btn_r,
                6.0,
                with_alpha(Color32::WHITE, if resp.hovered() { 0.12 } else { 0.06 }),
            );
            p.rect_stroke(
                btn_r,
                6.0,
                Stroke::new(1.0, with_alpha(Color32::WHITE, 0.14)),
            );
            text_centered(&p, "after_lbl", label, BUTTON, Color32::WHITE, btn_r);
            if resp.clicked() {
                *navigate_to = Some(*tab);
                *close_modal = true;
            }
        } else {
            let _ = ui
                .interact(btn_r, Id::new(("after_btn", idx)), Sense::hover())
                .on_hover_text("Available when scan completes");
            p.rect_filled(btn_r, 6.0, with_alpha(Color32::WHITE, 0.02));
            p.rect_stroke(
                btn_r,
                6.0,
                Stroke::new(1.0, with_alpha(Color32::WHITE, 0.04)),
            );
            text_centered(&p, "after_lbl", label, BUTTON, grey(100), btn_r);
        }
    }
}
