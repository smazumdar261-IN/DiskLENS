use crate::app::ActiveTab;
use crate::models::{
    format_number_commas, format_rate_human, format_size, ScanIssueType, ScanProgress,
};
use crate::theme::{truncate_middle, AppTheme};
use eframe::egui::{self, Color32, Margin, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use std::time::{Duration, Instant};
use sysinfo::Disks;

pub fn render_scanning_view(
    ui: &mut Ui,
    target_path: &str,
    progress: &ScanProgress,
    dark_mode: bool,
    issue_filter: &mut Option<ScanIssueType>,
    on_toggle_pause: &mut dyn FnMut(),
    on_cancel: &mut dyn FnMut(),
    _on_minimize: &mut dyn FnMut(),
    on_elevate: &mut dyn FnMut(),
    on_navigate: &mut dyn FnMut(ActiveTab),
) {
    let t = AppTheme::tokens(dark_mode);
    let (drive_fs, drive_mount, drive_capacity) = cached_drive_details(ui, target_path);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            let content_w = ui.available_width();
            let scrollbar_margin = ui.spacing().scroll.bar_width + 12.0_f32;
            let avail_w = (content_w - scrollbar_margin).max(320.0);
            ui.set_width(avail_w);
            let grid_gap = crate::theme::spacing::GRID_GAP;
            ui.add_space(crate::theme::spacing::PAGE_VERTICAL);

            let compact_header = avail_w < 680.0;
            if compact_header {
                ui.vertical(|ui| {
                    render_scan_title(ui, &t);
                    ui.add_space(grid_gap * 0.5);
                    ui.horizontal_wrapped(|ui| {
                        render_scan_controls(
                            ui,
                            progress.is_paused,
                            &t,
                            on_toggle_pause,
                            on_cancel,
                            false,
                        );
                    });
                });
            } else {
                ui.horizontal(|ui| {
                    render_scan_title(ui, &t);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        render_scan_controls(
                            ui,
                            progress.is_paused,
                            &t,
                            on_toggle_pause,
                            on_cancel,
                            true,
                        );
                    });
                });
            }
            ui.add_space(grid_gap);

            render_progress_card(ui, target_path, progress, drive_capacity, &t);
            ui.add_space(grid_gap);

            let width = avail_w;
            if width >= 850.0 {
                let col_w = ((width - grid_gap) * 0.5).floor();

                // 1. Accurately calculate Row 1 height including dynamic elements in Skipped Locations
                let perm_count = progress
                    .issue_counts
                    .iter()
                    .find(|(kind, _)| *kind == ScanIssueType::PermissionDenied)
                    .map(|(_, count)| *count as usize)
                    .unwrap_or_else(|| {
                        progress
                            .issues
                            .iter()
                            .filter(|i| i.issue_type == ScanIssueType::PermissionDenied)
                            .count()
                    });
                let is_systemd_dir = |path_str: &str| {
                    path_str.starts_with("/tmp/systemd-private-")
                        || path_str.starts_with("/var/tmp/systemd-private-")
                };
                let systemd_count = progress
                    .issues
                    .iter()
                    .filter(|i| is_systemd_dir(&i.path.to_string_lossy()))
                    .count();

                let elevate_extra = if perm_count > 0 { 35.0_f32 } else { 0.0_f32 };
                let cluster_extra = if systemd_count > 1 { 34.0_f32 } else { 0.0_f32 };
                let issues_h = 120.0
                    + elevate_extra
                    + cluster_extra
                    + progress.issues.len().min(8) as f32 * 24.0;
                let row_one_h = issues_h.max(280.0);

                // 2. Shared lower section height ensures Left and Right columns terminate
                // on the exact same horizontal baseline without awkward dead whitespace or overflowing.
                let drive_h = 136.0_f32;
                let mix_h = 180.0_f32;
                let lower_h = 348.0_f32;
                let perf_h = lower_h - drive_h - grid_gap;
                let after_h = lower_h - mix_h - grid_gap;

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = grid_gap;

                    // Left Column (50%): Skipped locations -> Drive details -> Scan performance · live
                    ui.allocate_ui_with_layout(
                        Vec2::new(col_w, row_one_h + grid_gap + lower_h),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.set_width(col_w);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            render_issues_card(
                                ui,
                                progress,
                                issue_filter,
                                col_w,
                                row_one_h,
                                &t,
                                on_elevate,
                            );
                            ui.add_space(grid_gap);
                            render_drive_card(
                                ui,
                                &drive_fs,
                                &drive_mount,
                                drive_capacity,
                                col_w,
                                drive_h,
                                &t,
                            );
                            ui.add_space(grid_gap);
                            render_scan_performance(ui, progress, col_w, perf_h, &t);
                        },
                    );

                    // Right Column (50%): Scanning activity -> Indexed file mix · live -> After the scan
                    ui.allocate_ui_with_layout(
                        Vec2::new(col_w, row_one_h + grid_gap + lower_h),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.set_width(col_w);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            render_activity_card(ui, progress, col_w, row_one_h, &t);
                            ui.add_space(grid_gap);
                            render_usage_card(ui, progress, col_w, mix_h, &t);
                            ui.add_space(grid_gap);
                            render_after_scan(ui, col_w, after_h, &t, on_navigate);
                        },
                    );
                });
            } else {
                render_issues_card(ui, progress, issue_filter, width, 0.0, &t, on_elevate);
                ui.add_space(grid_gap);
                render_activity_card(ui, progress, width, 0.0, &t);
                ui.add_space(grid_gap);
                render_usage_card(ui, progress, width, 0.0, &t);
                ui.add_space(grid_gap);
                render_drive_card(ui, &drive_fs, &drive_mount, drive_capacity, width, 0.0, &t);
                ui.add_space(grid_gap);
                render_scan_performance(ui, progress, width, 0.0, &t);
                ui.add_space(grid_gap);
                render_after_scan(ui, width, 0.0, &t, on_navigate);
            }
        });
}

fn render_scan_title(ui: &mut Ui, t: &crate::theme::ThemeTokens) {
    ui.vertical(|ui| {
        ui.label(
            RichText::new("Scanning your drive")
                .size(21.0)
                .strong()
                .color(t.text),
        );
        ui.label(
            RichText::new("Storage analysis in progress")
                .size(12.0)
                .color(t.text_secondary),
        );
    });
}

fn render_scan_controls(
    ui: &mut Ui,
    is_paused: bool,
    t: &crate::theme::ThemeTokens,
    on_toggle_pause: &mut dyn FnMut(),
    on_cancel: &mut dyn FnMut(),
    right_to_left: bool,
) {
    ui.spacing_mut().item_spacing.x = 8.0;
    let is_dark = t.bg_base.r() < 50;

    if right_to_left {
        // Right-to-left layout: add Cancel first (rightmost), then Pause second (to its left)
        render_cancel_button(ui, is_dark, on_cancel);
        render_pause_button(ui, is_paused, is_dark, on_toggle_pause);
    } else {
        // Left-to-right layout: add Pause first (left), then Cancel second (right)
        render_pause_button(ui, is_paused, is_dark, on_toggle_pause);
        render_cancel_button(ui, is_dark, on_cancel);
    }
}

fn render_pause_button(
    ui: &mut Ui,
    is_paused: bool,
    is_dark: bool,
    on_toggle_pause: &mut dyn FnMut(),
) {
    let pause_btn = if is_paused {
        // Paused state: Subtle dark amber tint with crisp amber stroke, pure white text
        let (bg, stroke, text_col) = if is_dark {
            (
                Color32::from_rgb(42, 32, 18),
                Stroke::new(1.2_f32, Color32::from_rgb(245, 158, 11)), // Crisp Amber #F59E0B
                Color32::WHITE,
            )
        } else {
            (
                Color32::from_rgb(254, 243, 199),
                Stroke::new(1.2_f32, Color32::from_rgb(217, 119, 6)),
                Color32::from_rgb(146, 64, 14),
            )
        };
        egui::Button::new(
            RichText::new("▶  Resume Scan")
                .size(12.5)
                .strong()
                .color(text_col),
        )
        .fill(bg)
        .stroke(stroke)
        .rounding(6.0_f32)
        .min_size(Vec2::new(114.0, 30.0))
    } else {
        // Active scanning state: Elevated slate button with crisp stroke and pure white text
        let (bg, stroke, text_col) = if is_dark {
            (
                Color32::from_rgb(24, 32, 50),
                Stroke::new(1.0_f32, Color32::from_rgb(71, 85, 105)), // Slate #475569
                Color32::WHITE,
            )
        } else {
            (
                Color32::from_rgb(241, 245, 249),
                Stroke::new(1.0_f32, Color32::from_rgb(203, 213, 225)),
                Color32::from_rgb(15, 23, 42),
            )
        };
        egui::Button::new(
            RichText::new("⏸  Pause Scan")
                .size(12.5)
                .strong()
                .color(text_col),
        )
        .fill(bg)
        .stroke(stroke)
        .rounding(6.0_f32)
        .min_size(Vec2::new(106.0, 30.0))
    };

    let pause_tooltip = if is_paused {
        "Resume disk scanning telemetry"
    } else {
        "Temporarily freeze scan telemetry and disk I/O"
    };

    if ui.add(pause_btn).on_hover_text(pause_tooltip).clicked() {
        on_toggle_pause();
    }
}

fn render_cancel_button(ui: &mut Ui, is_dark: bool, on_cancel: &mut dyn FnMut()) {
    // Destructive cancel button: Dark slate with subtle crimson tint, vibrant red border, and 100% crisp pure white text
    let (bg, stroke, text_col) = if is_dark {
        (
            Color32::from_rgb(34, 22, 28),
            Stroke::new(1.0_f32, Color32::from_rgb(239, 68, 68)), // Vivid Red #EF4444
            Color32::WHITE,
        )
    } else {
        (
            Color32::from_rgb(254, 242, 242),
            Stroke::new(1.0_f32, Color32::from_rgb(220, 38, 38)),
            Color32::from_rgb(185, 28, 28),
        )
    };

    let cancel_btn = egui::Button::new(
        RichText::new("✕  Cancel Scan")
            .size(12.5)
            .strong()
            .color(text_col),
    )
    .fill(bg)
    .stroke(stroke)
    .rounding(6.0_f32)
    .min_size(Vec2::new(108.0, 30.0));

    if ui
        .add(cancel_btn)
        .on_hover_text("Cancel scanning process and return to dashboard")
        .clicked()
    {
        on_cancel();
    }
}

#[derive(Clone, Default)]
struct ScanRateHistory {
    last_elapsed: f64,
    last_bytes: u64,
    samples: Vec<f32>,
}

fn render_scan_performance(
    ui: &mut Ui,
    p: &ScanProgress,
    _width: f32,
    min_height: f32,
    t: &crate::theme::ThemeTokens,
) {
    let history_id = egui::Id::new("scan-throughput-history");
    let mut history = ui
        .ctx()
        .data(|d| d.get_temp::<ScanRateHistory>(history_id))
        .unwrap_or_default();
    if p.elapsed_secs < history.last_elapsed || p.scanned_bytes < history.last_bytes {
        history = ScanRateHistory::default();
    }
    if p.elapsed_secs - history.last_elapsed >= 0.5
        || (history.samples.is_empty() && p.scanned_bytes > 0)
    {
        if history.last_elapsed > 0.0 && p.elapsed_secs > history.last_elapsed {
            let seconds = (p.elapsed_secs - history.last_elapsed) as f32;
            let bytes = p.scanned_bytes.saturating_sub(history.last_bytes) as f32;
            history.samples.push(bytes / seconds);
        } else if p.elapsed_secs > 0.0 && p.scanned_bytes > 0 {
            let initial_rate = (p.scanned_bytes as f64 / p.elapsed_secs) as f32;
            history.samples.push(initial_rate * 0.9);
            history.samples.push(initial_rate);
        }
        if history.samples.len() > 60 {
            history.samples.remove(0);
        }
        history.last_elapsed = p.elapsed_secs;
        history.last_bytes = p.scanned_bytes;
        ui.ctx()
            .data_mut(|d| d.insert_temp(history_id, history.clone()));
    }

    card_with_min_height(ui, "Scan performance · live", t, min_height, |ui| {
        let start_y = ui.cursor().top();
        ui.label(
            RichText::new("Indexed allocated bytes over time; this is not raw device I/O.")
                .size(9.5)
                .color(t.text_muted),
        );
        ui.add_space(6.0);

        let avg_bytes_per_sec = if p.elapsed_secs > 0.0 {
            p.scanned_bytes as f64 / p.elapsed_secs
        } else {
            0.0
        };
        let latest_rate = history
            .samples
            .last()
            .copied()
            .unwrap_or(avg_bytes_per_sec as f32);
        let files_per_sec = if p.elapsed_secs > 0.0 {
            p.scanned_files as f64 / p.elapsed_secs
        } else {
            0.0
        };
        let folders_per_sec = if p.elapsed_secs > 0.0 {
            p.scanned_dirs as f64 / p.elapsed_secs
        } else {
            0.0
        };

        let rate_str = if p.is_paused {
            format!("{} (Paused)", format_size(latest_rate as u64))
        } else {
            format!("{}/s", format_size(latest_rate as u64))
        };
        let avg_rate_str = format!("{}/s", format_size(avg_bytes_per_sec as u64));
        let files_rate_str = format!("{}/s", format_rate_human(files_per_sec));
        let dirs_rate_str = format!("{}/s", format_rate_human(folders_per_sec));

        // 1. Horizontal 4-metric strip across the top
        let stat_col_w = ((ui.available_width() - 3.0 * 8.0) / 4.0).max(60.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let metrics = [
                (
                    "CURRENT RATE",
                    rate_str,
                    if p.is_paused {
                        t.warning
                    } else {
                        Color32::from_rgb(56, 189, 248)
                    },
                ),
                ("AVERAGE RATE", avg_rate_str, t.text),
                ("FILES / SEC", files_rate_str, t.text_secondary),
                ("FOLDERS / SEC", dirs_rate_str, t.text_secondary),
            ];
            for (label, val, col) in metrics {
                ui.allocate_ui_with_layout(
                    Vec2::new(stat_col_w, 28.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.label(RichText::new(label).size(8.5).color(t.text_muted).strong());
                        ui.label(RichText::new(val).size(12.5).strong().color(col));
                    },
                );
            }
        });

        ui.add_space(8.0);

        // 2. Windows Explorer Live Throughput Graph
        let inner_target = (min_height - 28.0).max(0.0);
        let used_h = ui.cursor().top() - start_y;
        let graph_h = if min_height > 0.0 {
            (inner_target - used_h).max(85.0)
        } else {
            95.0_f32
        };
        let graph_w = ui.available_width().max(100.0);
        let (graph_rect, _) = ui.allocate_exact_size(Vec2::new(graph_w, graph_h), Sense::hover());

        // Background container
        ui.painter()
            .rect_filled(graph_rect, 6.0, Color32::from_rgb(11, 18, 30));
        ui.painter().rect_stroke(
            graph_rect,
            6.0,
            Stroke::new(1.0_f32, Color32::from_rgb(30, 41, 59)),
        );

        let left_pad = 48.0_f32;
        let right_pad = 14.0_f32;
        let top_pad = 14.0_f32;
        let bottom_pad = 16.0_f32;

        let plot_rect = Rect::from_min_max(
            Pos2::new(graph_rect.left() + left_pad, graph_rect.top() + top_pad),
            Pos2::new(
                graph_rect.right() - right_pad,
                graph_rect.bottom() - bottom_pad,
            ),
        );

        let max_sample = history.samples.iter().copied().fold(0.0_f32, f32::max);
        let peak_rate =
            (max_sample.max(avg_bytes_per_sec as f32).max(latest_rate)).max(1024.0 * 1024.0); // at least 1 MB/s ceiling

        // Y-axis gridlines & labels
        let grid_col = Color32::from_rgba_unmultiplied(148, 163, 184, 30);
        let label_col = Color32::from_rgb(100, 116, 139);

        // Top line
        ui.painter().line_segment(
            [plot_rect.left_top(), plot_rect.right_top()],
            Stroke::new(0.5_f32, grid_col),
        );
        ui.painter().text(
            Pos2::new(plot_rect.left() - 6.0, plot_rect.top()),
            egui::Align2::RIGHT_CENTER,
            format!("{}/s", format_size(peak_rate as u64)),
            egui::FontId::proportional(8.5),
            label_col,
        );

        // Mid line (50%)
        let mid_y = (plot_rect.top() + plot_rect.bottom()) * 0.5;
        ui.painter().line_segment(
            [
                Pos2::new(plot_rect.left(), mid_y),
                Pos2::new(plot_rect.right(), mid_y),
            ],
            Stroke::new(0.5_f32, grid_col),
        );
        ui.painter().text(
            Pos2::new(plot_rect.left() - 6.0, mid_y),
            egui::Align2::RIGHT_CENTER,
            format!("{}/s", format_size((peak_rate * 0.5) as u64)),
            egui::FontId::proportional(8.5),
            label_col,
        );

        // Baseline (0 B/s)
        ui.painter().line_segment(
            [plot_rect.left_bottom(), plot_rect.right_bottom()],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 50)),
        );
        ui.painter().text(
            Pos2::new(plot_rect.left() - 6.0, plot_rect.bottom()),
            egui::Align2::RIGHT_CENTER,
            "0 B/s",
            egui::FontId::proportional(8.5),
            label_col,
        );

        // X-axis labels below baseline
        ui.painter().text(
            Pos2::new(plot_rect.left(), plot_rect.bottom() + 3.0),
            egui::Align2::LEFT_TOP,
            "-30s",
            egui::FontId::proportional(8.0),
            label_col,
        );
        ui.painter().text(
            Pos2::new(plot_rect.right(), plot_rect.bottom() + 3.0),
            egui::Align2::RIGHT_TOP,
            "0s (Now)",
            egui::FontId::proportional(8.0),
            label_col,
        );

        // Points, gradient area fill, and line curve
        let samples = &history.samples;
        let stroke_col = if p.is_paused {
            Color32::from_rgb(251, 191, 36)
        } else {
            Color32::from_rgb(56, 189, 248)
        };

        if samples.len() >= 2 {
            let points: Vec<Pos2> = samples
                .iter()
                .enumerate()
                .map(|(i, &val)| {
                    let x = plot_rect.left()
                        + (i as f32 / (samples.len() - 1) as f32) * plot_rect.width();
                    let normalized = (val / peak_rate).clamp(0.01, 1.0);
                    let y = plot_rect.bottom() - normalized * plot_rect.height();
                    Pos2::new(x, y)
                })
                .collect();

            // Gradient mesh fill underneath curve
            let fill_top_col =
                Color32::from_rgba_unmultiplied(stroke_col.r(), stroke_col.g(), stroke_col.b(), 65);
            let fill_bot_col =
                Color32::from_rgba_unmultiplied(stroke_col.r(), stroke_col.g(), stroke_col.b(), 8);

            for i in 0..points.len() - 1 {
                let p1 = points[i];
                let p2 = points[i + 1];
                let b1 = Pos2::new(p1.x, plot_rect.bottom());
                let b2 = Pos2::new(p2.x, plot_rect.bottom());

                let mut mesh = egui::Mesh::default();
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: p1,
                    uv: egui::epaint::WHITE_UV,
                    color: fill_top_col,
                });
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: p2,
                    uv: egui::epaint::WHITE_UV,
                    color: fill_top_col,
                });
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: b2,
                    uv: egui::epaint::WHITE_UV,
                    color: fill_bot_col,
                });
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: b1,
                    uv: egui::epaint::WHITE_UV,
                    color: fill_bot_col,
                });
                mesh.indices = vec![0, 1, 2, 0, 2, 3];
                ui.painter().add(egui::Shape::mesh(mesh));
            }

            // Top curve stroke
            ui.painter().add(egui::Shape::line(
                points.clone(),
                Stroke::new(2.0_f32, stroke_col),
            ));

            // Leading pulse dot at latest sample on the right
            if let Some(&last_p) = points.last() {
                ui.painter().circle_stroke(
                    last_p,
                    5.5,
                    Stroke::new(
                        1.5_f32,
                        Color32::from_rgba_unmultiplied(
                            stroke_col.r(),
                            stroke_col.g(),
                            stroke_col.b(),
                            120,
                        ),
                    ),
                );
                ui.painter().circle_filled(last_p, 2.8, Color32::WHITE);
            }
        } else {
            ui.painter().text(
                plot_rect.center(),
                egui::Align2::CENTER_CENTER,
                "Sampling live transfer throughput…",
                egui::FontId::proportional(10.5),
                Color32::from_rgb(148, 163, 184),
            );
        }

        // Live Rate Watermark Badge (top-right of graph)
        let badge_text = if p.is_paused {
            "⏸ Paused".to_string()
        } else {
            format!("▲ {}", format_size(latest_rate as u64) + "/s")
        };
        let badge_font = egui::FontId::proportional(9.0);
        let galley = ui
            .painter()
            .layout_no_wrap(badge_text, badge_font, stroke_col);
        let badge_w = galley.size().x + 10.0;
        let badge_h = 16.0;
        let badge_rect = Rect::from_min_size(
            Pos2::new(plot_rect.right() - badge_w, plot_rect.top() + 4.0),
            Vec2::new(badge_w, badge_h),
        );
        ui.painter().rect_filled(
            badge_rect,
            4.0,
            Color32::from_rgba_unmultiplied(15, 23, 42, 210),
        );
        ui.painter().rect_stroke(
            badge_rect,
            4.0,
            Stroke::new(
                0.5_f32,
                Color32::from_rgba_unmultiplied(
                    stroke_col.r(),
                    stroke_col.g(),
                    stroke_col.b(),
                    100,
                ),
            ),
        );
        ui.painter().galley(
            Pos2::new(badge_rect.left() + 5.0, badge_rect.top() + 1.5),
            galley,
            stroke_col,
        );
    });
}

fn metric_value(ui: &mut Ui, label: &str, value: String, t: &crate::theme::ThemeTokens) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(10.0).strong().color(t.text_muted));
        ui.label(RichText::new(value).size(14.0).strong().color(t.text));
    });
}

fn card<R>(
    ui: &mut Ui,
    title: &str,
    t: &crate::theme::ThemeTokens,
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    card_with_min_height(ui, title, t, 0.0, body)
}

fn card_with_min_height<R>(
    ui: &mut Ui,
    title: &str,
    t: &crate::theme::ThemeTokens,
    min_height: f32,
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    egui::Frame::none()
        .fill(t.bg_elevated)
        .rounding(8.0)
        .stroke(Stroke::new(1.0_f32, t.border))
        .inner_margin(Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let start_y = ui.cursor().top();
            if !title.is_empty() {
                ui.label(RichText::new(title).size(14.0).strong().color(t.text));
                ui.add_space(8.0);
            }
            let res = body(ui);
            if min_height > 0.0 {
                let inner_target = (min_height - 28.0).max(0.0);
                let current_h = ui.cursor().top() - start_y;
                if current_h < inner_target {
                    ui.allocate_space(Vec2::new(ui.available_width(), inner_target - current_h));
                }
            }
            res
        })
        .inner
}

fn render_progress_card(
    ui: &mut Ui,
    target: &str,
    p: &ScanProgress,
    drive_capacity: Option<(u64, u64)>,
    t: &crate::theme::ThemeTokens,
) {
    card(ui, "Scan progress", t, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Target:").size(11.5).color(t.text_muted));
            ui.add(
                egui::Label::new(
                    RichText::new(truncate_middle(target, 56))
                        .size(11.5)
                        .color(t.text_secondary),
                )
                .truncate(),
            )
            .on_hover_text(target);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(if p.is_paused {
                        "● Paused"
                    } else {
                        "● Live"
                    })
                    .size(11.0)
                    .strong()
                    .color(if p.is_paused { t.warning } else { t.success }),
                );
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Currently scanning")
                    .size(11.0)
                    .color(t.text_muted),
            );
            let path = if p.current_path.is_empty() {
                target
            } else {
                p.current_path.as_str()
            };
            ui.add(
                egui::Label::new(
                    RichText::new(truncate_middle(path, 72))
                        .size(11.0)
                        .color(t.text_secondary),
                )
                .truncate(),
            )
            .on_hover_text(path);
            if ui.small_button("Copy").clicked() {
                ui.output_mut(|o| o.copied_text = path.to_owned());
            }
        });
        ui.add_space(8.0);

        let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::hover());
        ui.painter().rect_filled(bar, 5.0, t.bg_input);

        let has_capacity = match drive_capacity {
            Some((used, _total)) => used > 0,
            None => false,
        };

        if has_capacity {
            let (drive_used, _drive_total) = drive_capacity.unwrap();
            let ratio = (p.scanned_bytes as f64 / drive_used as f64).clamp(0.0001, 1.0);
            let pct = ratio * 100.0;
            let seg_w = (bar.width() * ratio as f32).max(6.0).min(bar.width());
            let fill_color = if p.is_paused { t.warning } else { t.accent };
            ui.painter().rect_filled(
                Rect::from_min_size(bar.min, Vec2::new(seg_w, bar.height())),
                5.0,
                fill_color,
            );

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.set_width(ui.available_width());
                if p.is_paused {
                    ui.label(
                        RichText::new(format!(
                            "Paused at {:.1}% ({})",
                            pct,
                            format_size(p.scanned_bytes)
                        ))
                        .size(11.0)
                        .strong()
                        .color(t.warning),
                    );
                } else {
                    ui.label(
                        RichText::new(format!(
                            "{:.1}% · {} scanned of {} target used",
                            pct,
                            format_size(p.scanned_bytes),
                            format_size(drive_used)
                        ))
                        .size(11.0)
                        .color(t.text_secondary),
                    );
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if p.is_paused {
                        ui.label(RichText::new("Scan paused").size(11.0).color(t.warning));
                    } else if p.elapsed_secs > 1.0 && ratio > 0.002 {
                        let total_est = p.elapsed_secs / ratio;
                        let remaining = (total_est - p.elapsed_secs).max(0.0);
                        ui.label(
                            RichText::new(format!(
                                "~{} remaining · live",
                                format_duration(remaining)
                            ))
                            .size(11.0)
                            .color(t.text_secondary),
                        );
                    } else {
                        ui.label(
                            RichText::new("Estimating completion ETA…")
                                .size(11.0)
                                .color(t.text_muted),
                        );
                    }
                });
            });
        } else {
            // Indeterminate fallback
            let phase = (p.elapsed_secs as f32 * 0.45).fract();
            let seg_w = (bar.width() * 0.27).max(28.0).min(bar.width());
            let x = bar.left() + (bar.width() - seg_w) * phase;
            let fill_color = if p.is_paused { t.warning } else { t.accent };
            ui.painter().rect_filled(
                Rect::from_min_size(Pos2::new(x, bar.top()), Vec2::new(seg_w, bar.height())),
                5.0,
                fill_color,
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if p.is_paused {
                        format!("Paused at {} (indeterminate)", format_size(p.scanned_bytes))
                    } else {
                        format!(
                            "Scanned {} · progress indeterminate",
                            format_size(p.scanned_bytes)
                        )
                    })
                    .size(11.0)
                    .color(if p.is_paused { t.warning } else { t.text_muted }),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("Capacity unavailable")
                            .size(11.0)
                            .color(t.text_muted),
                    );
                });
            });
        }

        ui.add_space(10.0);
        let metrics = [
            ("SPACE SCANNED", format_size(p.scanned_bytes)),
            ("FILES", format_number_commas(p.scanned_files)),
            ("FOLDERS", format_number_commas(p.scanned_dirs)),
            ("ELAPSED", format_duration(p.elapsed_secs)),
        ];
        let gap = 8.0;
        let columns = if ui.available_width() < 340.0 {
            1
        } else if ui.available_width() < 560.0 {
            2
        } else {
            4
        };
        let tile_w =
            ((ui.available_width() - gap * (columns as f32 - 1.0)) / columns as f32).max(80.0);
        for row in metrics.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (label, value) in row {
                    egui::Frame::none()
                        .fill(t.bg_container)
                        .rounding(6.0)
                        .inner_margin(Margin::same(9.0))
                        .show(ui, |ui| {
                            ui.set_width(tile_w - 18.0);
                            ui.label(
                                RichText::new(*label)
                                    .size(10.0)
                                    .strong()
                                    .color(t.text_muted),
                            );
                            ui.label(RichText::new(value).size(16.0).strong().color(t.text));
                        });
                }
            });
            ui.add_space(6.0);
        }
    });
}

fn render_issues_card(
    ui: &mut Ui,
    p: &ScanProgress,
    filter: &mut Option<ScanIssueType>,
    width: f32,
    min_height: f32,
    t: &crate::theme::ThemeTokens,
    on_elevate: &mut dyn FnMut(),
) {
    let perm_errors = p
        .issue_counts
        .iter()
        .find(|(kind, _)| *kind == ScanIssueType::PermissionDenied)
        .map(|(_, count)| *count as usize)
        .unwrap_or_else(|| {
            p.issues
                .iter()
                .filter(|i| i.issue_type == ScanIssueType::PermissionDenied)
                .count()
        });

    let detail_count = p.issues.len() as u64;
    let total = p.total_issues.max(detail_count);

    let visible: Vec<_> = p
        .issues
        .iter()
        .filter(|i| filter.map_or(true, |f| i.issue_type == f))
        .collect();
    let matching_total = filter.map_or(total, |f| {
        p.issue_counts
            .iter()
            .find(|(kind, _)| *kind == f)
            .map(|(_, n)| *n)
            .unwrap_or_else(|| visible.len() as u64)
    });

    card_with_min_height(ui, "", t, min_height, |ui| {
        ui.horizontal(|ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Skipped locations").size(14.0).strong().color(t.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if perm_errors > 0 {
                    let is_perm_filtered = *filter == Some(ScanIssueType::PermissionDenied);
                    let badge_bg = if is_perm_filtered {
                        t.warning.gamma_multiply(0.35)
                    } else {
                        t.warning.gamma_multiply(0.18)
                    };
                    let badge = egui::Button::new(
                        RichText::new(format!("⚠️ {} Restricted", perm_errors))
                            .size(10.5)
                            .monospace()
                            .color(t.warning),
                    )
                    .fill(badge_bg)
                    .stroke(Stroke::new(1.0_f32, t.warning))
                    .rounding(12.0_f32);

                    if ui
                        .add(badge)
                        .on_hover_text(format!(
                            "{} restricted path(s) encountered due to OS permission boundaries (EACCES). Click to filter.",
                            perm_errors
                        ))
                        .clicked()
                    {
                        if is_perm_filtered {
                            *filter = None;
                        } else {
                            *filter = Some(ScanIssueType::PermissionDenied);
                        }
                    }
                }

                if !visible.is_empty() {
                    let copy_all_btn = egui::Button::new(
                        RichText::new(format!("📋 Copy All ({})", visible.len()))
                            .size(10.5)
                            .color(t.text_secondary),
                    )
                    .fill(t.bg_container)
                    .stroke(Stroke::new(1.0_f32, t.border))
                    .rounding(4.0_f32);
                    if ui
                        .add(copy_all_btn)
                        .on_hover_text("Copy all visible skipped paths to clipboard")
                        .clicked()
                    {
                        let all_paths = visible
                            .iter()
                            .map(|i| i.path.to_string_lossy().to_string())
                            .collect::<Vec<_>>()
                            .join("\n");
                        ui.output_mut(|o| o.copied_text = all_paths);
                    }
                }
            });
        });
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} issue(s) encountered · continuing past inaccessible paths",
                    total
                ))
                .size(11.0)
                .color(t.text_secondary),
            );
        });

        if perm_errors > 0 {
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                let elevate_btn = egui::Button::new(
                    RichText::new("🛡 Re-scan with Admin Privileges (pkexec)")
                        .size(10.5)
                        .strong()
                        .color(Color32::from_rgb(238, 242, 255)),
                )
                .fill(Color32::from_rgb(79, 70, 229))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(99, 102, 241)))
                .rounding(4.0_f32);

                if ui
                    .add(elevate_btn)
                    .on_hover_text("Relaunch DiskLENS elevated via pkexec to scan OS-protected system directories")
                    .clicked()
                {
                    on_elevate();
                }
            });
        }

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            let perm_label = if perm_errors > 0 {
                format!("Permissions ({})", perm_errors)
            } else {
                "Permissions".to_string()
            };
            let filters: [(&str, Option<ScanIssueType>); 5] = [
                ("All", None),
                (&perm_label, Some(ScanIssueType::PermissionDenied)),
                ("Broken links", Some(ScanIssueType::BrokenSymlink)),
                ("I/O timeouts", Some(ScanIssueType::IoTimeout)),
                ("Inaccessible", Some(ScanIssueType::InaccessiblePath)),
            ];
            for (label, value) in filters {
                if ui.selectable_label(*filter == value, label).clicked() {
                    *filter = value;
                }
            }
        });
        ui.add_space(5.0);

        if visible.is_empty() {
            ui.label(
                RichText::new("No matching skipped locations yet.")
                    .size(11.0)
                    .color(t.text_muted),
            );
        } else {
            // Group system service directories like /tmp/systemd-private-*
            let is_systemd = |path_str: &str| {
                path_str.starts_with("/tmp/systemd-private-")
                    || path_str.starts_with("/var/tmp/systemd-private-")
            };
            let systemd_count = visible
                .iter()
                .filter(|i| is_systemd(&i.path.to_string_lossy()))
                .count();

            let sys_expanded_id = egui::Id::new("disklens-systemd-issues-expanded");
            let mut sys_expanded = ui
                .ctx()
                .data(|d| d.get_temp::<bool>(sys_expanded_id))
                .unwrap_or(false);

            let elevate_h = if perm_errors > 0 { 35.0 } else { 0.0 };
            let cluster_h = if systemd_count > 1 && !sys_expanded {
                34.0
            } else {
                0.0
            };
            let overhead = 115.0 + elevate_h + cluster_h;

            let scroll_max_h = if min_height > 0.0 {
                (min_height - 110.0 - elevate_h).max(120.0)
            } else {
                220.0
            };
            let available_issues_h = if min_height > 0.0 {
                (min_height - overhead).max(100.0)
            } else {
                180.0
            };
            let max_visible_issues = ((available_issues_h / 23.0).floor() as usize).clamp(6, 12);

            let mut rendered_count = 0;
            egui::ScrollArea::vertical()
                .max_height(scroll_max_h)
                .show(ui, |ui| {
                    if systemd_count > 1 {
                        // Render cluster banner
                        egui::Frame::none()
                            .fill(t.bg_container)
                            .rounding(4.0)
                            .inner_margin(Margin::symmetric(8.0, 5.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        RichText::new("🛡 System Services")
                                            .size(10.5)
                                            .strong()
                                            .color(t.warning),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{} systemd private directories skipped (EACCES)",
                                            systemd_count
                                        ))
                                        .size(10.5)
                                        .color(t.text_secondary),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let btn_txt = if sys_expanded {
                                                "▴ Collapse".to_string()
                                            } else {
                                                format!("▾ Show {} systemd paths", systemd_count)
                                            };
                                            let cluster_btn = egui::Button::new(
                                                RichText::new(btn_txt)
                                                    .size(10.0)
                                                    .color(t.text_secondary),
                                            )
                                            .fill(t.bg_surface)
                                            .stroke(Stroke::new(1.0_f32, t.border))
                                            .rounding(4.0_f32);
                                            if ui.add(cluster_btn).clicked() {
                                                sys_expanded = !sys_expanded;
                                                ui.ctx().data_mut(|d| {
                                                    d.insert_temp(sys_expanded_id, sys_expanded)
                                                });
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(3.0);
                    }

                    for issue in visible.iter() {
                        let path_str = issue.path.to_string_lossy();
                        if systemd_count > 1 && is_systemd(&path_str) && !sys_expanded {
                            continue;
                        }
                        if rendered_count >= max_visible_issues {
                            break;
                        }
                        rendered_count += 1;

                        ui.horizontal(|ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(issue.issue_type.display_name())
                                    .size(10.5)
                                    .strong()
                                    .color(if issue.severity == "error" {
                                        t.danger
                                    } else {
                                        t.warning
                                    }),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(truncate_middle(&path_str, 58))
                                        .size(10.5)
                                        .monospace()
                                        .color(t.text),
                                )
                                .truncate(),
                            )
                            .on_hover_text(&*path_str);

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let copy_btn =
                                        egui::Button::new(RichText::new("📋").size(10.5))
                                            .fill(t.bg_container)
                                            .stroke(Stroke::new(1.0_f32, t.border))
                                            .rounding(3.0_f32)
                                            .small();
                                    if ui
                                        .add(copy_btn)
                                        .on_hover_text("Copy path to clipboard")
                                        .clicked()
                                    {
                                        ui.output_mut(|o| o.copied_text = path_str.to_string());
                                    }
                                    if !issue.timestamp.is_empty() && issue.timestamp != "00:00:00"
                                    {
                                        ui.label(
                                            RichText::new(&issue.timestamp)
                                                .size(9.5)
                                                .color(t.text_muted),
                                        );
                                    }
                                },
                            );
                        });
                        ui.separator();
                    }
                });

            let shown = rendered_count;
            let remaining = matching_total.saturating_sub(shown as u64);
            if matching_total > 100 {
                ui.label(
                    RichText::new(format!(
                        "Showing {} of {} matching issue(s). {} more detail(s) omitted after the 100-path limit.",
                        shown, matching_total, remaining
                    ))
                    .size(9.5)
                    .color(t.text_muted),
                );
            } else {
                ui.label(
                    RichText::new(format!(
                        "Showing {} of {} matching issue(s).",
                        shown, matching_total
                    ))
                    .size(9.5)
                    .color(t.text_muted),
                );
            }
        }
        if width < 360.0 {
            ui.add_space(2.0);
        }
    });
}

fn render_activity_card(
    ui: &mut Ui,
    p: &ScanProgress,
    width: f32,
    min_height: f32,
    t: &crate::theme::ThemeTokens,
) {
    let mode_id = egui::Id::new("scan-activity-tab-mode");
    let mut show_top = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(mode_id))
        .unwrap_or(false);

    card_with_min_height(ui, "", t, min_height, |ui| {
        ui.horizontal(|ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Scanning activity")
                    .size(14.0)
                    .strong()
                    .color(t.text),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(if p.is_paused {
                    "● Paused"
                } else {
                    "● Live"
                })
                .size(10.5)
                .color(if p.is_paused { t.warning } else { t.success }),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let top_btn = ui.selectable_label(show_top, "Top Discovered");
                let recent_btn = ui.selectable_label(!show_top, "Recent");
                if top_btn.clicked() {
                    show_top = true;
                    ui.ctx().data_mut(|d| d.insert_temp(mode_id, true));
                }
                if recent_btn.clicked() {
                    show_top = false;
                    ui.ctx().data_mut(|d| d.insert_temp(mode_id, false));
                }
            });
        });
        ui.add_space(6.0);
        ui.separator();

        let row_h = 19.0_f32;
        let available_for_rows = if min_height > 0.0 {
            (min_height - 60.0).max(100.0)
        } else {
            180.0
        };
        let limit = if width < 340.0 {
            4
        } else {
            ((available_for_rows / row_h).floor() as usize).clamp(8, 22)
        };

        if show_top {
            if p.top_dirs.is_empty() {
                ui.label(
                    RichText::new(
                        "Top accumulating directories will appear as folders complete scanning…",
                    )
                    .size(10.5)
                    .color(t.text_muted),
                );
            } else {
                for (path, size) in p.top_dirs.iter().take(limit) {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("📁").size(11.0).color(t.accent));
                        ui.add(
                            egui::Label::new(
                                RichText::new(truncate_middle(path, 42))
                                    .size(10.5)
                                    .color(t.text_secondary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(path);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format_size(*size))
                                    .size(10.5)
                                    .strong()
                                    .color(t.accent),
                            );
                        });
                    });
                }
            }
        } else {
            if p.recent_paths.is_empty() {
                ui.label(
                    RichText::new("Waiting for the first directory update…")
                        .size(10.5)
                        .color(t.text_muted),
                );
            } else {
                for (idx, (path, visited_secs)) in p.recent_paths.iter().take(limit).enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("📁").size(11.0).color(t.accent));
                        ui.add(
                            egui::Label::new(
                                RichText::new(truncate_middle(path, 42))
                                    .size(10.5)
                                    .color(t.text_secondary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(path);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let ago = (p.elapsed_secs - *visited_secs).max(0.0) as u64;
                            let when = if idx == 0 {
                                "now".to_string()
                            } else {
                                format!("{}s ago", ago)
                            };
                            ui.label(RichText::new(when).size(9.5).color(t.text_muted));
                        });
                    });
                }
            }
        }
    });
}

fn render_usage_card(
    ui: &mut Ui,
    p: &ScanProgress,
    width: f32,
    min_height: f32,
    t: &crate::theme::ThemeTokens,
) {
    card_with_min_height(ui, "Indexed file mix · live", t, min_height, |ui| {
        ui.label(
            RichText::new("Categories reflect bytes indexed so far, not total drive usage.")
                .size(9.5)
                .color(t.text_muted),
        );
        ui.add_space(8.0);

        let mut sorted_categories = p.category_bytes.clone();
        sorted_categories.sort_by(|a, b| b.1.cmp(&a.1));

        let total: u64 = sorted_categories.iter().map(|(_, b)| *b).sum();
        if total == 0 {
            ui.label(
                RichText::new("Category breakdown will appear as files are indexed.")
                    .size(10.5)
                    .color(t.text_secondary),
            );
            return;
        }
        let chart_size = if width < 340.0 { 90.0 } else { 112.0 };
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(chart_size), Sense::hover());
            let center = rect.center();
            let radius = chart_size * 0.39;
            let mut start = -std::f32::consts::FRAC_PI_2;
            for (category, bytes) in &sorted_categories {
                let sweep = (*bytes as f32 / total as f32) * std::f32::consts::TAU;
                draw_ring_segment(
                    ui.painter(),
                    center,
                    radius,
                    chart_size * 0.17,
                    start,
                    start + sweep,
                    category.color(),
                );
                start += sweep;
            }
            ui.painter().text(
                center,
                egui::Align2::CENTER_CENTER,
                format_size(total),
                egui::FontId::proportional(10.5),
                t.text,
            );
            ui.add_space(8.0);
            ui.vertical(|ui| {
                for (category, bytes) in sorted_categories.iter().take(6) {
                    let pct = if total > 0 {
                        (*bytes as f64 / total as f64) * 100.0
                    } else {
                        0.0
                    };
                    ui.horizontal(|ui| {
                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                        ui.painter()
                            .circle_filled(dot.center(), 3.5, category.color());
                        ui.label(
                            RichText::new(category.display_name())
                                .size(10.0)
                                .color(t.text_secondary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format_size(*bytes))
                                    .size(9.5)
                                    .monospace()
                                    .color(t.text),
                            );
                            ui.label(
                                RichText::new(format!("{:.1}%", pct))
                                    .size(9.5)
                                    .strong()
                                    .color(t.text_muted),
                            );
                        });
                    });
                }
            });
        });
    });
}

fn render_drive_card(
    ui: &mut Ui,
    drive_fs: &str,
    drive_mount: &str,
    drive_capacity: Option<(u64, u64)>,
    _width: f32,
    min_height: f32,
    t: &crate::theme::ThemeTokens,
) {
    card_with_min_height(ui, "Drive details", t, min_height, |ui| {
        detail_row(ui, "Filesystem", drive_fs, t);
        detail_row(ui, "Mount point", drive_mount, t);
        if let Some((used, total)) = drive_capacity {
            let pct = if total > 0 {
                used as f32 / total as f32
            } else {
                0.0
            };
            ui.add_space(4.0);

            let status_color = if pct >= 0.90 {
                Color32::from_rgb(239, 68, 68) // Danger Red
            } else if pct >= 0.80 {
                Color32::from_rgb(245, 158, 11) // Warning Amber
            } else {
                t.accent
            };

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Capacity used")
                        .size(10.5)
                        .color(t.text_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{:.1}%", pct * 100.0))
                            .size(10.5)
                            .strong()
                            .color(status_color),
                    );
                });
            });
            let (bar, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
            ui.painter().rect_filled(bar, 3.0, t.bg_input);
            ui.painter().rect_filled(
                Rect::from_min_size(
                    bar.min,
                    Vec2::new(bar.width() * pct.clamp(0.0, 1.0), bar.height()),
                ),
                3.0,
                status_color,
            );
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} used of {}",
                        format_size(used),
                        format_size(total)
                    ))
                    .size(10.0)
                    .color(t.text_muted),
                );
                let free = total.saturating_sub(used);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pct >= 0.90 {
                        ui.label(
                            RichText::new(format!("⚠ Only {} free", format_size(free)))
                                .size(10.0)
                                .strong()
                                .color(status_color),
                        );
                    } else {
                        ui.label(
                            RichText::new(format!("{} free", format_size(free)))
                                .size(10.0)
                                .color(t.text_muted),
                        );
                    }
                });
            });
        } else {
            detail_row(ui, "Capacity", "Unavailable", t);
        }
    });
}

fn cached_drive_details(ui: &Ui, target: &str) -> (String, String, Option<(u64, u64)>) {
    let id = egui::Id::new(("scan-drive-details", target));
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
    let target_path = std::path::Path::new(target);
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
                    "Unavailable".to_string()
                } else {
                    fs
                },
                d.mount_point().display().to_string(),
                Some((used, d.total_space())),
            )
        })
        .unwrap_or_else(|| ("Unavailable".to_string(), "Unavailable".to_string(), None));
    ui.ctx()
        .data_mut(|d| d.insert_temp(id, (now, fs.clone(), mount.clone(), used)));
    (fs, mount, used)
}

fn render_after_scan_tile(
    ui: &mut Ui,
    width: f32,
    height: f32,
    icon: &str,
    title: &str,
    subtitle: &str,
    tab: ActiveTab,
    t: &crate::theme::ThemeTokens,
    on_navigate: &mut dyn FnMut(ActiveTab),
) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let is_hovered = response.hovered();

    let bg_color = if is_hovered {
        Color32::from_rgb(26, 38, 60)
    } else {
        Color32::from_rgb(18, 26, 42)
    };
    let border_color = if is_hovered {
        Color32::from_rgb(56, 189, 248)
    } else {
        Color32::from_rgb(36, 48, 72)
    };

    ui.painter().rect_filled(rect, 6.0, bg_color);
    ui.painter()
        .rect_stroke(rect, 6.0, Stroke::new(1.0_f32, border_color));

    // Icon on left
    let icon_pos = Pos2::new(rect.left() + 10.0, rect.center().y);
    ui.painter().text(
        icon_pos,
        egui::Align2::LEFT_CENTER,
        icon,
        egui::FontId::proportional(14.0),
        Color32::WHITE,
    );

    // Title and Subtitle
    let text_x = rect.left() + 32.0;
    let title_y = rect.top() + 6.0;
    let subtitle_y = rect.top() + 20.0;

    ui.painter().text(
        Pos2::new(text_x, title_y),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(10.5),
        if is_hovered {
            Color32::from_rgb(56, 189, 248)
        } else {
            t.text
        },
    );
    ui.painter().text(
        Pos2::new(text_x, subtitle_y),
        egui::Align2::LEFT_TOP,
        subtitle,
        egui::FontId::proportional(8.5),
        t.text_muted,
    );

    // Arrow on right
    let arrow_pos = Pos2::new(rect.right() - 10.0, rect.center().y);
    ui.painter().text(
        arrow_pos,
        egui::Align2::RIGHT_CENTER,
        "›",
        egui::FontId::proportional(13.0),
        if is_hovered {
            Color32::from_rgb(56, 189, 248)
        } else {
            t.text_secondary
        },
    );

    if response.clicked() {
        on_navigate(tab);
    }
}

fn render_after_scan(
    ui: &mut Ui,
    _width: f32,
    min_height: f32,
    t: &crate::theme::ThemeTokens,
    on_navigate: &mut dyn FnMut(ActiveTab),
) {
    card_with_min_height(ui, "After the scan", t, min_height, |ui| {
        ui.label(
            RichText::new(
                "Open these existing DiskLENS views. Results become available as the scan completes.",
            )
            .size(9.5)
            .color(t.text_muted),
        );
        ui.add_space(8.0);

        let tile_gap = 6.0_f32;
        let tile_w = ((ui.available_width() - tile_gap) * 0.5).floor().max(100.0);
        let tile_h = 36.0_f32;

        let options = [
            (
                "🗺",
                "Storage map",
                "Visual space breakdown",
                ActiveTab::Treemap,
            ),
            (
                "📄",
                "Large files",
                "Inspect largest disk hogs",
                ActiveTab::LargestFiles,
            ),
            (
                "👥",
                "Duplicates",
                "Find identical files",
                ActiveTab::Duplicates,
            ),
            (
                "🗑",
                "Safe Trash",
                "Recover space safely",
                ActiveTab::SafeTrash,
            ),
        ];

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = tile_gap;
            for item in &options[0..2] {
                render_after_scan_tile(
                    ui,
                    tile_w,
                    tile_h,
                    item.0,
                    item.1,
                    item.2,
                    item.3,
                    t,
                    on_navigate,
                );
            }
        });
        ui.add_space(tile_gap);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = tile_gap;
            for item in &options[2..4] {
                render_after_scan_tile(
                    ui,
                    tile_w,
                    tile_h,
                    item.0,
                    item.1,
                    item.2,
                    item.3,
                    t,
                    on_navigate,
                );
            }
        });
    });
}

fn detail_row(ui: &mut Ui, label: &str, value: &str, t: &crate::theme::ThemeTokens) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(10.5).color(t.text_muted));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(value).size(10.5).strong().color(t.text));
        });
    });
}

fn draw_ring_segment(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    width: f32,
    start: f32,
    end: f32,
    color: Color32,
) {
    let steps = (((end - start).abs() * 24.0) as usize).clamp(2, 64);
    for i in 0..steps {
        let a0 = start + (end - start) * i as f32 / steps as f32;
        let a1 = start + (end - start) * (i + 1) as f32 / steps as f32;
        painter.line_segment(
            [
                Pos2::new(center.x + radius * a0.cos(), center.y + radius * a0.sin()),
                Pos2::new(center.x + radius * a1.cos(), center.y + radius * a1.sin()),
            ],
            Stroke::new(width, color),
        );
    }
}

fn format_duration(seconds: f64) -> String {
    let secs = seconds.max(0.0) as u64;
    if secs >= 3600 {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    } else {
        format!("{}m {:02}s", secs / 60, secs % 60)
    }
}
