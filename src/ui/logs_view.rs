//! logs_view.rs: Presentation and virtualized event stream for system & storage logs.
//! Redesigned in the approved orange liquid-glass theme (glass.rs, layout_kit.rs, viz.rs, fx.rs, health_logs.rs).

use crate::ui::glass::{
    glass_card, with_alpha, CARD_PAD_X, CARD_RADIUS, GAP, ORANGE, PEACH,
};
use crate::ui::health_logs::{self as hl, LogBuffer, LogEntry, LogFilter, LogLevel, LOG_ROW_H};
use crate::ui::layout::{alloc, page};
use crate::ui::layout_kit::{
    audit, pill, text_centered, text_row_left, text_row_right,
    PillKind, TypeStyle, BUTTON, CAPTION, EYEBROW, MONO,
};
use crate::ui::modals::ModalManager;
use crate::ui::scan_ui::right_aligned_row;
use crate::ui::viz::{columns, Col};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Id, Margin, Rect, Sense, Stroke, Ui,
};

pub struct LogsViewState {
    pub buffer: LogBuffer,
    pub filter: LogFilter,
    pub cached_indices: Vec<usize>,
    pub filter_dirty: bool,
    pub follow: bool,
    pub selected_level_index: usize, // 0: All, 1: Info, 2: Warn, 3: Error, 4: Debug
    pub search_query: String,
    pub level_filter: String, // backwards compatibility
    pub confirm_clear_open: bool,
    pub toast: Option<(String, f64)>, // message, expiry timestamp
    pub is_initialized: bool,
}

impl Default for LogsViewState {
    fn default() -> Self {
        let mut buf = LogBuffer::new(5000);
        let defaults = [
            ("14:22:01", LogLevel::Info, "engine", "DiskLENS engine initialized on Linux x86_64"),
            ("14:22:01", LogLevel::Info, "threadpool", "Rayon thread pool configured with 16 worker threads"),
            ("14:22:02", LogLevel::Debug, "mounts", "Enumerated kernel mounts via /proc/mounts"),
            ("14:22:02", LogLevel::Info, "display", "Wayland wgpu surface created (144 Hz refresh target)"),
            ("14:22:03", LogLevel::Debug, "udev", "Subscribed to netlink udev storage subsystem events"),
            ("14:22:03", LogLevel::Info, "storage", "Storage topology ready: 4 block devices detected"),
            ("14:22:04", LogLevel::Debug, "smartctl", "Probed SATA and NVMe device controller capabilities"),
            ("14:22:05", LogLevel::Info, "telemetry", "S.M.A.R.T. background collector thread spawned (non-blocking)"),
        ];
        for (time, lvl, src, msg) in defaults {
            buf.push(LogEntry {
                time: time.to_string(),
                level: lvl,
                source: src.to_string(),
                message: msg.to_string(),
            });
        }
        let filter = LogFilter::default();
        let cached_indices = buf.matching(&filter);
        Self {
            buffer: buf,
            filter,
            cached_indices,
            filter_dirty: false,
            follow: true,
            selected_level_index: 0,
            search_query: String::new(),
            level_filter: "ALL".to_string(),
            confirm_clear_open: false,
            toast: None,
            is_initialized: true,
        }
    }
}

pub fn render_logs_view(
    ui: &mut Ui,
    state: &mut LogsViewState,
    modals: &ModalManager,
    _dark_mode: bool,
) {
    // 0. Synchronize any external log messages from ModalManager if present
    if !modals.log_messages.is_empty() && state.buffer.len() <= 8 {
        for (t, lvl_str, msg) in &modals.log_messages {
            let lvl = match lvl_str.as_str() {
                "ERROR" => LogLevel::Error,
                "WARN" => LogLevel::Warn,
                "INFO" => LogLevel::Info,
                _ => LogLevel::Debug,
            };
            let entry = LogEntry {
                time: t.clone(),
                level: lvl,
                source: "engine".to_string(),
                message: msg.clone(),
            };
            if (0..state.buffer.len()).all(|i| state.buffer.get(i).map(|e| &e.message) != Some(&entry.message)) {
                state.buffer.push(entry);
                state.filter_dirty = true;
            }
        }
    }

    // 1. Maintain filter query synchronisation
    let trimmed_q = state.search_query.trim().to_lowercase();
    if trimmed_q != state.filter.query {
        state.filter.set_query(&trimmed_q);
        state.filter_dirty = true;
    }

    // Recompute indices only when filter or buffer changed
    if state.filter_dirty || (state.cached_indices.is_empty() && state.buffer.len() > 0) {
        state.cached_indices = state.buffer.matching(&state.filter);
        state.filter_dirty = false;
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            page(ui, |ui| {
                let w = ui.available_width();
                // Responsive header height: single row at >= 1080 px, stacked at < 1080 px
                let is_compact_header = w < 1080.0;
                let header_h = if is_compact_header { 108.0 } else { 72.0 };

                // ═════════════════════════════════════════════════════════════════
                // CARD 1: Header card (title, journald stream pill, 34px action row)
                // ═════════════════════════════════════════════════════════════════
                let rect = alloc(ui, header_h);
                let p = ui.painter().clone();
                let _g = audit::card("logs_header", rect, 4.0);
                glass_card(&p, rect, CARD_RADIUS, false, 0.0);

                // Left branding: icon + "Logs" + "JOURNALD STREAM" + subtitle
                let icon_s = 36.0;
                let icon_box = Rect::from_min_size(
                    pos2(rect.left() + CARD_PAD_X, rect.top() + (if is_compact_header { 14.0 } else { (header_h - icon_s) * 0.5 })),
                    vec2(icon_s, icon_s),
                );
                audit::child_rect("log_icon", icon_box);
                p.rect_filled(icon_box, 10.0, with_alpha(Color32::WHITE, 0.04));
                p.rect_stroke(icon_box, 10.0, Stroke::new(1.0_f32, with_alpha(ORANGE, 0.40)));

                // Crisp vector log lines glyph
                let ic_pad = 9.0;
                let ic_l = icon_box.left() + ic_pad;
                let ic_r = icon_box.right() - ic_pad;
                let st = Stroke::new(1.5_f32, PEACH);
                p.line_segment([pos2(ic_l, icon_box.top() + 12.0), pos2(ic_r - 4.0, icon_box.top() + 12.0)], st);
                p.line_segment([pos2(ic_l, icon_box.top() + 18.0), pos2(ic_r, icon_box.top() + 18.0)], st);
                p.line_segment([pos2(ic_l, icon_box.top() + 24.0), pos2(ic_r - 6.0, icon_box.top() + 24.0)], st);

                let title_x = icon_box.right() + 12.0;
                let title_style = TypeStyle { size: 20.0, bold: true, tracking: 0.0, upper: false, mono: false };
                let title_rect = Rect::from_min_size(pos2(title_x, icon_box.top() - 2.0), vec2(60.0, 24.0));
                text_row_left(&p, "log_title", "Logs", title_style, Color32::WHITE, title_x, title_rect, Some(70.0));

                // Stream pill
                let pill_x = title_x + 58.0;
                let pill_rect = Rect::from_min_size(pos2(pill_x, icon_box.top() - 1.0), vec2(130.0, 22.0));
                pill(&p, "stream_pill", pill_rect, pill_x + 124.0, PillKind::Orange, "JOURNALD STREAM");

                // Subtitle
                let sub_style = CAPTION;
                let sub_rect = Rect::from_min_size(pos2(title_x, icon_box.top() + 22.0), vec2(400.0, 16.0));
                text_row_left(&p, "log_sub", "Live kernel, udev, storage hardware, and disk telemetry events", sub_style, with_alpha(Color32::WHITE, 0.55), title_x, sub_rect, Some(420.0));

                // Right-aligned actions row (34 px controls)
                let ctrl_row = if is_compact_header {
                    Rect::from_min_size(pos2(rect.left(), rect.top() + 56.0), vec2(rect.width(), 42.0))
                } else {
                    rect
                };

                // Controls widths: search (130-160), segmented (250-275), follow (84), copy (62), export (70), clear (62)
                let w_search = if rect.width() < 1200.0 { 130.0 } else { 160.0 };
                let w_seg = if rect.width() < 1200.0 { 250.0 } else { 275.0 };
                let w_follow = 84.0;
                let w_copy = 62.0;
                let w_export = 70.0;
                let w_clear = 62.0;
                let gap = 6.0;

                let btns = right_aligned_row(
                    ctrl_row,
                    CARD_PAD_X,
                    gap,
                    &[w_search, w_seg, w_follow, w_copy, w_export, w_clear],
                    34.0,
                );

                // 1. Search Box
                if btns.len() >= 6 {
                    let search_rect = btns[0];
                    audit::child_rect("search_box", search_rect);
                    p.rect_filled(search_rect, 8.0, with_alpha(Color32::BLACK, 0.28));
                    p.rect_stroke(search_rect, 8.0, Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.08)));

                    ui.allocate_ui_at_rect(search_rect.shrink2(vec2(8.0, 5.0)), |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.search_query)
                                .hint_text("Search logs...")
                                .frame(false)
                                .desired_width(search_rect.width() - 16.0),
                        );
                    });

                    // 2. Segmented Level Control (viz::segmented)
                    let seg_rect = btns[1];
                    audit::child_rect("seg_levels", seg_rect);
                    let seg_labels = ["All", "Info", "Warn", "Error", "Debug"];
                    let seg_rects = crate::ui::viz::segmented(&p, seg_rect.min, &seg_labels, state.selected_level_index);
                    let counts = state.buffer.counts();

                    for (i, r) in seg_rects.into_iter().enumerate() {
                        let seg_resp = ui.interact(r, Id::new(("log_seg", i)), Sense::click());
                        if seg_resp.clicked() {
                            state.selected_level_index = i;
                            match i {
                                0 => state.filter.levels = [true, true, true, true],
                                1 => state.filter.levels = [false, true, false, false],
                                2 => state.filter.levels = [false, false, true, false],
                                3 => state.filter.levels = [false, false, false, true],
                                4 => state.filter.levels = [true, false, false, false],
                                _ => {}
                            }
                            state.filter_dirty = true;
                        }
                        if seg_resp.hovered() {
                            let cnt = match i {
                                0 => state.buffer.len(),
                                1 => counts[1],
                                2 => counts[2],
                                3 => counts[3],
                                4 => counts[0],
                                _ => 0,
                            };
                            let label = match i {
                                0 => "All levels",
                                1 => "Info level",
                                2 => "Warnings",
                                3 => "Errors",
                                4 => "Debug events",
                                _ => "",
                            };
                            seg_resp.on_hover_text(format!("{}: {} events", label, cnt));
                        }
                    }

                    // 3. Follow Capsule Toggle Button
                    let follow_rect = btns[2];
                    audit::child_rect("follow_btn", follow_rect);
                    let follow_resp = ui.interact(follow_rect, Id::new("log_follow_btn"), Sense::click());
                    let f_clicked = follow_resp.clicked();
                    let f_hover = follow_resp.hovered();
                    if f_clicked {
                        state.follow = !state.follow;
                    }
                    let (f_bg, f_st, f_col, f_text) = if state.follow {
                        (with_alpha(ORANGE, 0.22), with_alpha(ORANGE, 0.60), PEACH, "Follow ●")
                    } else {
                        (with_alpha(Color32::WHITE, 0.04), with_alpha(Color32::WHITE, 0.08), Color32::from_rgb(0xB0, 0xB0, 0xB0), "Follow ○")
                    };
                    p.rect_filled(follow_rect, 8.0, if f_hover { f_bg.gamma_multiply(1.2) } else { f_bg });
                    p.rect_stroke(follow_rect, 8.0, Stroke::new(1.0_f32, f_st));
                    text_centered(&p, "follow_lbl", f_text, BUTTON, f_col, follow_rect);
                    if f_hover {
                        follow_resp.on_hover_text(if state.follow { "Auto-following bottom of event stream" } else { "Follow paused (scroll or click to resume)" });
                    }

                    // 4. Copy Button
                    let copy_rect = btns[3];
                    audit::child_rect("copy_btn", copy_rect);
                    let copy_resp = ui.interact(copy_rect, Id::new("log_copy_btn"), Sense::click());
                    let copy_clicked = copy_resp.clicked();
                    let copy_hover = copy_resp.hovered();
                    p.rect_filled(copy_rect, 8.0, with_alpha(Color32::WHITE, if copy_hover { 0.08 } else { 0.04 }));
                    p.rect_stroke(copy_rect, 8.0, Stroke::new(1.0_f32, with_alpha(Color32::WHITE, if copy_hover { 0.16 } else { 0.08 })));
                    text_centered(&p, "copy_lbl", "Copy", BUTTON, if copy_hover { Color32::WHITE } else { Color32::from_rgb(0xD0, 0xD0, 0xD0) }, copy_rect);
                    if copy_hover {
                        copy_resp.on_hover_text("Copy filtered log events to clipboard");
                    }
                    if copy_clicked {
                        let mut text = String::new();
                        for &i in &state.cached_indices {
                            if let Some(e) = state.buffer.get(i) {
                                text.push_str(&format!("{} [{}] [{}] {}\n", e.time, e.level.label(), e.source, e.message));
                            }
                        }
                        ui.output_mut(|o| o.copied_text = text);
                        state.toast = Some((format!("Copied {} log entries to clipboard", state.cached_indices.len()), ui.input(|i| i.time)));
                    }

                    // 5. Export Button
                    let export_rect = btns[4];
                    audit::child_rect("export_btn", export_rect);
                    let export_resp = ui.interact(export_rect, Id::new("log_export_btn"), Sense::click());
                    let exp_clicked = export_resp.clicked();
                    let exp_hover = export_resp.hovered();
                    p.rect_filled(export_rect, 8.0, with_alpha(Color32::WHITE, if exp_hover { 0.08 } else { 0.04 }));
                    p.rect_stroke(export_rect, 8.0, Stroke::new(1.0_f32, with_alpha(Color32::WHITE, if exp_hover { 0.16 } else { 0.08 })));
                    text_centered(&p, "export_lbl", "Export", BUTTON, if exp_hover { Color32::WHITE } else { Color32::from_rgb(0xD0, 0xD0, 0xD0) }, export_rect);
                    if exp_hover {
                        export_resp.on_hover_text("Export filtered log entries to ~/disklens-logs.txt");
                    }
                    if exp_clicked {
                        let mut text = String::new();
                        for &i in &state.cached_indices {
                            if let Some(e) = state.buffer.get(i) {
                                text.push_str(&format!("{} [{}] [{}] {}\n", e.time, e.level.label(), e.source, e.message));
                            }
                        }
                        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
                        let path = std::path::PathBuf::from(home).join("disklens-logs.txt");
                        match std::fs::write(&path, &text) {
                            Ok(_) => {
                                state.toast = Some((format!("Exported {} entries to ~/disklens-logs.txt", state.cached_indices.len()), ui.input(|i| i.time)));
                            }
                            Err(err) => {
                                state.toast = Some((format!("Export failed: {}", err), ui.input(|i| i.time)));
                            }
                        }
                    }

                    // 6. Clear Button
                    let clear_rect = btns[5];
                    audit::child_rect("clear_btn", clear_rect);
                    let clear_resp = ui.interact(clear_rect, Id::new("log_clear_btn"), Sense::click());
                    let clr_clicked = clear_resp.clicked();
                    let clr_hover = clear_resp.hovered();
                    p.rect_filled(clear_rect, 8.0, with_alpha(Color32::WHITE, if clr_hover { 0.08 } else { 0.04 }));
                    p.rect_stroke(clear_rect, 8.0, Stroke::new(1.0_f32, with_alpha(Color32::WHITE, if clr_hover { 0.16 } else { 0.08 })));
                    text_centered(&p, "clear_lbl", "Clear", BUTTON, if clr_hover { Color32::from_rgb(0xFF, 0x90, 0x90) } else { Color32::from_rgb(0xD0, 0xD0, 0xD0) }, clear_rect);
                    if clr_hover {
                        clear_resp.on_hover_text("Clear all logged events (asks confirmation)");
                    }
                    if clr_clicked {
                        state.confirm_clear_open = true;
                    }
                }

                // Toast indicator if active
                if let Some((ref msg, ts)) = state.toast {
                    let now = ui.input(|i| i.time);
                    if now - ts < 3.5 {
                        ui.add_space(4.0);
                        let t_rect = alloc(ui, 28.0);
                        let tp = ui.painter().clone();
                        tp.rect_filled(t_rect, 6.0, with_alpha(ORANGE, 0.15));
                        tp.rect_stroke(t_rect, 6.0, Stroke::new(1.0_f32, with_alpha(ORANGE, 0.40)));
                        text_centered(&tp, "toast_msg", msg, CAPTION, PEACH, t_rect);
                    }
                }

                ui.add_space(GAP);

                // ═════════════════════════════════════════════════════════════════
                // CARD 2: Event stream card (fills available height, min 420 px)
                // ═════════════════════════════════════════════════════════════════
                let stream_h = (ui.available_height() - 20.0).max(420.0);
                let rect = alloc(ui, stream_h);
                let p = ui.painter().clone();
                let _g = audit::card("stream", rect, 4.0);
                glass_card(&p, rect, CARD_RADIUS, false, 0.0);

                // Top caption: Eyebrow EVENT STREAM + counts
                let pad_x = CARD_PAD_X;
                let top_row = Rect::from_min_size(pos2(rect.left() + pad_x, rect.top() + 14.0), vec2(rect.width() - pad_x * 2.0, 20.0));
                text_row_left(&p, "stream_eyebrow", "EVENT STREAM", EYEBROW, PEACH, top_row.left(), top_row, Some(140.0));

                let c = state.buffer.counts();
                let mut summary_text = format!(
                    "{} events · Info {} · Warn {} · Error {} · Debug {}",
                    state.cached_indices.len(),
                    c[1],
                    c[2],
                    c[3],
                    c[0]
                );
                if state.buffer.dropped() > 0 {
                    summary_text.push_str(&format!(" ({} older events dropped)", state.buffer.dropped()));
                }
                text_row_right(&p, "stream_summary", &summary_text, CAPTION, with_alpha(Color32::WHITE, 0.55), top_row.right(), top_row);

                // Divider below top row
                let div1_y = rect.top() + 40.0;
                p.hline(
                    (rect.left() + pad_x)..=(rect.right() - pad_x),
                    div1_y,
                    Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.06)),
                );

                // Column Header row (32 px)
                let hdr_row = Rect::from_min_size(pos2(rect.left() + pad_x, div1_y + 4.0), vec2(rect.width() - pad_x * 2.0, 28.0));
                let hdr_cols = columns(hdr_row, &[Col::Fixed(74.0), Col::Fixed(56.0), Col::Fixed(88.0), Col::Flex(1.0)], 12.0, 12.0);
                let muted_hdr = Color32::from_rgb(0x80, 0x80, 0x80);
                text_row_left(&p, "col_time", "TIME", MONO, muted_hdr, hdr_cols[0].left(), hdr_row, Some(hdr_cols[0].width()));
                text_row_left(&p, "col_level", "LEVEL", MONO, muted_hdr, hdr_cols[1].left(), hdr_row, Some(hdr_cols[1].width()));
                text_row_left(&p, "col_source", "SOURCE", MONO, muted_hdr, hdr_cols[2].left(), hdr_row, Some(hdr_cols[2].width()));
                text_row_left(&p, "col_msg", "MESSAGE", MONO, muted_hdr, hdr_cols[3].left(), hdr_row, Some(hdr_cols[3].width()));

                // Divider below column headers
                let div2_y = div1_y + 34.0;
                p.hline(
                    (rect.left() + pad_x)..=(rect.right() - pad_x),
                    div2_y,
                    Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.06)),
                );

                // ScrollArea containing virtualized rows
                let footer_h = 32.0;
                let scroll_top = div2_y + 4.0;
                let scroll_bottom = rect.bottom() - footer_h - 4.0;
                let scroll_h = (scroll_bottom - scroll_top).max(60.0);
                let scroll_rect = Rect::from_min_size(pos2(rect.left() + 4.0, scroll_top), vec2(rect.width() - 8.0, scroll_h));

                let mut jump_to_latest_clicked = false;
                let idx = &state.cached_indices;

                if idx.is_empty() {
                    // Empty state inside event stream
                    let empty_rect = Rect::from_min_size(pos2(rect.left() + pad_x, scroll_top + 40.0), vec2(rect.width() - pad_x * 2.0, 120.0));
                    let empty_msg = if state.buffer.len() == 0 {
                        "No events recorded yet."
                    } else {
                        "No log events match your current filter."
                    };
                    text_centered(&p, "empty_log_msg", empty_msg, CAPTION, with_alpha(Color32::WHITE, 0.40), empty_rect);

                    if state.buffer.len() > 0 {
                        let rst_btn_w = 110.0;
                        let rst_btn = Rect::from_min_size(pos2(empty_rect.center().x - rst_btn_w * 0.5, empty_rect.center().y + 24.0), vec2(rst_btn_w, 28.0));
                        let rst_resp = ui.interact(rst_btn, Id::new("rst_filter_btn"), Sense::click());
                        let rst_h = rst_resp.hovered();
                        p.rect_filled(rst_btn, 6.0, with_alpha(ORANGE, if rst_h { 0.25 } else { 0.15 }));
                        p.rect_stroke(rst_btn, 6.0, Stroke::new(1.0_f32, with_alpha(ORANGE, 0.50)));
                        text_centered(&p, "rst_filter_lbl", "Reset Filter", BUTTON, PEACH, rst_btn);
                        if rst_resp.clicked() {
                            state.search_query.clear();
                            state.selected_level_index = 0;
                            state.filter = LogFilter::default();
                            state.filter_dirty = true;
                        }
                    }
                } else {
                    // Virtualized log stream using ScrollArea::show_rows
                    let out = ui.allocate_ui_at_rect(scroll_rect, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("log-scroll")
                            .auto_shrink([false, false])
                            .stick_to_bottom(state.follow)
                            .show_rows(ui, LOG_ROW_H, idx.len(), |ui, range| {
                                for i in range {
                                    let (row_r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), LOG_ROW_H), Sense::click());
                                    if let Some(entry) = state.buffer.get(idx[i]) {
                                        hl::log_row(ui.painter(), row_r, entry, i % 2 == 1);
                                        if resp.hovered() {
                                            resp.on_hover_text(&entry.message);
                                        }
                                    }
                                }
                            })
                    }).inner;

                    let max_offset_y = (out.content_size.y - out.inner_rect.height()).max(0.0);
                    state.follow = hl::is_at_bottom(out.state.offset.y, max_offset_y, 8.0);

                    // Floating "Jump to latest" chip when scrolled up and content is scrollable
                    if !state.follow && max_offset_y > 40.0 {
                        let chip_w = 126.0;
                        let chip_h = 28.0;
                        let chip_rect = Rect::from_min_size(
                            pos2(rect.right() - pad_x - chip_w, scroll_bottom - chip_h - 10.0),
                            vec2(chip_w, chip_h),
                        );
                        let chip_resp = ui.interact(chip_rect, Id::new("jump_latest_floating"), Sense::click());
                        let ch_hover = chip_resp.hovered();
                        p.rect_filled(chip_rect, 14.0, with_alpha(Color32::from_rgb(0x1E, 0x22, 0x2E), 0.95));
                        p.rect_stroke(chip_rect, 14.0, Stroke::new(1.0_f32, with_alpha(ORANGE, if ch_hover { 0.80 } else { 0.50 })));
                        text_centered(&p, "jump_lbl", "↓ Jump to latest", BUTTON, if ch_hover { Color32::WHITE } else { PEACH }, chip_rect);
                        if chip_resp.clicked() {
                            jump_to_latest_clicked = true;
                        }
                    }
                }

                if jump_to_latest_clicked {
                    state.follow = true;
                }

                // Footer row at bottom of card
                let foot_div_y = rect.bottom() - footer_h;
                p.hline(
                    (rect.left() + pad_x)..=(rect.right() - pad_x),
                    foot_div_y,
                    Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.06)),
                );

                let footer_row = Rect::from_min_size(pos2(rect.left() + pad_x, foot_div_y + 6.0), vec2(rect.width() - pad_x * 2.0, 20.0));
                let foot_status = if state.follow {
                    "● Following live event stream · auto-scroll active"
                } else {
                    "○ Follow paused · scrolled up (click Follow or Jump to resume)"
                };
                let foot_color = if state.follow { PEACH } else { with_alpha(Color32::WHITE, 0.45) };
                text_row_left(&p, "foot_status", foot_status, CAPTION, foot_color, footer_row.left(), footer_row, Some(footer_row.width() - 150.0));

                let foot_count = format!("Showing {} of {} entries", idx.len(), state.buffer.len());
                text_row_right(&p, "foot_cnt", &foot_count, CAPTION, with_alpha(Color32::WHITE, 0.45), footer_row.right(), footer_row);

                ui.add_space(20.0);
            });
        });

    // Confirmation Modal for Clear Logs
    if state.confirm_clear_open {
        egui::Window::new("Confirm Clear")
            .id(Id::new("log_confirm_clear_modal"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(0x16, 0x19, 0x22))
                    .stroke(Stroke::new(1.0_f32, with_alpha(ORANGE, 0.45)))
                    .rounding(12.0_f32)
                    .inner_margin(Margin::same(20.0)),
            )
            .show(ui.ctx(), |ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("Clear all logs?").size(16.0).strong().color(Color32::WHITE));
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("This will clear the current session event stream. This cannot be undone.")
                            .size(12.5)
                            .color(Color32::from_rgb(0xBB, 0xBB, 0xBB)),
                    );
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            state.confirm_clear_open = false;
                        }
                        ui.add_space(8.0);
                        let btn = egui::Button::new(egui::RichText::new("Clear Logs").color(Color32::WHITE))
                            .fill(Color32::from_rgb(0x8A, 0x2E, 0x2E));
                        if ui.add(btn).clicked() {
                            state.buffer = LogBuffer::new(5000);
                            state.cached_indices.clear();
                            state.filter_dirty = true;
                            state.confirm_clear_open = false;
                            state.toast = Some(("Log stream cleared".to_string(), ui.input(|i| i.time)));
                        }
                    });
                });
            });
    }
}
