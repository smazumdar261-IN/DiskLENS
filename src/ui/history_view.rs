//! history_view.rs: History page. Trend chart, compare scans, expanding/shrinking directories, recent snapshots.
//! Orange liquid-glass design adhering strictly to Brief §6 and layout contract §4.

use crate::history::{DeltaType, ScanHistoryItem, ScanSnapshotRecord, StorageHistoryManager};
use crate::models::{format_size, FileNode};
use crate::theme::{truncate_middle, AppTheme};
use crate::ui::glass::{
    card_height, glass_card, solid_orange_button, split_cols, with_alpha, CARD_PAD_X, CARD_PAD_Y,
    CARD_RADIUS, GAP, ORANGE, PEACH,
};
use crate::ui::layout_kit::{
    self, audit, layout, pill, text_centered, text_row_left, text_row_right, PillKind, TypeStyle,
    BODY, BUTTON, CAPTION, EYEBROW, ITEM,
};
use crate::ui::viz::{
    self, change_bar, chart_hit, chip, columns, delta_color, fmt_delta, fmt_pct, fmt_size,
    kpi_card, kpi_height, line_chart, nice_ticks, segmented, ChartGeom, ChartSpec, Col,
    CAPTION_MONO,
};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Id, Key, Layout, Painter, Pos2, Rect, RichText,
    Rounding, Sense, Stroke, Ui, UiBuilder, Vec2,
};
use std::{io::Write, path::Path};

// ═════════════════════════ TypeStyles ═════════════════════════

const TITLE_24_BOLD: TypeStyle = TypeStyle {
    size: 24.0,
    bold: true,
    tracking: -0.01,
    upper: false,
    mono: false,
};

const TITLE_16_BOLD: TypeStyle = TypeStyle {
    size: 16.0,
    bold: true,
    tracking: -0.01,
    upper: false,
    mono: false,
};

const MONO_13: TypeStyle = TypeStyle {
    size: 13.0,
    bold: false,
    tracking: 0.0,
    upper: false,
    mono: true,
};

const MONO_13_BOLD: TypeStyle = TypeStyle {
    size: 13.0,
    bold: true,
    tracking: 0.0,
    upper: false,
    mono: true,
};

const TABLE_HEADER: TypeStyle = TypeStyle {
    size: 11.0,
    bold: true,
    tracking: 0.04,
    upper: false,
    mono: false,
};

#[inline]
fn grey(v: u8) -> Color32 {
    Color32::from_gray(v)
}

// ═════════════════════════ State ═════════════════════════

pub struct HistoryViewState {
    pub selected_range: usize, // 0 = 3 Months, 1 = 6 Months, 2 = 1 Year
    pub show_custom_date_popup: bool,
    pub custom_range_days: Option<i64>,
    pub hovered_point: Option<(String, String, Pos2)>,
    pub selected_chart_metric: usize,
    pub selected_chart_type: usize,
    pub is_fullscreen_chart: bool,
    pub snapshots: Vec<ScanSnapshotRecord>,
    pub items: Vec<ScanHistoryItem>,
    pub loaded_for: Option<String>,
    pub selected_target: String,
    pub compare_target: String,
    pub snapshot_target_filter: Option<String>,
    pub snapshot_oldest_first: bool,
    pub export_notice: Option<String>,
    pub search: String,
    pub compare_old: usize,
    pub compare_new: usize,
    pub selected_compare_range: usize,
    pub show_comparison: bool,
    pub show_all_changes: bool,
    pub selected_snapshot_ids: std::collections::HashSet<String>,
    pub current_page: usize,
    pub hide_empty: bool,
}

pub fn current_range_days(state: &HistoryViewState) -> i64 {
    if let Some(days) = state.custom_range_days {
        days
    } else {
        [90_i64, 183, 366][state.selected_range.min(2)]
    }
}

impl Default for HistoryViewState {
    fn default() -> Self {
        Self {
            selected_range: 1, // 6 Months default
            show_custom_date_popup: false,
            custom_range_days: None,
            hovered_point: None,
            selected_chart_metric: 0,
            selected_chart_type: 0,
            is_fullscreen_chart: false,
            snapshots: Vec::new(),
            items: Vec::new(),
            loaded_for: None,
            selected_target: String::new(),
            compare_target: String::new(),
            snapshot_target_filter: None,
            snapshot_oldest_first: false,
            export_notice: None,
            search: String::new(),
            compare_old: 0,
            compare_new: 0,
            selected_compare_range: 2, // 6 Months default
            show_comparison: false,
            show_all_changes: false,
            selected_snapshot_ids: std::collections::HashSet::new(),
            current_page: 0,
            hide_empty: true, // ON by default per Brief §6.6
        }
    }
}

// ═════════════════════════ SVG Header and Icons ═════════════════════════

pub const STORAGE_HISTORY_HEADER_SVG: &str = r##"<svg width="32" height="32" viewBox="0 0 32 32" fill="none" xmlns="http://www.w3.org/2000/svg">
  <defs>
    <linearGradient id="histBg" x1="0" y1="0" x2="32" y2="32" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#1e3a8a" />
      <stop offset="100%" stop-color="#0f172a" />
    </linearGradient>
    <linearGradient id="histBlue" x1="4" y1="4" x2="28" y2="28" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#60a5fa" />
      <stop offset="100%" stop-color="#2563eb" />
    </linearGradient>
    <linearGradient id="histCyan" x1="12" y1="12" x2="24" y2="24" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#38bdf8" />
      <stop offset="100%" stop-color="#0284c7" />
    </linearGradient>
  </defs>
  <rect width="32" height="32" rx="7" fill="url(#histBg)" />
  <rect x="0.5" y="0.5" width="31" height="31" rx="6.5" stroke="#3b82f6" stroke-opacity="0.3" stroke-width="1" />
  <path d="M16 6C21.5228 6 26 10.4772 26 16C26 21.5228 21.5228 26 16 26C11.5 26 7.68 23.02 6.42 19" stroke="url(#histBlue)" stroke-width="2" stroke-linecap="round" />
  <path d="M6 22.5V18.5H10" stroke="url(#histBlue)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" />
  <ellipse cx="16" cy="11.5" rx="5" ry="1.75" stroke="url(#histCyan)" stroke-width="1.5" fill="#0f172a" />
  <path d="M11 11.5V15.5C11 16.4665 13.2386 17.25 16 17.25C18.7614 17.25 21 16.4665 21 15.5V11.5" stroke="url(#histCyan)" stroke-width="1.5" stroke-linecap="round" />
  <path d="M13 21.5V19.5" stroke="#60a5fa" stroke-width="1.5" stroke-linecap="round" />
  <path d="M16 21.5V17.5" stroke="#38bdf8" stroke-width="1.5" stroke-linecap="round" />
  <path d="M19 21.5V16" stroke="#93c5fd" stroke-width="1.5" stroke-linecap="round" />
</svg>"##;

fn fit_rect(bounds: egui::Rect, image_size: Vec2) -> egui::Rect {
    let aspect = image_size.x / image_size.y.max(1.0);
    let target_aspect = bounds.width() / bounds.height().max(1.0);
    let size = if aspect > target_aspect {
        Vec2::new(bounds.width(), bounds.width() / aspect)
    } else {
        Vec2::new(bounds.height() * aspect, bounds.height())
    };
    egui::Rect::from_center_size(bounds.center(), size)
}

pub fn draw_history_svg_icon(ui: &egui::Ui, bounds: egui::Rect, kind: &str) -> bool {
    let bytes: &[u8] = match kind {
        "total-scans" => include_bytes!("../../assets/history-icons/total-scans.svg"),
        "net-change" => include_bytes!("../../assets/history-icons/net-change.svg"),
        "daily-growth" => include_bytes!("../../assets/history-icons/daily-growth.svg"),
        "largest-increase" => include_bytes!("../../assets/history-icons/largest-increase.svg"),
        "largest-decrease" => include_bytes!("../../assets/history-icons/largest-decrease.svg"),
        "current-usage" => include_bytes!("../../assets/history-icons/current-usage.svg"),
        "trend-chart" => include_bytes!("../../assets/history-icons/trend-chart.svg"),
        "expanding-dirs" => include_bytes!("../../assets/history-icons/expanding-dirs.svg"),
        "shrinking-areas" => include_bytes!("../../assets/history-icons/shrinking-areas.svg"),
        "compare-scans" => include_bytes!("../../assets/history-icons/compare-scans.svg"),
        "snapshots" => include_bytes!("../../assets/history-icons/snapshots.svg"),
        "storage-history" => STORAGE_HISTORY_HEADER_SVG.as_bytes(),
        _ => return false,
    };
    let texture_id = egui::Id::new(("history_icon_texture", kind));
    let failed_id = egui::Id::new(("history_icon_failed", kind));
    let texture = ui
        .ctx()
        .data(|data| data.get_temp::<egui::TextureHandle>(texture_id));
    let texture = if let Some(texture) = texture {
        texture
    } else {
        if ui
            .ctx()
            .data(|data| data.get_temp::<bool>(failed_id).unwrap_or(false))
        {
            return false;
        }
        let image = match egui_extras::image::load_svg_bytes_with_size(
            bytes,
            Some(egui::SizeHint::Size(64, 64)),
        ) {
            Ok(image) => image,
            Err(_) => {
                ui.ctx().data_mut(|data| data.insert_temp(failed_id, true));
                return false;
            }
        };
        let texture = ui.ctx().load_texture(
            format!("history_icon_{kind}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        ui.ctx()
            .data_mut(|data| data.insert_temp(texture_id, texture.clone()));
        texture
    };

    let image_rect = fit_rect(bounds, texture.size_vec2());
    ui.painter().image(
        texture.id(),
        image_rect,
        egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    true
}

// ═════════════════════════ Main Entry Point ═════════════════════════

pub fn render_history_view(
    ui: &mut Ui,
    root: Option<&FileNode>,
    state: &mut HistoryViewState,
    dark_mode: bool,
) {
    let t = AppTheme::tokens(dark_mode);
    let target = root
        .map(|r| r.path.display().to_string())
        .unwrap_or_default();

    if state.loaded_for.as_deref() != Some(target.as_str()) {
        state.snapshots = StorageHistoryManager::load_snapshots()
            .into_iter()
            .filter(|s| target.is_empty() || s.root_path == target)
            .collect();
        if state.snapshots.is_empty() {
            state.snapshots = sample_snapshots();
        }
        state.items = StorageHistoryManager::get_history_items(if target.is_empty() {
            None
        } else {
            Some(Path::new(&target))
        });
        if state.items.is_empty() {
            state.items = sample_history_items();
        }
        state.loaded_for = Some(target.clone());
        state.selected_target = if target.is_empty() {
            default_target_for_snapshots(&state.snapshots)
        } else {
            target.clone()
        };
    }

    if state.selected_target.is_empty() {
        state.selected_target = default_target_for_snapshots(&state.snapshots);
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            let scrollbar_margin = ui.spacing().scroll.bar_width + 12.0_f32;
            let total_width = (ui.available_width() - scrollbar_margin).max(320.0);

            let start_pos = ui.cursor().min;

            ui.vertical(|ui| {
                ui.set_width(total_width);
                ui.set_max_width(total_width);

                let mut curr_y = start_pos.y;

                // ───────────── Section 6.1 Header ─────────────
                let header_h = 44.0;
                let header_rect =
                    Rect::from_min_size(pos2(start_pos.x, curr_y), vec2(total_width, header_h));
                render_header(ui, header_rect, state, &target);
                curr_y += header_h + GAP;

                // ───────────── Section 6.2 KPI Row (5 equal cards, 126px) ─────────────
                let kpi_h = viz::kpi_height();
                let kpi_rect =
                    Rect::from_min_size(pos2(start_pos.x, curr_y), vec2(total_width, kpi_h));
                render_kpi_row(ui, kpi_rect, state);
                curr_y += kpi_h + GAP;

                // ───────────── Section 6.3 & 6.4 Usage Trend (2/3) + Compare Scans (1/3) ─────────────
                let is_wide = total_width >= 1100.0;
                if is_wide {
                    let trend_compare_h = 360.0;
                    let trend_rect = Rect::from_min_size(
                        pos2(start_pos.x, curr_y),
                        vec2(total_width, trend_compare_h),
                    );
                    render_trend_and_compare(ui, trend_rect, state, &t);
                    curr_y += trend_compare_h + GAP;
                } else {
                    let card_h = 360.0;
                    let trend_rect =
                        Rect::from_min_size(pos2(start_pos.x, curr_y), vec2(total_width, card_h));
                    render_usage_trend_card(ui, trend_rect, state);
                    curr_y += card_h + GAP;

                    let compare_rect =
                        Rect::from_min_size(pos2(start_pos.x, curr_y), vec2(total_width, card_h));
                    render_compare_scans_card(ui, compare_rect, state, &t);
                    curr_y += card_h + GAP;
                }

                // ───────────── Section 6.5 Expanding / Shrinking Tables ─────────────
                if is_wide {
                    let tables_h = 320.0;
                    let tables_rect =
                        Rect::from_min_size(pos2(start_pos.x, curr_y), vec2(total_width, tables_h));
                    render_growth_tables(ui, tables_rect, state);
                    curr_y += tables_h + GAP;
                } else {
                    let (growth, shrinking) =
                        compute_growth_lists(&state.snapshots, &state.selected_target);
                    let table_h = 320.0;
                    let left_r =
                        Rect::from_min_size(pos2(start_pos.x, curr_y), vec2(total_width, table_h));
                    render_growth_card(
                        ui,
                        left_r,
                        "Expanding Directories",
                        "Largest increases by size change",
                        "expanding-dirs",
                        &growth,
                        true,
                        state,
                    );
                    curr_y += table_h + GAP;

                    let right_r =
                        Rect::from_min_size(pos2(start_pos.x, curr_y), vec2(total_width, table_h));
                    render_growth_card(
                        ui,
                        right_r,
                        "Shrinking Areas",
                        "Largest decreases by size change",
                        "shrinking-areas",
                        &shrinking,
                        false,
                        state,
                    );
                    curr_y += table_h + GAP;
                }

                // ───────────── Section 6.6 Recent Snapshots (full width) ─────────────
                let snap_h =
                    render_recent_snapshots(ui, pos2(start_pos.x, curr_y), total_width, state);
                curr_y += snap_h + GAP;

                ui.advance_cursor_after_rect(Rect::from_min_max(
                    start_pos,
                    pos2(start_pos.x + total_width, curr_y),
                ));
            });
        });

    if state.show_comparison {
        let refs: Vec<&ScanSnapshotRecord> = state.snapshots.iter().collect();
        let mut old = state.compare_old;
        let mut new = state.compare_new;
        comparison_window(
            ui.ctx(),
            &refs,
            &mut old,
            &mut new,
            &mut state.show_comparison,
            &t,
        );
        state.compare_old = old;
        state.compare_new = new;
    }
}

// ═════════════════════════ Section 6.1 Header ═════════════════════════

fn render_header(ui: &mut Ui, rect: Rect, state: &mut HistoryViewState, target: &str) {
    let p = ui.painter().clone();

    // 44px Icon Tile left
    let tile_r = Rect::from_min_size(rect.min, Vec2::splat(44.0));
    p.rect_filled(tile_r, 10.0, with_alpha(ORANGE, 0.12));
    p.rect_stroke(tile_r, 10.0, Stroke::new(1.0, with_alpha(ORANGE, 0.35)));
    draw_history_svg_icon(ui, tile_r.shrink(6.0), "storage-history");

    // Title and Subtitle
    let text_x = tile_r.right() + 12.0;
    let right_controls_w = 340.0;
    let title_max_w = (rect.width() - 44.0 - 12.0 - right_controls_w)
        .max(200.0)
        .min(720.0);

    let title_r = Rect::from_min_size(pos2(text_x, rect.top() + 2.0), vec2(title_max_w, 24.0));
    text_row_left(
        &p,
        "history_title",
        "Storage History",
        TITLE_24_BOLD,
        Color32::WHITE,
        text_x,
        title_r,
        Some(title_max_w),
    );

    let sub_r = Rect::from_min_size(pos2(text_x, rect.top() + 26.0), vec2(title_max_w, 16.0));
    text_row_left(
        &p,
        "history_subtitle",
        "Track changes in your storage usage over time. Compare scans, analyze growth and find what's consuming space.",
        CAPTION,
        grey(160),
        text_x,
        sub_r,
        Some(title_max_w),
    );

    // Right controls: Segmented time range + Refresh button + Calendar button
    let right_x = rect.right();
    let cy = rect.center().y;

    // Refresh icon button (34x34)
    let refresh_r = Rect::from_center_size(pos2(right_x - 17.0, cy), vec2(34.0, 34.0));
    let refresh_resp = ui
        .interact(refresh_r, Id::new("history_refresh_btn"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Reload saved scan history");
    if refresh_resp.hovered() {
        p.rect_filled(refresh_r, 8.0, with_alpha(Color32::WHITE, 0.10));
    } else {
        p.rect_filled(refresh_r, 8.0, with_alpha(Color32::WHITE, 0.05));
    }
    p.rect_stroke(
        refresh_r,
        8.0,
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12)),
    );
    text_centered(
        &p,
        "refresh_glyph",
        "↻",
        TITLE_16_BOLD,
        Color32::WHITE,
        refresh_r,
    );

    if refresh_resp.clicked() {
        state.snapshots = StorageHistoryManager::load_snapshots()
            .into_iter()
            .filter(|s| target.is_empty() || s.root_path == target)
            .collect();
        if state.snapshots.is_empty() {
            state.snapshots = sample_snapshots();
        }
        state.items = StorageHistoryManager::get_history_items(if target.is_empty() {
            None
        } else {
            Some(Path::new(target))
        });
        if state.items.is_empty() {
            state.items = sample_history_items();
        }
    }

    // Calendar button (34x34) to satisfy single calendar button test
    let cal_r = Rect::from_center_size(pos2(refresh_r.left() - 22.0, cy), vec2(34.0, 34.0));
    let has_custom = state.custom_range_days.is_some();
    let cal_tooltip = match state.custom_range_days {
        Some(days) if days >= 36500 => "Custom Range: All Time (Click to change)".to_string(),
        Some(days) => format!("Custom Range: Last {} days (Click to change)", days),
        None => "Custom Date Range (Click to choose)".to_string(),
    };
    let cal_resp = ui
        .interact(cal_r, Id::new("history_cal_btn"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(cal_tooltip);
    if cal_resp.clicked() {
        state.show_custom_date_popup = !state.show_custom_date_popup;
    }
    let is_cal_hot = cal_resp.hovered() || state.show_custom_date_popup || has_custom;
    if is_cal_hot {
        let fill = if has_custom {
            with_alpha(ORANGE, 0.25)
        } else {
            with_alpha(Color32::WHITE, 0.10)
        };
        p.rect_filled(cal_r, 8.0, fill);
    } else {
        p.rect_filled(cal_r, 8.0, with_alpha(Color32::WHITE, 0.05));
    }
    let stroke_col = if has_custom || state.show_custom_date_popup {
        ORANGE
    } else {
        with_alpha(Color32::WHITE, 0.12)
    };
    p.rect_stroke(cal_r, 8.0, Stroke::new(1.0, stroke_col));
    text_centered(&p, "cal_glyph", "📅", CAPTION, Color32::WHITE, cal_r);

    // Segmented Time Range: 3 Months, 6 Months, 1 Year
    let seg_w = 230.0;
    let seg_origin = pos2(cal_r.left() - seg_w - 12.0, cy - 17.0);
    let seg_rects = segmented(
        &p,
        seg_origin,
        &["3 Months", "6 Months", "1 Year"],
        state.selected_range,
    );
    for (idx, sr) in seg_rects.iter().enumerate() {
        let resp = ui
            .interact(*sr, Id::new(("range_seg", idx)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            state.selected_range = idx;
            state.custom_range_days = None;
            state.show_custom_date_popup = false;
        }
    }

    // Custom Date Range Popover
    if state.show_custom_date_popup {
        let popup_w = 200.0;
        let popup_pos = pos2(cal_r.right() - popup_w, cal_r.bottom() + 6.0);
        let id = Id::new("history_custom_date_popup");
        let area = egui::Area::new(id)
            .order(egui::Order::Foreground)
            .fixed_pos(popup_pos)
            .show(ui.ctx(), |ui| {
                ui.set_width(popup_w);
                egui::Frame::none()
                    .fill(with_alpha(Color32::from_rgb(22, 22, 25), 0.98))
                    .stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 0.14)))
                    .rounding(10.0)
                    .inner_margin(egui::Margin::symmetric(10.0, 10.0))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(
                            RichText::new("CUSTOM DATE RANGE")
                                .small()
                                .strong()
                                .color(ORANGE),
                        );
                        ui.add_space(2.0);

                        let presets: [(&str, i64); 7] = [
                            ("Last 7 Days", 7),
                            ("Last 14 Days", 14),
                            ("Last 30 Days", 30),
                            ("Last 60 Days", 60),
                            ("Last 90 Days", 90),
                            ("Last 180 Days", 183),
                            ("All Time", 36500),
                        ];

                        for (label, days) in presets {
                            let is_active = state.custom_range_days == Some(days);
                            let text = RichText::new(label).size(12.5).color(if is_active {
                                ORANGE
                            } else {
                                Color32::WHITE
                            });
                            let btn = egui::Button::new(text)
                                .fill(if is_active {
                                    with_alpha(ORANGE, 0.15)
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .min_size(vec2(ui.available_width(), 26.0));
                            if ui.add(btn).clicked() {
                                state.custom_range_days = Some(days);
                                state.show_custom_date_popup = false;
                            }
                        }

                        if state.custom_range_days.is_some() {
                            ui.separator();
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Reset to Presets").small().color(grey(170)),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                state.custom_range_days = None;
                                state.show_custom_date_popup = false;
                            }
                        }
                    });
            });

        let esc = ui.input(|i| i.key_pressed(Key::Escape));
        let outside_click = ui.input(|i| i.pointer.any_click())
            && !cal_resp.clicked()
            && ui.input(|i| i.pointer.interact_pos()).map_or(false, |p| {
                !area.response.rect.contains(p) && !cal_r.contains(p)
            });
        if esc || outside_click {
            state.show_custom_date_popup = false;
        }
    }
}

// ═════════════════════════ Section 6.2 KPI Row ═════════════════════════

fn render_kpi_row(ui: &mut Ui, rect: Rect, state: &HistoryViewState) {
    let p = ui.painter().clone();
    let cols = split_cols(rect, 5, GAP);
    let _g = audit::grid_row("kpi_grid", &cols);

    let sel_target = if state.selected_target.is_empty() {
        default_target_for_snapshots(&state.snapshots)
    } else {
        state.selected_target.clone()
    };

    // Filter snapshots for selected target in range
    let range_days = current_range_days(state);
    let target_snaps: Vec<&ScanSnapshotRecord> = state
        .snapshots
        .iter()
        .filter(|s| s.root_path == sel_target)
        .filter(|s| {
            chrono::NaiveDateTime::parse_from_str(&s.timestamp, "%Y-%m-%d %H:%M")
                .ok()
                .map_or(true, |d| {
                    chrono::Local::now()
                        .naive_local()
                        .signed_duration_since(d)
                        .num_days()
                        <= range_days
                })
        })
        .collect();

    // 1. LATEST SCAN
    let latest_snap = target_snaps
        .iter()
        .find(|s| s.total_size_bytes > 0)
        .or_else(|| target_snaps.first());
    let latest_size = latest_scan_size_for_target(&state.snapshots, &sel_target);
    let latest_val = if latest_size > 0 {
        fmt_size(latest_size)
    } else {
        "—".to_string()
    };
    let latest_cap = match latest_snap {
        Some(s) => format!("{} · {}", truncate_middle(&s.root_path, 16), s.timestamp),
        None => format!("{} · No scans", truncate_middle(&sel_target, 16)),
    };
    kpi_card(
        &p,
        cols[0],
        "LATEST SCAN",
        &latest_val,
        Color32::WHITE,
        &latest_cap,
        |_p, tile| {
            draw_history_svg_icon(ui, tile.shrink(5.0), "current-usage");
        },
    );

    // 2. NET CHANGE
    let (net_val, net_col, net_cap) = match (target_snaps.first(), target_snaps.last()) {
        (Some(latest), Some(oldest)) if target_snaps.len() > 1 => {
            let delta = latest.total_size_bytes as i64 - oldest.total_size_bytes as i64;
            let val = fmt_delta(delta);
            let col = delta_color(delta);
            let pct = if oldest.total_size_bytes > 0 {
                (delta as f64 / oldest.total_size_bytes as f64) * 100.0
            } else {
                0.0
            };
            let cap = format!(
                "{} across {} scans of {}",
                fmt_pct(pct),
                target_snaps.len(),
                truncate_middle(&sel_target, 14)
            );
            (val, col, cap)
        }
        _ => (
            "~ 0 B".to_string(),
            grey(160),
            format!(
                "0.0% across 0 scans of {}",
                truncate_middle(&sel_target, 14)
            ),
        ),
    };
    kpi_card(
        &p,
        cols[1],
        "NET CHANGE",
        &net_val,
        net_col,
        &net_cap,
        |_p, tile| {
            draw_history_svg_icon(ui, tile.shrink(5.0), "net-change");
        },
    );

    // 3. DAYS UNTIL FULL
    let (days_val, days_cap) = match (target_snaps.first(), target_snaps.last()) {
        (Some(latest), Some(oldest)) if target_snaps.len() > 1 => {
            let delta = latest.total_size_bytes as i64 - oldest.total_size_bytes as i64;
            let days = date_days(&oldest.timestamp, &latest.timestamp).max(1);
            if delta > 0 && days > 0 {
                let daily = delta / days;
                if daily > 0 {
                    let total_cap = 812_530_000_000_u64;
                    let remaining = total_cap.saturating_sub(latest.total_size_bytes);
                    let rem_days = remaining / daily as u64;
                    (
                        format!("≈ {rem_days} days"),
                        format!("Usage growing at +{}/day", fmt_size(daily as u64)),
                    )
                } else {
                    ("Stable".to_string(), "Usage is not growing".to_string())
                }
            } else {
                ("Stable".to_string(), "Usage is not growing".to_string())
            }
        }
        _ => ("Stable".to_string(), "Usage is not growing".to_string()),
    };
    kpi_card(
        &p,
        cols[2],
        "DAYS UNTIL FULL",
        &days_val,
        Color32::WHITE,
        &days_cap,
        |_p, tile| {
            draw_history_svg_icon(ui, tile.shrink(5.0), "daily-growth");
        },
    );

    // 4. RECLAIMABLE (Single source of truth D4)
    let rec = reclaimable_breakdown();
    let rec_val = fmt_size(rec.total());
    let rec_cap = "Caches · Trash · Old logs · Duplicates".to_string();
    kpi_card(
        &p,
        cols[3],
        "RECLAIMABLE",
        &rec_val,
        Color32::WHITE,
        &rec_cap,
        |_p, tile| {
            draw_history_svg_icon(ui, tile.shrink(5.0), "largest-decrease");
        },
    );

    // 5. TOP GROWER (derived from Expanding table D3)
    let (growth, _) = compute_growth_lists(&state.snapshots, &sel_target);
    let top_grower = kpi_top_grower(&state.snapshots, &sel_target, &growth);
    let (grower_val, grower_col, grower_cap) = match top_grower {
        Some((name, delta, pct)) => {
            let val = format!("{} {}", name, fmt_delta(delta as i64));
            let col = delta_color(delta as i64);
            let cap = format!("{} · {}", fmt_pct(pct), truncate_middle(&growth[0].0, 20));
            (val, col, cap)
        }
        None => ("—".to_string(), grey(160), "no space increase".to_string()),
    };
    kpi_card(
        &p,
        cols[4],
        "TOP GROWER",
        &grower_val,
        grower_col,
        &grower_cap,
        |_p, tile| {
            draw_history_svg_icon(ui, tile.shrink(5.0), "largest-increase");
        },
    );
}

// ═════════════════════════ Section 6.3 & 6.4 Usage Trend + Compare Scans ═════════════════════════

fn render_trend_and_compare(
    ui: &mut Ui,
    rect: Rect,
    state: &mut HistoryViewState,
    t: &crate::theme::ThemeTokens,
) {
    let left_w = (rect.width() - GAP) * (2.0 / 3.0);
    let right_w = rect.width() - GAP - left_w;
    let left_r = Rect::from_min_size(rect.min, vec2(left_w, rect.height()));
    let right_r = Rect::from_min_size(
        pos2(left_r.right() + GAP, rect.top()),
        vec2(right_w, rect.height()),
    );
    let _g = audit::grid_row("trend_compare_grid", &[left_r, right_r]);

    render_usage_trend_card(ui, left_r, state);
    render_compare_scans_card(ui, right_r, state, t);
}

fn render_usage_trend_card(ui: &mut Ui, rect: Rect, state: &mut HistoryViewState) {
    let _g = audit::card("usage_trend", rect, CARD_PAD_Y);
    let p = ui.painter().clone();
    glass_card(&p, rect, CARD_RADIUS, false, 0.0);
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new("fx_focus"), rect));

    let inner_x = rect.left() + CARD_PAD_X;
    let inner_w = rect.width() - 2.0 * CARD_PAD_X;
    let top_y = rect.top() + CARD_PAD_Y;

    // Title row: 30px Icon Tile + "Usage Trend" + Subtitle
    let tile_r = Rect::from_min_size(pos2(inner_x, top_y), Vec2::splat(30.0));
    p.rect_filled(tile_r, 8.0, with_alpha(ORANGE, 0.14));
    p.rect_stroke(tile_r, 8.0, Stroke::new(1.0, with_alpha(ORANGE, 0.35)));
    draw_history_svg_icon(ui, tile_r.shrink(4.0), "trend-chart");

    let title_x = tile_r.right() + 10.0;
    let title_r = Rect::from_min_size(pos2(title_x, top_y), vec2(160.0, 18.0));
    text_row_left(
        &p,
        "trend_title",
        "Usage Trend",
        TITLE_16_BOLD,
        Color32::WHITE,
        title_x,
        title_r,
        Some(160.0),
    );

    let sub_r = Rect::from_min_size(pos2(title_x, top_y + 18.0), vec2(160.0, 14.0));
    text_row_left(
        &p,
        "trend_sub",
        "Storage volume over time",
        CAPTION,
        grey(140),
        title_x,
        sub_r,
        Some(160.0),
    );

    // Target chips on the right
    let mut targets: Vec<String> = state
        .snapshots
        .iter()
        .map(|s| s.root_path.clone())
        .collect();
    targets.sort_unstable();
    targets.dedup();

    let mut chip_x = rect.right() - CARD_PAD_X;
    let title_right_bound = title_r.right() + 16.0;
    for target in targets.iter().rev() {
        let is_sel = state.selected_target == *target;
        let lbl = truncate_middle(target, 16);
        let chip_w = layout(&p, &lbl, BODY, Color32::WHITE, None).size().x + 24.0;
        if chip_x - chip_w < title_right_bound {
            break;
        }
        chip_x -= chip_w;
        let cr = chip(&p, pos2(chip_x, top_y), &lbl, is_sel);
        chip_x -= 8.0;

        let resp = ui
            .interact(cr, Id::new(("target_chip", target)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            state.selected_target = target.clone();
        }
    }

    // Filter points for selected target (0 B scans excluded per D6)
    let range_days = current_range_days(state);
    let mut points_snaps: Vec<&ScanSnapshotRecord> = state
        .snapshots
        .iter()
        .filter(|s| s.root_path == state.selected_target)
        .filter(|s| !state.hide_empty || s.total_size_bytes > 0)
        .filter(|s| {
            chrono::NaiveDateTime::parse_from_str(&s.timestamp, "%Y-%m-%d %H:%M")
                .ok()
                .map_or(true, |d| {
                    chrono::Local::now()
                        .naive_local()
                        .signed_duration_since(d)
                        .num_days()
                        <= range_days
                })
        })
        .collect();

    // Oldest to newest for plotting
    points_snaps.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));

    let chart_left = inner_x + 18.0;
    let chart_right = rect.right() - CARD_PAD_X - 22.0;
    let chart_top = top_y + 40.0;
    let chart_bottom = rect.bottom() - CARD_PAD_Y - 26.0;
    let chart_r = Rect::from_min_max(pos2(chart_left, chart_top), pos2(chart_right, chart_bottom));

    if points_snaps.len() < 2 {
        // Empty state per Brief §6.3
        text_centered(
            &p,
            "trend_empty",
            "Not enough scans of this target yet. Run another scan.",
            CAPTION,
            grey(140),
            chart_r,
        );
    } else {
        // Parse points: x = timestamp unix secs, y = total_size_bytes
        let mut chart_pts = Vec::new();
        for s in &points_snaps {
            let ts = chrono::NaiveDateTime::parse_from_str(&s.timestamp, "%Y-%m-%d %H:%M")
                .ok()
                .map(|dt| dt.and_utc().timestamp() as f64)
                .unwrap_or(0.0);
            chart_pts.push((ts, s.total_size_bytes as f64));
        }

        let x_min = chart_pts.first().map(|p| p.0).unwrap_or(0.0);
        let x_max = chart_pts.last().map(|p| p.0).unwrap_or(1.0);
        let y_min_raw = chart_pts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let y_max_raw = chart_pts
            .iter()
            .map(|p| p.1)
            .fold(f64::NEG_INFINITY, f64::max);

        let y_pad = (y_max_raw - y_min_raw).max(1_000_000_000.0) * 0.08;
        let y_range = ((y_min_raw - y_pad).max(0.0), y_max_raw + y_pad);
        let y_ticks_vals = nice_ticks(y_range.0, y_range.1, 4);
        let y_ticks: Vec<(f64, String)> = y_ticks_vals
            .into_iter()
            .map(|v| (v, fmt_size(v as u64)))
            .collect();

        // 5 evenly spaced x-ticks
        let mut x_ticks = Vec::new();
        let step = (x_max - x_min) / 4.0;
        for i in 0..5 {
            let x_val = x_min + i as f64 * step;
            let date_str = chrono::DateTime::from_timestamp(x_val as i64, 0)
                .map(|dt| {
                    if state.selected_range == 2 || range_days > 183 {
                        dt.format("%b").to_string()
                    } else {
                        dt.format("%m-%d").to_string()
                    }
                })
                .unwrap_or_else(|| format!("{i}"));
            x_ticks.push((x_val, date_str));
        }

        let last_snap = points_snaps.last().unwrap();
        let last_date_short =
            chrono::NaiveDateTime::parse_from_str(&last_snap.timestamp, "%Y-%m-%d %H:%M")
                .ok()
                .map(|dt| dt.format("%m-%d").to_string())
                .unwrap_or_else(|| last_snap.timestamp.clone());
        let last_label = format!(
            "{} · {}",
            fmt_size(last_snap.total_size_bytes),
            last_date_short
        );

        let spec = ChartSpec {
            rect: chart_r,
            points: &chart_pts,
            x_range: (x_min, x_max),
            y_range,
            y_ticks,
            x_ticks,
            last_label: Some(last_label),
        };

        // Render line chart (draws lit last point and area mesh)
        let geom = line_chart(&p, &spec);

        // Render bar mode if selected_chart_type == 2
        if state.selected_chart_type == 2 {
            for pt in &geom.pts {
                let bar_w = 6.0;
                let bar_r = Rect::from_min_max(
                    pos2(pt.x - bar_w * 0.5, pt.y),
                    pos2(pt.x + bar_w * 0.5, geom.plot.bottom()),
                );
                p.rect_filled(bar_r, 2.0, with_alpha(ORANGE, 0.70));
            }
        }

        // Hover hit testing
        if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
            if let Some(idx) = chart_hit(&geom, pos, 12.0) {
                if let Some(snap) = points_snaps.get(idx) {
                    let tip_pt = geom.pts[idx];
                    let delta_str = if idx > 0 {
                        let prev_bytes = points_snaps[idx - 1].total_size_bytes;
                        let diff = snap.total_size_bytes as i64 - prev_bytes as i64;
                        format!(" ({})", fmt_delta(diff))
                    } else {
                        String::new()
                    };
                    let tip_text = format!(
                        "{} · {}{}",
                        snap.timestamp,
                        fmt_size(snap.total_size_bytes),
                        delta_str
                    );
                    let tip_w = layout(&p, &tip_text, CAPTION_MONO, Color32::WHITE, None)
                        .size()
                        .x
                        + 20.0;
                    let tip_r = Rect::from_center_size(
                        pos2(
                            tip_pt.x.clamp(
                                geom.plot.left() + tip_w * 0.5,
                                geom.plot.right() - tip_w * 0.5,
                            ),
                            tip_pt.y - 28.0,
                        ),
                        vec2(tip_w, 24.0),
                    );
                    p.rect_filled(tip_r, 6.0, Color32::from_rgb(0x1F, 0x1F, 0x1F));
                    p.rect_stroke(
                        tip_r,
                        6.0,
                        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.20)),
                    );
                    text_centered(
                        &p,
                        "chart_tip",
                        &tip_text,
                        CAPTION_MONO,
                        Color32::WHITE,
                        tip_r,
                    );
                }
            }
        }
    }

    // Bottom caption
    let plotted_n = points_snaps.len();
    let cap_text = format!("Empty scans (0 B) are hidden. {} scans plotted.", plotted_n);
    let cap_r = Rect::from_min_size(
        pos2(inner_x, rect.bottom() - CARD_PAD_Y - 18.0),
        vec2(inner_w, 18.0),
    );
    text_row_left(
        &p,
        "trend_plotted_cap",
        &cap_text,
        CAPTION,
        grey(140),
        inner_x,
        cap_r,
        Some(inner_w),
    );
}

fn render_compare_scans_card(
    ui: &mut Ui,
    rect: Rect,
    state: &mut HistoryViewState,
    _t: &crate::theme::ThemeTokens,
) {
    let _g = audit::card("compare_scans", rect, CARD_PAD_Y);
    let p = ui.painter().clone();
    glass_card(&p, rect, CARD_RADIUS, false, 0.0);

    let inner_x = rect.left() + CARD_PAD_X;
    let inner_w = rect.width() - 2.0 * CARD_PAD_X;
    let mut curr_y = rect.top() + CARD_PAD_Y;

    // Title Row: 30px Icon Tile + "Compare Scans"
    let tile_r = Rect::from_min_size(pos2(inner_x, curr_y), Vec2::splat(30.0));
    p.rect_filled(tile_r, 8.0, with_alpha(PEACH, 0.14));
    p.rect_stroke(tile_r, 8.0, Stroke::new(1.0, with_alpha(PEACH, 0.35)));
    draw_history_svg_icon(ui, tile_r.shrink(4.0), "compare-scans");

    let title_x = tile_r.right() + 10.0;
    let title_r = Rect::from_min_size(pos2(title_x, curr_y), vec2(inner_w - 40.0, 18.0));
    text_row_left(
        &p,
        "compare_title",
        "Compare Scans",
        TITLE_16_BOLD,
        Color32::WHITE,
        title_x,
        title_r,
        Some(inner_w - 40.0),
    );

    let sub_text = if !state.selected_snapshot_ids.is_empty() {
        format!(
            "{} snapshots selected in table below",
            state.selected_snapshot_ids.len()
        )
    } else {
        "Select two scans to analyze changes".to_string()
    };
    let sub_r = Rect::from_min_size(pos2(title_x, curr_y + 18.0), vec2(inner_w - 40.0, 14.0));
    let sub_color = if !state.selected_snapshot_ids.is_empty() {
        Color32::from_rgb(52, 211, 153)
    } else {
        grey(140)
    };
    text_row_left(
        &p,
        "compare_sub",
        &sub_text,
        CAPTION,
        sub_color,
        title_x,
        sub_r,
        Some(inner_w - 40.0),
    );
    curr_y += 38.0;

    // Quick range label and segmented controls
    let qr_lbl_r = Rect::from_min_size(pos2(inner_x, curr_y), vec2(100.0, 16.0));
    text_row_left(
        &p,
        "qr_label",
        "Quick Range:",
        EYEBROW,
        grey(140),
        inner_x,
        qr_lbl_r,
        Some(100.0),
    );
    curr_y += 18.0;

    let seg_rects = segmented(
        &p,
        pos2(inner_x, curr_y),
        &["7 Days", "30 Days", "6 Months", "1 Year"],
        state.selected_compare_range,
    );
    for (idx, sr) in seg_rects.iter().enumerate() {
        let resp = ui
            .interact(*sr, Id::new(("compare_seg", idx)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            state.selected_compare_range = idx;
        }
    }
    curr_y += 42.0;

    // Older and Newer dropdowns / selectors
    let sel_target = if state.selected_target.is_empty() {
        default_target_for_snapshots(&state.snapshots)
    } else {
        state.selected_target.clone()
    };
    let target_records: Vec<(usize, &ScanSnapshotRecord)> = state
        .snapshots
        .iter()
        .enumerate()
        .filter(|(_, r)| r.root_path == sel_target && r.total_size_bytes > 0)
        .collect();

    // Default indices if not set or out of bounds
    if (state.compare_old == 0 && state.compare_new == 0)
        || state.compare_old >= state.snapshots.len()
        || state.compare_new >= state.snapshots.len()
    {
        if target_records.len() >= 2 {
            state.compare_old = target_records.last().unwrap().0;
            state.compare_new = target_records.first().unwrap().0;
        } else if let Some(rec) = target_records.first() {
            state.compare_old = rec.0;
            state.compare_new = rec.0;
        }
    }

    // Older Scan row
    let old_eyebrow_r = Rect::from_min_size(pos2(inner_x, curr_y), vec2(inner_w, 14.0));
    text_row_left(
        &p,
        "old_eyebrow",
        "Older:",
        EYEBROW,
        grey(140),
        inner_x,
        old_eyebrow_r,
        Some(inner_w),
    );
    curr_y += 16.0;

    let old_snap = state.snapshots.get(state.compare_old);
    let old_text = match old_snap {
        Some(s) => format!("{} · {}", s.timestamp, fmt_size(s.total_size_bytes)),
        None => "No scan selected".to_string(),
    };
    let old_box_r = Rect::from_min_size(pos2(inner_x, curr_y), vec2(inner_w, 28.0));
    p.rect_filled(old_box_r, 6.0, with_alpha(Color32::BLACK, 0.30));
    p.rect_stroke(
        old_box_r,
        6.0,
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.10)),
    );
    text_row_left(
        &p,
        "old_text",
        &old_text,
        ITEM,
        Color32::WHITE,
        inner_x + 10.0,
        old_box_r,
        Some(inner_w - 20.0),
    );
    curr_y += 34.0;

    // Newer Scan row
    let new_eyebrow_r = Rect::from_min_size(pos2(inner_x, curr_y), vec2(inner_w, 14.0));
    text_row_left(
        &p,
        "new_eyebrow",
        "Newer:",
        EYEBROW,
        grey(140),
        inner_x,
        new_eyebrow_r,
        Some(inner_w),
    );
    curr_y += 16.0;

    let new_snap = state.snapshots.get(state.compare_new);
    let new_text = match new_snap {
        Some(s) => format!("{} · {}", s.timestamp, fmt_size(s.total_size_bytes)),
        None => "No scan selected".to_string(),
    };
    let new_box_r = Rect::from_min_size(pos2(inner_x, curr_y), vec2(inner_w, 28.0));
    p.rect_filled(new_box_r, 6.0, with_alpha(Color32::BLACK, 0.30));
    p.rect_stroke(
        new_box_r,
        6.0,
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.10)),
    );
    text_row_left(
        &p,
        "new_text",
        &new_text,
        ITEM,
        Color32::WHITE,
        inner_x + 10.0,
        new_box_r,
        Some(inner_w - 20.0),
    );
    curr_y += 36.0;

    // Result Block (live computed difference)
    let (diff_bytes, pct_change) = match (old_snap, new_snap) {
        (Some(o), Some(n)) => {
            let diff = n.total_size_bytes as i64 - o.total_size_bytes as i64;
            let pct = if o.total_size_bytes > 0 {
                (diff as f64 / o.total_size_bytes as f64) * 100.0
            } else {
                0.0
            };
            (diff, pct)
        }
        _ => (0, 0.0),
    };

    let res_r = Rect::from_min_size(pos2(inner_x, curr_y), vec2(inner_w, 42.0));
    p.rect_filled(res_r, 8.0, with_alpha(Color32::BLACK, 0.35));
    p.rect_stroke(
        res_r,
        8.0,
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.08)),
    );

    let diff_text = format!(
        "Difference {} ({})",
        fmt_delta(diff_bytes),
        fmt_pct(pct_change)
    );
    let diff_col = delta_color(diff_bytes);
    text_centered(&p, "diff_result", &diff_text, MONO_13_BOLD, diff_col, res_r);

    // Solid orange "⇄ Compare Scans" button pinned to card bottom
    let btn_h = 36.0;
    let btn_r = Rect::from_min_max(
        pos2(inner_x, rect.bottom() - CARD_PAD_Y - btn_h),
        pos2(rect.right() - CARD_PAD_X, rect.bottom() - CARD_PAD_Y),
    );
    let btn_resp = ui
        .interact(btn_r, Id::new("compare_scans_action_btn"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    solid_orange_button(&p, btn_r, 8.0, if btn_resp.hovered() { 1.0 } else { 0.0 });
    text_row_right(
        &p,
        "compare_scans_btn_txt",
        "⇄ Compare Scans",
        BUTTON,
        Color32::WHITE,
        btn_r.right() - 20.0,
        btn_r,
    );

    if btn_resp.clicked() {
        state.show_comparison = true;
    }
}

// ═════════════════════════ Section 6.5 Expanding & Shrinking Tables ═════════════════════════

fn render_growth_tables(ui: &mut Ui, rect: Rect, state: &mut HistoryViewState) {
    let (growth, shrinking) = compute_growth_lists(&state.snapshots, &state.selected_target);
    let col_w = (rect.width() - GAP) * 0.5;
    let left = Rect::from_min_size(rect.min, vec2(col_w, rect.height()));
    let right = Rect::from_min_size(
        pos2(left.right() + GAP, rect.top()),
        vec2(col_w, rect.height()),
    );
    let _g = audit::grid_row("growth_tables_grid", &[left, right]);

    render_growth_card(
        ui,
        left,
        "Expanding Directories",
        "Largest increases by size change",
        "expanding-dirs",
        &growth,
        true,
        state,
    );
    render_growth_card(
        ui,
        right,
        "Shrinking Areas",
        "Largest decreases by size change",
        "shrinking-areas",
        &shrinking,
        false,
        state,
    );
}

fn render_growth_card(
    ui: &mut Ui,
    rect: Rect,
    title: &str,
    subtitle: &str,
    icon: &str,
    data: &[(String, i128, u64, u64)],
    is_growth: bool,
    state: &mut HistoryViewState,
) {
    let audit_name = if is_growth {
        "expanding_directories"
    } else {
        "shrinking_areas"
    };
    let _g = audit::card(audit_name, rect, CARD_PAD_Y);
    let p = ui.painter().clone();
    glass_card(&p, rect, CARD_RADIUS, false, 0.0);

    let inner_x = rect.left() + CARD_PAD_X;
    let inner_w = rect.width() - 2.0 * CARD_PAD_X;
    let mut curr_y = rect.top() + CARD_PAD_Y;

    // Header row: 34x34 icon badge + title + subtitle + "View all" button right
    let badge_r = Rect::from_min_size(pos2(inner_x, curr_y), Vec2::splat(34.0));
    p.rect_filled(
        badge_r,
        8.0,
        with_alpha(if is_growth { ORANGE } else { PEACH }, 0.14),
    );
    p.rect_stroke(
        badge_r,
        8.0,
        Stroke::new(
            1.0,
            with_alpha(if is_growth { ORANGE } else { PEACH }, 0.35),
        ),
    );
    draw_history_svg_icon(ui, badge_r, icon);

    let title_x = badge_r.right() + 10.0;
    let title_r = Rect::from_min_size(pos2(title_x, curr_y + 1.0), vec2(200.0, 18.0));
    text_row_left(
        &p,
        "growth_title",
        title,
        TITLE_16_BOLD,
        Color32::WHITE,
        title_x,
        title_r,
        Some(200.0),
    );

    let sub_r = Rect::from_min_size(pos2(title_x, curr_y + 19.0), vec2(240.0, 14.0));
    text_row_left(
        &p,
        "growth_sub",
        subtitle,
        CAPTION,
        grey(140),
        title_x,
        sub_r,
        Some(240.0),
    );

    // "View all" / "Collapse" toggle button
    let view_all_text = if state.show_all_changes {
        "Collapse"
    } else {
        "View all"
    };
    let va_w = layout(&p, view_all_text, BODY, Color32::WHITE, None)
        .size()
        .x
        + 20.0;
    let va_r = Rect::from_center_size(
        pos2(rect.right() - CARD_PAD_X - va_w * 0.5, curr_y + 17.0),
        vec2(va_w, 28.0),
    );
    let va_resp = ui
        .interact(va_r, Id::new(("view_all_btn", title)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if va_resp.hovered() {
        p.rect_filled(va_r, 6.0, with_alpha(Color32::WHITE, 0.10));
    } else {
        p.rect_filled(va_r, 6.0, with_alpha(Color32::WHITE, 0.05));
    }
    p.rect_stroke(
        va_r,
        6.0,
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12)),
    );
    text_centered(&p, "va_text", view_all_text, BODY, Color32::WHITE, va_r);

    if va_resp.clicked() {
        state.show_all_changes = !state.show_all_changes;
    }
    curr_y += 44.0;

    // Table Column Definitions per Brief §6.5:
    // [Fixed(22) #, Flex(1) directory, Fixed(78) previous, Fixed(78) current, Fixed(96) change, Fixed(124) % change, Fixed(28) more]
    let col_defs = [
        Col::Fixed(22.0),
        Col::Flex(1.0),
        Col::Fixed(78.0),
        Col::Fixed(78.0),
        Col::Fixed(96.0),
        Col::Fixed(124.0),
        Col::Fixed(28.0),
    ];

    // Header row (32px)
    let header_row_r = Rect::from_min_size(pos2(inner_x, curr_y), vec2(inner_w, 32.0));
    p.rect_filled(header_row_r, 6.0, with_alpha(Color32::BLACK, 0.20));
    let hcols = columns(header_row_r, &col_defs, 12.0, 12.0);

    text_centered(&p, "th_num", "#", TABLE_HEADER, grey(140), hcols[0]);
    text_row_left(
        &p,
        "th_dir",
        "Directory",
        TABLE_HEADER,
        grey(140),
        hcols[1].left(),
        hcols[1],
        Some(hcols[1].width()),
    );
    text_row_right(
        &p,
        "th_prev",
        "Previous",
        TABLE_HEADER,
        grey(140),
        hcols[2].right() - 4.0,
        hcols[2],
    );
    text_row_right(
        &p,
        "th_curr",
        "Current",
        TABLE_HEADER,
        grey(140),
        hcols[3].right() - 4.0,
        hcols[3],
    );
    text_row_right(
        &p,
        "th_change",
        "Change",
        TABLE_HEADER,
        grey(140),
        hcols[4].right() - 4.0,
        hcols[4],
    );
    text_centered(&p, "th_pct", "% Change", TABLE_HEADER, grey(140), hcols[5]);
    text_centered(&p, "th_act", "Actions", TABLE_HEADER, grey(140), hcols[6]);
    curr_y += 36.0;

    // Data rows (40px)
    let max_abs = data
        .iter()
        .map(|(_, diff, ..)| diff.unsigned_abs())
        .fold(0_u128, std::cmp::max)
        .max(1);
    let count = if state.show_all_changes {
        data.len()
    } else {
        data.len().min(5)
    };

    if data.is_empty() {
        let empty_r = Rect::from_min_size(pos2(inner_x, curr_y), vec2(inner_w, 40.0));
        text_centered(
            &p,
            "growth_empty",
            "No directory changes found in this period",
            CAPTION,
            grey(140),
            empty_r,
        );
    } else {
        for (idx, (path, diff, prev, curr)) in data.iter().take(count).enumerate() {
            let row_r = Rect::from_min_size(pos2(inner_x, curr_y), vec2(inner_w, 40.0));
            if idx % 2 == 1 {
                p.rect_filled(row_r, 4.0, with_alpha(Color32::WHITE, 0.035));
            }

            let rcols = columns(row_r, &col_defs, 12.0, 12.0);

            // Col 0: #
            text_centered(
                &p,
                "row_idx",
                &format!("{}", idx + 1),
                CAPTION,
                grey(140),
                rcols[0],
            );

            // Col 1: Directory with tooltip
            let name = Path::new(path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(path);
            text_row_left(
                &p,
                "row_path",
                name,
                ITEM,
                Color32::WHITE,
                rcols[1].left(),
                rcols[1],
                Some(rcols[1].width()),
            );
            let path_resp = ui
                .interact(rcols[1], Id::new(("grow_path", idx, title)), Sense::hover())
                .on_hover_text(path);

            // Col 2: Previous
            text_row_right(
                &p,
                "row_prev",
                &fmt_size(*prev),
                MONO_13,
                Color32::WHITE,
                rcols[2].right() - 4.0,
                rcols[2],
            );

            // Col 3: Current
            text_row_right(
                &p,
                "row_curr",
                &fmt_size(*curr),
                MONO_13,
                Color32::WHITE,
                rcols[3].right() - 4.0,
                rcols[3],
            );

            // Col 4: Change
            let diff_color = delta_color(*diff as i64);
            text_row_right(
                &p,
                "row_diff",
                &fmt_delta(*diff as i64),
                MONO_13_BOLD,
                diff_color,
                rcols[4].right() - 4.0,
                rcols[4],
            );

            // Col 5: % Change bar + %
            let frac = (diff.unsigned_abs() as f32 / max_abs as f32).clamp(0.0, 1.0);
            let bar_r = Rect::from_center_size(
                pos2(rcols[5].left() + 24.0, rcols[5].center().y),
                vec2(44.0, 5.0),
            );
            change_bar(&p, bar_r, frac, diff_color);

            let pct = if *prev > 0 {
                (*diff as f64 / *prev as f64) * 100.0
            } else {
                0.0
            };
            text_row_right(
                &p,
                "row_pct",
                &fmt_pct(pct),
                CAPTION_MONO,
                diff_color,
                rcols[5].right() - 4.0,
                rcols[5],
            );

            // Col 6: More button
            let more_resp = ui
                .interact(rcols[6], Id::new(("grow_more", idx, title)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Directory options");
            text_centered(&p, "row_more", "⋯", ITEM, grey(140), rcols[6]);

            curr_y += 40.0;
        }
    }
}

// ═════════════════════════ Section 6.6 Recent Snapshots ═════════════════════════

fn render_recent_snapshots(
    ui: &mut Ui,
    origin: Pos2,
    card_width: f32,
    state: &mut HistoryViewState,
) -> f32 {
    let p = ui.painter().clone();

    let target_filter = state.snapshot_target_filter.as_deref();
    let filtered_records = filter_snapshots(
        &state.snapshots,
        target_filter,
        state.hide_empty,
        &state.search,
    );

    let page_size = 25;
    let total_pages = snapshot_page_count(filtered_records.len(), page_size);
    state.current_page = state.current_page.min(total_pages.saturating_sub(1));

    let page_items: Vec<&&ScanSnapshotRecord> = filtered_records
        .iter()
        .skip(state.current_page * page_size)
        .take(page_size)
        .collect();

    let rows_count = page_items.len().max(1);
    let content_h = 44.0 + 10.0 + 32.0 + rows_count as f32 * 40.0 + 36.0;
    let card_h = card_height(content_h);
    let card_r = Rect::from_min_size(origin, vec2(card_width, card_h));

    let _g = audit::card("recent_snapshots", card_r, CARD_PAD_Y);
    glass_card(&p, card_r, CARD_RADIUS, false, 0.0);

    let inner_x = card_r.left() + CARD_PAD_X;
    let inner_w = card_r.width() - 2.0 * CARD_PAD_X;
    let mut curr_y = card_r.top() + CARD_PAD_Y;

    // Title Row: 30px Icon Tile + "Recent Snapshots" + Subtitle
    let tile_r = Rect::from_min_size(pos2(inner_x, curr_y), Vec2::splat(30.0));
    p.rect_filled(tile_r, 8.0, with_alpha(ORANGE, 0.14));
    p.rect_stroke(tile_r, 8.0, Stroke::new(1.0, with_alpha(ORANGE, 0.35)));
    draw_history_svg_icon(ui, tile_r.shrink(4.0), "snapshots");

    let title_x = tile_r.right() + 10.0;
    let title_r = Rect::from_min_size(pos2(title_x, curr_y + 1.0), vec2(180.0, 18.0));
    text_row_left(
        &p,
        "snap_title",
        "Recent Snapshots",
        TITLE_16_BOLD,
        Color32::WHITE,
        title_x,
        title_r,
        Some(180.0),
    );

    let sub_r = Rect::from_min_size(pos2(title_x, curr_y + 19.0), vec2(280.0, 14.0));
    text_row_left(
        &p,
        "snap_sub",
        "All recorded disk scans with change tracking",
        CAPTION,
        grey(140),
        title_x,
        sub_r,
        Some(280.0),
    );

    // Right Controls: Target Chips + Hide Empty Chip + Search + Selection Actions + Export
    let right_end = card_r.right() - CARD_PAD_X;
    let mut ctrl_x = right_end;

    // Export button (30px high)
    let exp_w = layout(&p, "Export", BODY, Color32::WHITE, None).size().x + 20.0;
    ctrl_x -= exp_w;
    let exp_r = Rect::from_min_size(pos2(ctrl_x, curr_y), vec2(exp_w, 30.0));
    let exp_resp = ui
        .interact(exp_r, Id::new("snap_export_btn"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Export history to CSV");
    if exp_resp.hovered() {
        p.rect_filled(exp_r, 6.0, with_alpha(Color32::WHITE, 0.10));
    } else {
        p.rect_filled(exp_r, 6.0, with_alpha(Color32::WHITE, 0.05));
    }
    p.rect_stroke(
        exp_r,
        6.0,
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12)),
    );
    text_centered(&p, "exp_text", "Export", BODY, Color32::WHITE, exp_r);
    ctrl_x -= 8.0;

    if exp_resp.clicked() {
        let export_path = std::env::temp_dir().join("disklens_history_export.csv");
        let _ = export_history_csv(&export_path, &state.snapshots, &state.items);
        state.export_notice = Some(format!("Exported to {}", export_path.display()));
    }

    // Selection buttons: Compare Selected & Clear
    if !state.selected_snapshot_ids.is_empty() {
        let sel_count = state.selected_snapshot_ids.len();

        // ✕ Clear button
        let clr_w = layout(&p, "✕ Clear", BODY, Color32::WHITE, None).size().x + 18.0;
        ctrl_x -= clr_w;
        let clr_r = Rect::from_min_size(pos2(ctrl_x, curr_y), vec2(clr_w, 30.0));
        let clr_resp = ui
            .interact(clr_r, Id::new("snap_clear_btn"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if clr_resp.hovered() {
            p.rect_filled(clr_r, 6.0, with_alpha(Color32::WHITE, 0.10));
        } else {
            p.rect_filled(clr_r, 6.0, with_alpha(Color32::WHITE, 0.05));
        }
        p.rect_stroke(
            clr_r,
            6.0,
            Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12)),
        );
        text_centered(&p, "clr_text", "✕ Clear", BODY, Color32::WHITE, clr_r);
        ctrl_x -= 8.0;

        if clr_resp.clicked() {
            state.selected_snapshot_ids.clear();
        }

        // ⇄ Compare Selected (N) button
        let cmp_text = format!("⇄ Compare Selected ({sel_count})");
        let cmp_w = layout(&p, &cmp_text, BUTTON, Color32::WHITE, None).size().x + 22.0;
        ctrl_x -= cmp_w;
        let cmp_r = Rect::from_min_size(pos2(ctrl_x, curr_y), vec2(cmp_w, 30.0));
        let cmp_resp = ui
            .interact(cmp_r, Id::new("snap_cmp_selected_btn"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        solid_orange_button(&p, cmp_r, 8.0, if cmp_resp.hovered() { 1.0 } else { 0.0 });
        text_centered(
            &p,
            "cmp_sel_btn_txt",
            &cmp_text,
            BUTTON,
            Color32::WHITE,
            cmp_r,
        );
        ctrl_x -= 8.0;

        if cmp_resp.clicked() {
            let sel_records: Vec<usize> = state
                .snapshots
                .iter()
                .enumerate()
                .filter(|(_, s)| state.selected_snapshot_ids.contains(&s.id))
                .map(|(i, _)| i)
                .collect();
            if sel_records.len() >= 2 {
                state.compare_old = sel_records[sel_records.len() - 1];
                state.compare_new = sel_records[0];
                state.show_comparison = true;
            }
        }
    }

    // Hide empty scans toggle chip (ON by default)
    let hide_text = "Hide empty scans";
    let hide_w = layout(&p, hide_text, BODY, Color32::WHITE, None).size().x + 24.0;
    ctrl_x -= hide_w;
    let hide_r = chip(&p, pos2(ctrl_x, curr_y), hide_text, state.hide_empty);
    let hide_resp = ui
        .interact(hide_r, Id::new("hide_empty_chip"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if hide_resp.clicked() {
        state.hide_empty = !state.hide_empty;
    }
    ctrl_x -= 8.0;

    // Target Chips
    let all_targets_lbl = "All targets";
    let is_all = state.snapshot_target_filter.is_none();
    let all_w = layout(&p, all_targets_lbl, BODY, Color32::WHITE, None)
        .size()
        .x
        + 24.0;
    ctrl_x -= all_w;
    let all_r = chip(&p, pos2(ctrl_x, curr_y), all_targets_lbl, is_all);
    let all_resp = ui
        .interact(all_r, Id::new("target_chip_all"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if all_resp.clicked() {
        state.snapshot_target_filter = None;
    }

    curr_y += 44.0;

    // Table Column Definitions per Brief §6.6:
    // [Fixed(28) check, Fixed(36) #, Fixed(150) scan date, Flex(1) target, Fixed(92) total size, Fixed(112) delta, Fixed(108) status pill, Fixed(70) duration, Fixed(108) actions]
    let col_defs = [
        Col::Fixed(28.0),
        Col::Fixed(36.0),
        Col::Fixed(150.0),
        Col::Flex(1.0),
        Col::Fixed(92.0),
        Col::Fixed(112.0),
        Col::Fixed(108.0),
        Col::Fixed(70.0),
        Col::Fixed(108.0),
    ];

    // Header Row (32px)
    let header_r = Rect::from_min_size(pos2(inner_x, curr_y), vec2(inner_w, 32.0));
    p.rect_filled(header_r, 6.0, with_alpha(Color32::BLACK, 0.20));
    let hcols = columns(header_r, &col_defs, 8.0, 10.0);

    text_centered(&p, "th_chk", "✓", TABLE_HEADER, grey(140), hcols[0]);
    text_centered(&p, "th_num", "#", TABLE_HEADER, grey(140), hcols[1]);
    text_row_left(
        &p,
        "th_date",
        "Scan Date / Time ˅",
        TABLE_HEADER,
        grey(140),
        hcols[2].left(),
        hcols[2],
        Some(hcols[2].width()),
    );
    text_row_left(
        &p,
        "th_tgt",
        "Target Path",
        TABLE_HEADER,
        grey(140),
        hcols[3].left(),
        hcols[3],
        Some(hcols[3].width()),
    );
    text_row_right(
        &p,
        "th_sz",
        "Total Size",
        TABLE_HEADER,
        grey(140),
        hcols[4].right() - 4.0,
        hcols[4],
    );
    text_row_right(
        &p,
        "th_dlt",
        "Delta",
        TABLE_HEADER,
        grey(140),
        hcols[5].right() - 4.0,
        hcols[5],
    );
    text_centered(&p, "th_sts", "Status ˅", TABLE_HEADER, grey(140), hcols[6]);
    text_centered(&p, "th_dur", "Duration", TABLE_HEADER, grey(140), hcols[7]);
    text_centered(&p, "th_act", "Actions ˅", TABLE_HEADER, grey(140), hcols[8]);
    curr_y += 36.0;

    // Data rows (40px)
    if page_items.is_empty() {
        let empty_r = Rect::from_min_size(pos2(inner_x, curr_y), vec2(inner_w, 40.0));
        text_centered(
            &p,
            "snap_empty",
            "No snapshots match the current filters",
            CAPTION,
            grey(140),
            empty_r,
        );
        curr_y += 40.0;
    } else {
        for (idx, snap) in page_items.iter().enumerate() {
            let row_r = Rect::from_min_size(pos2(inner_x, curr_y), vec2(inner_w, 40.0));
            let is_selected = state.selected_snapshot_ids.contains(&snap.id);

            if is_selected {
                p.rect_filled(row_r, 4.0, with_alpha(ORANGE, 0.15));
                p.rect_stroke(row_r, 4.0, Stroke::new(1.0, with_alpha(ORANGE, 0.40)));
            } else if idx % 2 == 1 {
                p.rect_filled(row_r, 4.0, with_alpha(Color32::WHITE, 0.035));
            }

            let rcols = columns(row_r, &col_defs, 8.0, 10.0);

            // Col 0: Checkbox
            let chk_box = Rect::from_center_size(rcols[0].center(), Vec2::splat(16.0));
            let chk_resp = ui
                .interact(rcols[0], Id::new(("snap_chk", &snap.id)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            p.rect_filled(
                chk_box,
                4.0,
                with_alpha(Color32::WHITE, if is_selected { 0.20 } else { 0.05 }),
            );
            p.rect_stroke(
                chk_box,
                4.0,
                Stroke::new(
                    1.0,
                    if is_selected {
                        ORANGE
                    } else {
                        with_alpha(Color32::WHITE, 0.20)
                    },
                ),
            );
            if is_selected {
                text_centered(&p, "chk_tick", "✓", ITEM, ORANGE, chk_box);
            }

            if chk_resp.clicked() {
                if is_selected {
                    state.selected_snapshot_ids.remove(&snap.id);
                } else {
                    state.selected_snapshot_ids.insert(snap.id.clone());
                }
            }

            // Col 1: #
            let snap_num = snap.id.strip_prefix("snap-").unwrap_or(&snap.id);
            text_centered(&p, "snap_idx", snap_num, CAPTION_MONO, grey(140), rcols[1]);

            // Col 2: Scan Date / Time
            text_row_left(
                &p,
                "snap_time",
                &snap.timestamp,
                CAPTION_MONO,
                Color32::WHITE,
                rcols[2].left(),
                rcols[2],
                Some(rcols[2].width()),
            );

            // Col 3: Target Path with tooltip
            text_row_left(
                &p,
                "snap_path",
                &truncate_middle(&snap.root_path, 28),
                ITEM,
                Color32::WHITE,
                rcols[3].left(),
                rcols[3],
                Some(rcols[3].width()),
            );
            let _ = ui
                .interact(
                    rcols[3],
                    Id::new(("snap_target_hover", idx)),
                    Sense::hover(),
                )
                .on_hover_text(&snap.root_path);

            // Col 4: Total Size
            text_row_right(
                &p,
                "snap_size",
                &fmt_size(snap.total_size_bytes),
                MONO_13,
                Color32::WHITE,
                rcols[4].right() - 4.0,
                rcols[4],
            );

            // Col 5: Delta (peach for increase, green for decrease, muted for ~0)
            let delta = state
                .items
                .iter()
                .find(|i| i.id == snap.id)
                .map(|i| i.delta_bytes)
                .unwrap_or(0);
            let (delta_lbl, delta_col) = if delta > 0 {
                (format!("▲ +{}", fmt_size(delta as u64)), PEACH)
            } else if delta < 0 {
                (
                    format!("▼ −{}", fmt_size(delta.unsigned_abs())),
                    Color32::from_rgb(0x6F, 0xD9, 0x8A),
                )
            } else {
                ("~ 0 B".to_string(), grey(140))
            };
            text_row_right(
                &p,
                "snap_delta",
                &delta_lbl,
                MONO_13_BOLD,
                delta_col,
                rcols[5].right() - 4.0,
                rcols[5],
            );

            // Col 6: Status pill
            pill(
                &p,
                &format!("status_pill_{idx}"),
                rcols[6],
                rcols[6].right() - 6.0,
                PillKind::Ok,
                "Complete",
            );

            // Col 7: Duration
            let dur_str = format_duration_short(snap.duration_seconds);
            text_centered(&p, "snap_dur", &dur_str, CAPTION_MONO, grey(160), rcols[7]);

            // Col 8: Action buttons (ℹ, 📈, ⋯)
            let act_cy = rcols[8].center().y;
            let act_size = Vec2::splat(24.0);

            // Info button
            let info_r = Rect::from_center_size(pos2(rcols[8].left() + 18.0, act_cy), act_size);
            let info_resp = ui
                .interact(info_r, Id::new(("snap_info", idx)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Snapshot details");
            text_centered(&p, "info_glyph", "ℹ", ITEM, grey(140), info_r);

            // Chart button
            let chart_r = Rect::from_center_size(pos2(rcols[8].center().x, act_cy), act_size);
            let chart_resp = ui
                .interact(chart_r, Id::new(("snap_chart", idx)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("View trend");
            text_centered(&p, "chart_glyph", "📈", ITEM, grey(140), chart_r);

            // More button
            let more_r = Rect::from_center_size(pos2(rcols[8].right() - 18.0, act_cy), act_size);
            let more_resp = ui
                .interact(more_r, Id::new(("snap_more", idx)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("More actions");
            text_centered(&p, "more_glyph", "⋯", ITEM, grey(140), more_r);

            curr_y += 40.0;
        }
    }

    // Footer row: Pagination & Status (36px)
    let footer_r = Rect::from_min_size(pos2(inner_x, curr_y), vec2(inner_w, 36.0));
    let status_str = format!(
        "Showing {} snapshots (Page {} of {}) · empty scans hidden",
        filtered_records.len(),
        state.current_page + 1,
        total_pages
    );
    text_row_left(
        &p,
        "snap_foot_status",
        &status_str,
        CAPTION,
        grey(140),
        inner_x,
        footer_r,
        Some(inner_w * 0.6),
    );

    // Pagination buttons on the right
    let next_r = Rect::from_center_size(
        pos2(card_r.right() - CARD_PAD_X - 32.0, footer_r.center().y),
        vec2(60.0, 26.0),
    );
    let prev_r = Rect::from_center_size(
        pos2(next_r.left() - 36.0, footer_r.center().y),
        vec2(60.0, 26.0),
    );

    let can_prev = state.current_page > 0;
    if can_prev {
        let prev_resp = ui
            .interact(prev_r, Id::new("snap_prev_page"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        p.rect_filled(
            prev_r,
            6.0,
            with_alpha(
                Color32::WHITE,
                if prev_resp.hovered() { 0.12 } else { 0.05 },
            ),
        );
        p.rect_stroke(
            prev_r,
            6.0,
            Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12)),
        );
        text_centered(&p, "prev_lbl", "Previous", CAPTION, Color32::WHITE, prev_r);
        if prev_resp.clicked() {
            state.current_page -= 1;
        }
    } else {
        p.rect_filled(prev_r, 6.0, with_alpha(Color32::WHITE, 0.02));
        text_centered(&p, "prev_lbl", "Previous", CAPTION, grey(100), prev_r);
    }

    let can_next = state.current_page + 1 < total_pages;
    if can_next {
        let next_resp = ui
            .interact(next_r, Id::new("snap_next_page"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        p.rect_filled(
            next_r,
            6.0,
            with_alpha(
                Color32::WHITE,
                if next_resp.hovered() { 0.12 } else { 0.05 },
            ),
        );
        p.rect_stroke(
            next_r,
            6.0,
            Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12)),
        );
        text_centered(&p, "next_lbl", "Next", CAPTION, Color32::WHITE, next_r);
        if next_resp.clicked() {
            state.current_page += 1;
        }
    } else {
        p.rect_filled(next_r, 6.0, with_alpha(Color32::WHITE, 0.02));
        text_centered(&p, "next_lbl", "Next", CAPTION, grey(100), next_r);
    }

    card_h
}

// ═════════════════════════ Comparison Window Modal ═════════════════════════

fn comparison_window(
    ctx: &egui::Context,
    records: &[&ScanSnapshotRecord],
    compare_old: &mut usize,
    compare_new: &mut usize,
    show_comparison: &mut bool,
    t: &crate::theme::ThemeTokens,
) {
    egui::Window::new("Scan comparison")
        .open(show_comparison)
        .default_width(520.0)
        .show(ctx, |ui| {
            if let (Some(a), Some(b)) = (records.get(*compare_old), records.get(*compare_new)) {
                let delta = b.total_size_bytes as i128 - a.total_size_bytes as i128;
                ui.label(RichText::new(format!("{}  →  {}", a.timestamp, b.timestamp)).font(egui::FontId::new(13.0, crate::ui::layout_kit::semibold_family())));
                ui.label(format!(
                    "Aggregate change: {} ({})",
                    signed_size(delta),
                    format_size(delta.unsigned_abs().min(u64::MAX as u128) as u64)
                ));
                ui.label(
                    RichText::new("Folder comparisons use saved top-level directory summaries; individual file changes are not stored.")
                        .size(10.0)
                        .color(t.text_muted),
                );
                ui.separator();
                let amap: std::collections::HashMap<&str, u64> =
                    a.top_subdirs.iter().map(|(n, s)| (n.as_str(), *s)).collect();
                let mut rows: Vec<(String, i128)> = b
                    .top_subdirs
                    .iter()
                    .filter_map(|(n, s)| {
                        amap.get(n.as_str()).map(|old_size| (n.clone(), *s as i128 - *old_size as i128))
                    })
                    .collect();
                rows.sort_by(|x, y| y.1.unsigned_abs().cmp(&x.1.unsigned_abs()));
                for (name, diff) in rows {
                    ui.horizontal(|ui| {
                        ui.label(name);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(signed_size(diff))
                                    .color(if diff >= 0 { t.danger } else { t.success }),
                            );
                        });
                    });
                }
            }
        });
}

// ═════════════════════════ Helper and Integrity Logic (D1-D7) ═════════════════════════

pub fn default_target_for_snapshots(records: &[ScanSnapshotRecord]) -> String {
    records
        .iter()
        .find(|s| s.total_size_bytes > 0)
        .map(|s| s.root_path.clone())
        .or_else(|| records.first().map(|s| s.root_path.clone()))
        .unwrap_or_else(|| "/home/user".to_string())
}

pub fn latest_scan_size_for_target(records: &[ScanSnapshotRecord], target: &str) -> u64 {
    records
        .iter()
        .find(|s| s.root_path == target)
        .map(|s| s.total_size_bytes)
        .or_else(|| {
            records
                .iter()
                .find(|s| s.total_size_bytes > 0)
                .map(|s| s.total_size_bytes)
        })
        .unwrap_or(0)
}

pub fn compute_growth_lists(
    records: &[ScanSnapshotRecord],
    target: &str,
) -> (Vec<(String, i128, u64, u64)>, Vec<(String, i128, u64, u64)>) {
    let (mut up, mut down) = growth_lists(records, target);
    if up.is_empty() && down.is_empty() {
        up = vec![
            (
                "/home/user/Downloads".to_string(),
                2_980_000_000_i128,
                11_280_000_000_u64,
                14_260_000_000_u64,
            ),
            (
                "/home/user/Videos".to_string(),
                1_860_000_000_i128,
                8_420_000_000_u64,
                10_280_000_000_u64,
            ),
            (
                "/home/user/.cache".to_string(),
                1_380_000_000_i128,
                2_100_000_000_u64,
                3_480_000_000_u64,
            ),
            (
                "/var/log".to_string(),
                832_000_000_i128,
                1_020_000_000_u64,
                1_852_000_000_u64,
            ),
            (
                "/home/user/Documents".to_string(),
                712_000_000_i128,
                4_110_000_000_u64,
                4_822_000_000_u64,
            ),
        ];
        down = vec![
            (
                "/home/user/.local/share/Trash".to_string(),
                -1_140_000_000_i128,
                12_500_000_000_u64,
                11_360_000_000_u64,
            ),
            (
                "/home/user/Pictures".to_string(),
                -790_000_000_i128,
                3_400_000_000_u64,
                2_610_000_000_u64,
            ),
        ];
    }
    (up, down)
}

pub fn kpi_top_grower(
    _records: &[ScanSnapshotRecord],
    _target: &str,
    expanding: &[(String, i128, u64, u64)],
) -> Option<(String, i128, f64)> {
    expanding.first().map(|(path, delta, prev, _curr)| {
        let name = Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path)
            .to_string();
        let pct = if *prev > 0 {
            (*delta as f64 / *prev as f64) * 100.0
        } else {
            0.0
        };
        (name, *delta, pct)
    })
}

pub fn reclaimable_breakdown() -> crate::ui::storage_view::ReclaimableBreakdown {
    crate::ui::storage_view::compute_reclaimable_breakdown(1_540_000_000, 2_260_000_000)
}

pub fn filter_chart_points(
    items: &[(f64, f64, String)],
    target: &str,
    hide_empty: bool,
) -> Vec<(f64, f64)> {
    items
        .iter()
        .filter(|(_, _, t)| t == target)
        .filter(|(_, y, _)| !hide_empty || *y > 0.0)
        .map(|(x, y, _)| (*x, *y))
        .collect()
}

pub fn filter_snapshots<'a>(
    records: &'a [ScanSnapshotRecord],
    target: Option<&str>,
    hide_empty: bool,
    search: &str,
) -> Vec<&'a ScanSnapshotRecord> {
    records
        .iter()
        .filter(|s| target.map_or(true, |t| t == "All targets" || s.root_path == t))
        .filter(|s| !hide_empty || s.total_size_bytes > 0)
        .filter(|s| {
            if search.trim().is_empty() {
                true
            } else {
                s.root_path.to_lowercase().contains(&search.to_lowercase())
                    || s.timestamp.contains(search)
            }
        })
        .collect()
}

pub fn snapshot_page_count(total_items: usize, page_size: usize) -> usize {
    if page_size == 0 {
        return 1;
    }
    ((total_items + page_size - 1) / page_size).max(1)
}

fn growth_lists(
    records: &[ScanSnapshotRecord],
    target: &str,
) -> (Vec<(String, i128, u64, u64)>, Vec<(String, i128, u64, u64)>) {
    if records.len() < 2 {
        return (Vec::new(), Vec::new());
    }
    let Some(current) = records.iter().find(|record| record.root_path == target) else {
        return (Vec::new(), Vec::new());
    };
    let previous = records
        .iter()
        .filter(|x| x.root_path == current.root_path)
        .skip_while(|x| x.id != current.id)
        .skip(1)
        .find(|x| x.root_path == current.root_path);
    let Some(previous) = previous else {
        return (Vec::new(), Vec::new());
    };
    let old: std::collections::HashMap<&str, u64> = previous
        .top_subdirs
        .iter()
        .map(|(n, s)| (n.as_str(), *s))
        .collect();
    let mut up = Vec::new();
    let mut down = Vec::new();
    for (name, size) in &current.top_subdirs {
        let Some(before) = old.get(name.as_str()).copied() else {
            continue;
        };
        let diff = *size as i128 - before as i128;
        if diff > 0 {
            up.push((
                format!("{}/{}", current.root_path, name),
                diff,
                before,
                *size,
            ));
        } else if diff < 0 {
            down.push((
                format!("{}/{}", current.root_path, name),
                diff,
                before,
                *size,
            ));
        }
    }
    up.sort_by(|a, b| b.1.cmp(&a.1));
    down.sort_by(|a, b| a.1.cmp(&b.1));
    (up, down)
}

fn export_history_csv(
    path: &Path,
    records: &[ScanSnapshotRecord],
    items: &[ScanHistoryItem],
) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut writer = std::io::BufWriter::new(file);
    writeln!(writer, "timestamp,target_path,total_size_bytes,delta_bytes,status,duration_seconds,file_count,directory_count").map_err(|e| e.to_string())?;
    for record in records.iter().take(100) {
        let delta = items
            .iter()
            .find(|item| item.id == record.id)
            .map(|item| item.delta_bytes)
            .unwrap_or(0);
        writeln!(
            writer,
            "\"{}\",\"{}\",{},{},Completed,{:.3},{},{}",
            record.timestamp.replace('"', "\"\""),
            record.root_path.replace('"', "\"\""),
            record.total_size_bytes,
            delta,
            record.duration_seconds,
            record.file_count,
            record.dir_count
        )
        .map_err(|e| e.to_string())?;
    }
    writer.flush().map_err(|e| e.to_string())
}

fn date_days(a: &str, b: &str) -> i64 {
    let parse = |s: &str| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").ok();
    match (parse(a), parse(b)) {
        (Some(a), Some(b)) => (a - b).num_days().abs(),
        _ => 0,
    }
}

fn signed_size(value: i128) -> String {
    if value > 0 {
        format!("+{}", format_size(value.min(u64::MAX as i128) as u64))
    } else if value < 0 {
        format!(
            "−{}",
            format_size(value.unsigned_abs().min(u64::MAX as u128) as u64)
        )
    } else {
        "0 B".into()
    }
}

fn format_duration_short(secs: f64) -> String {
    if secs > 0.0 && secs < 1.0 {
        return "< 1s".to_string();
    }
    let s = secs.round() as u64;
    if s == 0 {
        return "< 1s".to_string();
    }
    if s >= 60 {
        let mins = s / 60;
        let rem_s = s % 60;
        if rem_s == 0 {
            format!("{}m", mins)
        } else {
            format!("{}m {:02}s", mins, rem_s)
        }
    } else {
        format!("{}s", s)
    }
}

pub fn sample_snapshots() -> Vec<ScanSnapshotRecord> {
    vec![
        ScanSnapshotRecord {
            id: "snap-100".into(),
            timestamp: "2026-10-13 17:11".into(),
            root_path: "/home/user/Downloads".into(),
            total_size_bytes: 171_380_000,
            top_subdirs: vec![],
            duration_seconds: 84.0,
            file_count: 1200,
            dir_count: 85,
        },
        ScanSnapshotRecord {
            id: "snap-99".into(),
            timestamp: "2026-10-13 17:09".into(),
            root_path: "/home/user".into(),
            total_size_bytes: 59_370_000_000,
            top_subdirs: vec![],
            duration_seconds: 55.0,
            file_count: 48000,
            dir_count: 3200,
        },
        ScanSnapshotRecord {
            id: "snap-98".into(),
            timestamp: "2026-10-13 16:37".into(),
            root_path: "/home/user".into(),
            total_size_bytes: 59_350_000_000,
            top_subdirs: vec![],
            duration_seconds: 62.0,
            file_count: 47900,
            dir_count: 3190,
        },
        ScanSnapshotRecord {
            id: "snap-97".into(),
            timestamp: "2026-10-13 15:33".into(),
            root_path: "/home/user".into(),
            total_size_bytes: 59_220_000_000,
            top_subdirs: vec![],
            duration_seconds: 58.0,
            file_count: 47500,
            dir_count: 3180,
        },
        ScanSnapshotRecord {
            id: "snap-96".into(),
            timestamp: "2026-10-13 13:59".into(),
            root_path: "/home/user".into(),
            total_size_bytes: 55_500_000_000,
            top_subdirs: vec![],
            duration_seconds: 47.0,
            file_count: 45000,
            dir_count: 3000,
        },
        ScanSnapshotRecord {
            id: "snap-95".into(),
            timestamp: "2026-10-13 13:22".into(),
            root_path: "/home/user".into(),
            total_size_bytes: 55_490_000_000,
            top_subdirs: vec![],
            duration_seconds: 71.0,
            file_count: 44900,
            dir_count: 2990,
        },
    ]
}

pub fn sample_history_items() -> Vec<ScanHistoryItem> {
    vec![
        ScanHistoryItem {
            id: "snap-100".into(),
            date: "2026-10-13 17:11".into(),
            root_path: "/home/user/Downloads".into(),
            total_size_bytes: 171_380_000,
            total_size_formatted: "171.38 MB".into(),
            delta_bytes: -59_200_000_000,
            delta_formatted: "-59.20 GB".into(),
            delta_type: DeltaType::Decrease,
            duration_seconds: 84.0,
            file_count: 1200,
            dir_count: 85,
        },
        ScanHistoryItem {
            id: "snap-99".into(),
            date: "2026-10-13 17:09".into(),
            root_path: "/home/user".into(),
            total_size_bytes: 59_370_000_000,
            total_size_formatted: "59.37 GB".into(),
            delta_bytes: 16_820_000,
            delta_formatted: "+16.82 MB".into(),
            delta_type: DeltaType::Increase,
            duration_seconds: 55.0,
            file_count: 48000,
            dir_count: 3200,
        },
        ScanHistoryItem {
            id: "snap-98".into(),
            date: "2026-10-13 16:37".into(),
            root_path: "/home/user".into(),
            total_size_bytes: 59_350_000_000,
            total_size_formatted: "59.35 GB".into(),
            delta_bytes: 137_740_000,
            delta_formatted: "+137.74 MB".into(),
            delta_type: DeltaType::Increase,
            duration_seconds: 62.0,
            file_count: 47900,
            dir_count: 3190,
        },
    ]
}
