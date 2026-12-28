//! src/ui/logs_page.rs
//!
//! Presentation-only Logs page. Your log store and journald/engine plumbing are untouched:
//! implement `LogRow` for your existing log entry type and pass a slice.
//!
//! Layout: [scan status bar (only while a scan is running/paused)]
//!         [glass header: title, JOURNALD STREAM tag, search]
//!         [glass table card that FILLS the remaining height: level chips, column header, rows]

use crate::theme::liquid_glass as lg;
use crate::ui::glass_kit::*;
use egui::{
    pos2, vec2, Align, Align2, Color32, FontId, Layout, RichText, Rounding, ScrollArea, Sense,
    Stroke, Ui,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    fn label(self) -> &'static str {
        match self {
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        }
    }
    fn color(self) -> Color32 {
        match self {
            LogLevel::Debug => lg::ACCENT_VIOLET,
            LogLevel::Info => lg::ACCENT_CYAN,
            LogLevel::Warn => lg::ACCENT_AMBER,
            LogLevel::Error => lg::ACCENT_RED,
        }
    }
}

/// Implement this for your existing log entry struct (a few one-line getters).
pub trait LogRow {
    fn time(&self) -> &str;
    fn level(&self) -> LogLevel;
    fn source(&self) -> &str;
    fn message(&self) -> &str;
}

#[derive(Default)]
pub struct LogsUiState {
    pub query: String,
    pub level: Option<LogLevel>, // None = All  (maps to your current "ALL" drop-down)
}

const ROW_H: f32 = 32.0;
const COL_TIME: f32 = 14.0;
const COL_LEVEL: f32 = 104.0;
const COL_SOURCE: f32 = 176.0;
const COL_MSG: f32 = 276.0;

pub fn logs_page<T: LogRow>(ui: &mut Ui, st: &mut LogsUiState, entries: &[T]) {
    // ── header card ───────────────────────────────────────────────
    glass_card(ui, Material::Elevated, 16.0, |ui| {
        ui.horizontal(|ui| {
            // icon tile
            let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
            ui.painter().rect(
                r,
                Rounding::same(11.0),
                with_a(lg::ACCENT_VIOLET, 40),
                Stroke::new(1.0, with_a(lg::ACCENT_VIOLET, 150)),
            );
            for i in 0..3 {
                let y = r.top() + 14.0 + i as f32 * 6.0;
                ui.painter().line_segment(
                    [
                        pos2(r.left() + 12.0, y),
                        pos2(r.right() - 12.0 - (i as f32) * 3.0, y),
                    ],
                    Stroke::new(1.8, lg::TEXT_PRIMARY),
                );
            }
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Storage Event & Journal Logs")
                            .size(18.0)
                            .strong()
                            .color(lg::TEXT_PRIMARY),
                    );
                    badge(ui, "JOURNALD STREAM", lg::ACCENT_VIOLET);
                });
                ui.label(
                    RichText::new(
                        "Live kernel, udev, btrfs scrub, and engine disk telemetry events.",
                    )
                    .size(12.5)
                    .color(lg::TEXT_SECONDARY),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                search_field(ui, &mut st.query, "Search log messages…", 280.0);
            });
        });
    });
    ui.add_space(12.0);

    // ── filtered view (indices only: no cloning of entries) ───────
    let q = st.query.trim().to_lowercase();
    let count = |lv: Option<LogLevel>| {
        entries
            .iter()
            .filter(|e| lv.map_or(true, |l| e.level() == l))
            .count()
    };
    let visible: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| st.level.map_or(true, |l| e.level() == l))
        .filter(|(_, e)| {
            q.is_empty()
                || e.message().to_lowercase().contains(&q)
                || e.source().to_lowercase().contains(&q)
        })
        .map(|(i, _)| i)
        .collect();

    // ── table card (fills remaining height, no dead void below it) ─
    glass_card_fill(ui, Material::Primary, 16.0, |ui| {
        // toolbar
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            if chip(
                ui,
                &format!("All  {}", count(None)),
                st.level.is_none(),
                lg::ACCENT_BLUE,
            )
            .clicked()
            {
                st.level = None;
            }
            for lv in [
                LogLevel::Info,
                LogLevel::Debug,
                LogLevel::Warn,
                LogLevel::Error,
            ] {
                let n = count(Some(lv));
                if n == 0 && st.level != Some(lv) {
                    continue; // hide empty levels, keeps the bar calm
                }
                if chip(
                    ui,
                    &format!("{}  {}", lv.label(), n),
                    st.level == Some(lv),
                    lv.color(),
                )
                .clicked()
                {
                    st.level = Some(lv);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(caption(&format!(
                    "{} of {} events",
                    visible.len(),
                    entries.len()
                )));
            });
        });
        ui.add_space(10.0);

        // column header
        let (hdr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
        let hp = ui.painter();
        hp.rect_filled(hdr, Rounding::same(8.0), rgbau(5, 9, 20, 150));
        for (x, t) in [
            (COL_TIME, "TIME"),
            (COL_LEVEL, "LEVEL"),
            (COL_SOURCE, "SOURCE"),
            (COL_MSG, "MESSAGE"),
        ] {
            hp.text(
                pos2(hdr.left() + x, hdr.center().y),
                Align2::LEFT_CENTER,
                t,
                FontId::proportional(10.0),
                lg::TEXT_MUTED,
            );
        }
        ui.add_space(4.0);

        if visible.is_empty() {
            empty_state(
                ui,
                "No events match",
                "Try clearing the search or choosing All.",
                160.0,
            );
            return;
        }

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, ROW_H, visible.len(), |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for row_i in range {
                    let e = &entries[visible[row_i]];
                    let (rect, resp) =
                        ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::hover());
                    let p = ui.painter();

                    if resp.hovered() {
                        p.rect_filled(rect, Rounding::same(8.0), rgbau(57, 123, 255, 34));
                    } else if row_i % 2 == 1 {
                        p.rect_filled(rect, Rounding::same(8.0), rgbau(255, 255, 255, 5));
                    }
                    // severity rail for warnings/errors
                    if matches!(e.level(), LogLevel::Warn | LogLevel::Error) {
                        p.rect_filled(
                            egui::Rect::from_min_size(
                                rect.min + vec2(0.0, 5.0),
                                vec2(2.5, ROW_H - 10.0),
                            ),
                            Rounding::same(2.0),
                            e.level().color(),
                        );
                    }

                    p.text(
                        pos2(rect.left() + COL_TIME, rect.center().y),
                        Align2::LEFT_CENTER,
                        e.time(),
                        FontId::monospace(11.5),
                        lg::TEXT_MUTED,
                    );

                    // level badge
                    let lc = e.level().color();
                    let br = egui::Rect::from_min_size(
                        pos2(rect.left() + COL_LEVEL, rect.center().y - 9.0),
                        vec2(56.0, 18.0),
                    );
                    p.rect(
                        br,
                        Rounding::same(9.0),
                        with_a(lc, 32),
                        Stroke::new(1.0, with_a(lc, 100)),
                    );
                    p.text(
                        br.center(),
                        Align2::CENTER_CENTER,
                        e.level().label(),
                        FontId::monospace(10.0),
                        lc,
                    );

                    // source + message (truncated, full text on hover)
                    let mut child = ui.child_ui(
                        egui::Rect::from_min_size(
                            pos2(rect.left() + COL_SOURCE, rect.top()),
                            vec2(COL_MSG - COL_SOURCE - 8.0, ROW_H),
                        ),
                        Layout::left_to_right(Align::Center),
                        None,
                    );
                    ellipsis_label(
                        &mut child,
                        e.source(),
                        COL_MSG - COL_SOURCE - 12.0,
                        FontId::monospace(11.5),
                        lg::ACCENT_VIOLET,
                    );

                    let mw = (rect.width() - COL_MSG - 14.0).max(60.0);
                    let mut child = ui.child_ui(
                        egui::Rect::from_min_size(
                            pos2(rect.left() + COL_MSG, rect.top()),
                            vec2(mw, ROW_H),
                        ),
                        Layout::left_to_right(Align::Center),
                        None,
                    );
                    ellipsis_label(
                        &mut child,
                        e.message(),
                        mw,
                        FontId::proportional(13.0),
                        lg::TEXT_PRIMARY,
                    );
                }
            });
    });
}

// ───────────────────────── scan status bar ─────────────────────────

#[derive(Clone, Copy, PartialEq)]
pub enum ScanBarState {
    Running,
    Paused,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScanBarAction {
    ViewTelemetry,
    Pause,
    Resume,
    Cancel,
}

/// Slim glass bar shown on every page while a scan is active (replaces the flat "Scan Paused" strip).
/// `summary` = your existing text, e.g. "147,928 files · 5.53 GB indexed".
pub fn scan_status_bar(ui: &mut Ui, state: ScanBarState, summary: &str) -> Option<ScanBarAction> {
    let (label, tone_c) = match state {
        ScanBarState::Running => ("Scanning", lg::ACCENT_CYAN),
        ScanBarState::Paused => ("Scan paused", lg::ACCENT_AMBER),
    };
    let mut act = None;
    glass_card(ui, Material::Accent(tone_c), 8.0, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            status_pill(ui, label, tone_c, state == ScanBarState::Running);
            ui.label(RichText::new(summary).size(12.5).color(lg::TEXT_SECONDARY));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if glass_button(ui, "Cancel", Tone::Danger).clicked() {
                    act = Some(ScanBarAction::Cancel);
                }
                let (txt, a) = match state {
                    ScanBarState::Paused => ("Resume", ScanBarAction::Resume),
                    ScanBarState::Running => ("Pause", ScanBarAction::Pause),
                };
                if glass_button(ui, txt, Tone::Warning).clicked() {
                    act = Some(a);
                }
                if glass_button(ui, "View live telemetry", Tone::Info).clicked() {
                    act = Some(ScanBarAction::ViewTelemetry);
                }
            });
        });
    });
    act
}
