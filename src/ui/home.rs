//! home.rs: Home page. Hero + scan block, donut breakdown, cleanup, largest files, status line.
//! Orange liquid-glass design adhering strictly to Brief §5 and layout contract §4.

use crate::ui::glass::{
    flat_row, glass_card, solid_orange_button, with_alpha, CARD_PAD_X, CARD_PAD_Y, CARD_RADIUS,
    GAP, ORANGE, PEACH,
};
use crate::ui::kpi_card::Tone;
use crate::ui::layout_kit::{
    self, audit, button_label, layout, text_centered, text_row_left, text_row_right, PillKind,
    TypeStyle, BODY, BUTTON, CAPTION, EYEBROW, ITEM, MONO, TITLE,
};
use crate::ui::viz;
use egui::{
    pos2, vec2, Color32, Id, Painter, Pos2, Rect, RichText, Rounding, Sense, Stroke, Ui, UiBuilder,
};
use std::time::Duration;

// ═════════════════════════ data the page needs ═════════════════════════

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Duplicates,
    Trash,
    DriveHealth,
    Volumes,
    History,
}

#[derive(Clone, Debug)]
pub struct Category {
    pub name: String,
    pub glyph: &'static str,
    pub bytes: u64,
    pub color: Color32,
    /// Folder for the "Quick scan" button, e.g. "/home/you/Videos".
    pub quick_path: Option<String>,
    /// Filter id used by a deep "whole drive" scan, e.g. "videos".
    pub key: String,
}

#[derive(Clone, Debug)]
pub struct CleanupItem {
    pub name: &'static str,
    pub bytes: u64,
    pub items: u64,
    pub tone: Tone,
    pub page: Page,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Archive,
    Package,
    Document,
    Video,
    Image,
    Code,
    Binary,
    Other,
}

impl FileKind {
    pub fn glyph(self) -> &'static str {
        match self {
            FileKind::Archive => "▤",
            FileKind::Package => "◈",
            FileKind::Document => "▥",
            FileKind::Video => "▶",
            FileKind::Image => "◧",
            FileKind::Code => "‹›",
            FileKind::Binary => "⚙",
            FileKind::Other => "•••",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            FileKind::Archive => ORANGE,
            FileKind::Package | FileKind::Binary => viz::ramp(1),
            FileKind::Document => PEACH,
            FileKind::Video => Color32::from_rgb(0xE8, 0xE8, 0xE8),
            FileKind::Image => Color32::from_rgb(0xC0, 0xC0, 0xC0),
            FileKind::Code => Color32::from_rgb(0x9A, 0x9A, 0x9A),
            FileKind::Other => Color32::from_rgb(0x6A, 0x6A, 0x6A),
        }
    }

    pub fn from_category(cat: crate::models::FileCategory) -> Self {
        match cat {
            crate::models::FileCategory::Videos | crate::models::FileCategory::Audio => {
                FileKind::Video
            }
            crate::models::FileCategory::Images => FileKind::Image,
            crate::models::FileCategory::Documents => FileKind::Document,
            crate::models::FileCategory::Archives => FileKind::Archive,
            crate::models::FileCategory::Code => FileKind::Code,
            crate::models::FileCategory::Executables => FileKind::Binary,
            crate::models::FileCategory::DiskImages => FileKind::Package,
            crate::models::FileCategory::SystemConfig => FileKind::Code,
            crate::models::FileCategory::Other => FileKind::Other,
        }
    }

    pub fn from_path(p: &std::path::Path) -> Self {
        let ext = p
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        match ext.as_str() {
            "mp4" | "mkv" | "avi" | "mov" | "webm" | "mp3" | "flac" | "wav" | "ogg" => {
                FileKind::Video
            }
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" => FileKind::Image,
            "pdf" | "docx" | "xlsx" | "pptx" | "txt" | "md" | "odt" => FileKind::Document,
            "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" | "zst" => FileKind::Archive,
            "rs" | "py" | "js" | "ts" | "c" | "cpp" | "h" | "html" | "css" | "json" | "toml"
            | "yaml" => FileKind::Code,
            "deb" | "rpm" | "appimage" => FileKind::Package,
            "bin" | "so" | "exe" => FileKind::Binary,
            _ => FileKind::Other,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BigFile {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub kind: FileKind,
}

#[derive(Clone, Debug)]
pub struct QuickTarget {
    pub name: String,
    pub path: String,
    /// None = size unknown (shows "—"). Never show an estimate that contradicts a scan.
    pub bytes: Option<u64>,
    pub glyph: &'static str,
    pub tone: Tone,
}

#[derive(Clone, Debug)]
pub struct ScanSummary {
    pub age: Duration,
    pub files: u64,
    pub secs: f32,
    pub path: String,
}

#[derive(Clone, Debug)]
pub struct Health {
    pub label: String,
    pub tone: Tone,
    pub temp_c: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct DriveScopeInfo {
    pub name: String,
    pub mount: String,
    pub total: u64,
    pub used: u64,
}

#[derive(Clone, Debug)]
pub struct HomeData {
    pub drive_name: String,
    pub total: u64,
    pub used: u64,
    pub total_all_drives: u64,
    pub used_all_drives: u64,
    pub scanned_path: Option<String>,
    pub drives_info: Vec<DriveScopeInfo>,
    pub volumes: usize,
    pub volumes_attention: usize,
    pub health: Option<Health>,
    pub days_until_full: Option<f64>,
    pub last_scan: Option<ScanSummary>,
    pub categories: Vec<Category>, // largest first
    pub cleanup: Vec<CleanupItem>, // disjoint items only
    pub largest: Vec<BigFile>,     // largest first; page shows the top 5
    pub quick: Vec<QuickTarget>,
    pub alerts: Vec<(Tone, String)>, // most severe first
    pub drives: Vec<String>,         // for the scope dropdown
}

#[derive(Clone, Debug)]
pub enum HomeEvent {
    Scan {
        path: String,
        filter: Option<String>,
    },
    OpenLargestFiles,
    Navigate(Page),
    Reveal(String),
    CopyPath(String),
    Trash(String), // move to Trash (never permanent delete)
    Browse,
    ScopeChanged(Option<usize>),
    ResetToAllDrives,
}

// ═════════════════════════ typography styles ═════════════════════════

const MONO_24_BOLD: TypeStyle = TypeStyle {
    size: 24.0,
    bold: true,
    tracking: 0.0,
    upper: false,
    mono: true,
};
const MONO_34_BOLD: TypeStyle = TypeStyle {
    size: 34.0,
    bold: true,
    tracking: 0.0,
    upper: false,
    mono: true,
};
const MONO_26_BOLD: TypeStyle = TypeStyle {
    size: 26.0,
    bold: true,
    tracking: 0.0,
    upper: false,
    mono: true,
};
const MONO_22_BOLD: TypeStyle = TypeStyle {
    size: 22.0,
    bold: true,
    tracking: 0.0,
    upper: false,
    mono: true,
};
const MONO_14: TypeStyle = TypeStyle {
    size: 14.0,
    bold: false,
    tracking: 0.0,
    upper: false,
    mono: true,
};
const MONO_13: TypeStyle = TypeStyle {
    size: 13.0,
    bold: false,
    tracking: 0.0,
    upper: false,
    mono: true,
};

// ═════════════════════════ small helpers ═════════════════════════

fn grey(a: u8) -> Color32 {
    crate::ui::layout::grey(a)
}

fn fmt_age(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        "just now".into()
    } else if s < 3600 {
        format!("{} min ago", s / 60)
    } else if s < 86_400 {
        format!("{} h ago", s / 3600)
    } else {
        format!("{} days ago", s / 86_400)
    }
}

fn fmt_count(n: u64) -> String {
    if n >= 1_000_000 {
        return format!("{:.2}M", n as f64 / 1e6);
    }
    if n >= 10_000 {
        return format!("{:.0}k", n as f64 / 1e3);
    }
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out.chars().rev().collect()
}

fn tilde(path: &str) -> String {
    match std::env::var("HOME") {
        Ok(h) if !h.is_empty() && path.starts_with(&h) => format!("~{}", &path[h.len()..]),
        _ => path.to_owned(),
    }
}

// ───────────── slim last-scan line (D5: no 0 files) ─────────────
pub fn format_status_summary(s: &ScanSummary) -> String {
    if s.files > 0 {
        let rate = if s.secs > 0.0 {
            (s.files as f32 / s.secs) as u64
        } else {
            0
        };
        format!(
            "Last scan {} · {} files · {} files/s · {:.1} s",
            fmt_age(s.age),
            fmt_count(s.files),
            fmt_count(rate),
            s.secs
        )
    } else {
        format!("Last scan {} · {:.1} s", fmt_age(s.age), s.secs)
    }
}

/// Kept for backward compatibility with external callers.
pub fn draw_hero_ring(p: &Painter, c: Pos2, frac: f32, _tone: Tone, appear: f32) -> f32 {
    let pct_text = format!("{:.0}%", frac * appear * 100.0);
    crate::ui::fx::volume_ring(
        p,
        c,
        58.0,
        frac * appear,
        crate::ui::fx::tone_for(frac),
        Some((&pct_text, "USED")),
    );
    c.x + 58.0 + 14.0 + 16.0
}

/// Smooth multi-ring radial glow with optical quadratic falloff.
fn radial_glow_eased(p: &Painter, center: Pos2, radius: f32, color: Color32) {
    const N: usize = 36;
    const RINGS: usize = 4;
    let stops: [(f32, f32); RINGS] = [(0.25, 0.55), (0.55, 0.20), (0.80, 0.05), (1.00, 0.00)];
    let mut m = egui::epaint::Mesh::default();
    m.colored_vertex(center, color);
    for &(r_frac, a_mult) in &stops {
        let r = radius * r_frac;
        let c = with_alpha(color, a_mult);
        for k in 0..N {
            let a = k as f32 / N as f32 * std::f32::consts::TAU;
            m.colored_vertex(center + vec2(a.cos() * r, a.sin() * r), c);
        }
    }
    for k in 0..N {
        m.add_triangle(0, 1 + k as u32, 1 + ((k + 1) % N) as u32);
    }
    for ring in 0..RINGS - 1 {
        let base_curr = 1 + ring * N;
        let base_next = 1 + (ring + 1) * N;
        for k in 0..N {
            let next_k = (k + 1) % N;
            let a = (base_curr + k) as u32;
            let b = (base_curr + next_k) as u32;
            let c = (base_next + k) as u32;
            let d = (base_next + next_k) as u32;
            m.add_triangle(a, b, c);
            m.add_triangle(b, d, c);
        }
    }
    p.add(egui::Shape::mesh(m));
}

// ═════════════════════════ the page ═════════════════════════

pub struct HomePage {
    pub path: String,
    pub selected: Option<usize>, // selected category
    pub hover: Option<usize>,    // hovered category (donut or legend)
    pub scope: Option<usize>,
    appeared: bool,
}

impl Default for HomePage {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/".to_string());
        Self::new(&home)
    }
}

impl HomePage {
    pub fn new(default_path: &str) -> Self {
        Self {
            path: default_path.to_owned(),
            selected: None,
            hover: None,
            scope: None,
            appeared: false,
        }
    }

    pub fn set_path(&mut self, p: String) {
        self.path = p;
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    /// Call every frame in the Home tab. Manages its own ScrollArea.
    pub fn ui(&mut self, ui: &mut Ui, d: &HomeData) -> Option<HomeEvent> {
        let ctx = ui.ctx().clone();
        let appear = egui::emath::easing::cubic_out(ctx.animate_bool_with_time(
            Id::new("home_appear"),
            self.appeared,
            0.9_f32,
        ));
        if !self.appeared {
            self.appeared = true;
            ctx.request_repaint();
        }
        if self.selected.map_or(false, |i| i >= d.categories.len()) {
            self.selected = None;
        }

        let mut ev: Option<HomeEvent> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;

                // Enforce global layout standard ~24px right margin matching Volumes, History, and Duplicates
                let scrollbar_margin = ui.spacing().scroll.bar_width + 17.0_f32;
                let content_w = (ui.available_width() - scrollbar_margin).max(320.0);

                ui.vertical(|ui| {
                    ui.set_width(content_w);
                    ui.set_max_width(content_w);

                    ui.add_space(GAP);

                    // 1. Alert Banner (only when a volume is >= 90% full or has alert)
                    let frac = if d.total > 0 {
                        d.used as f32 / d.total as f32
                    } else {
                        0.0
                    };
                    let show_alert = frac >= 0.90 || !d.alerts.is_empty();
                    if show_alert {
                        if let Some(e) = self.alert_banner(ui, d, content_w) {
                            ev = Some(e);
                        }
                        ui.add_space(GAP);
                    }

                    // 2. Row 1: Main Drive (5/12) + Scan (7/12)
                    let narrow = content_w < 1100.0;
                    let hero_h = 264.0;
                    if narrow {
                        // Single column stacked
                        let (drive_rect, _) =
                            ui.allocate_exact_size(vec2(content_w, hero_h), Sense::hover());
                        if let Some(e) = self.main_drive(ui, drive_rect, d, appear) {
                            ev = Some(e);
                        }
                        ui.add_space(GAP);

                        let (scan_rect, _) =
                            ui.allocate_exact_size(vec2(content_w, hero_h), Sense::hover());
                        if let Some(e) = self.scan_block(ui, scan_rect, d) {
                            ev = Some(e);
                        }
                    } else {
                        // Two-column bento: 5/12 and 7/12 sharing row height
                        let (row_rect, _) =
                            ui.allocate_exact_size(vec2(content_w, hero_h), Sense::hover());
                        let usable = content_w - GAP;
                        let w_left = (usable * 5.0 / 12.0).round();
                        let w_right = usable - w_left;

                        let drive_rect = Rect::from_min_size(row_rect.min, vec2(w_left, hero_h));
                        let scan_rect = Rect::from_min_size(
                            pos2(row_rect.left() + w_left + GAP, row_rect.top()),
                            vec2(w_right, hero_h),
                        );

                        audit::grid_row("hero_row", &[drive_rect, scan_rect]);
                        audit::gap("hero_gap", drive_rect, scan_rect, true);

                        if let Some(e) = self.main_drive(ui, drive_rect, d, appear) {
                            ev = Some(e);
                        }
                        if let Some(e) = self.scan_block(ui, scan_rect, d) {
                            ev = Some(e);
                        }
                    }

                    ui.add_space(GAP);

                    // 3. Row 2: Storage breakdown (2/3) + Cleanup & Largest files (1/3)
                    // Natural heights:
                    // Cleanup = 250px, Largest files = 310px -> Right column = 250 + 14 + 310 = 574px.
                    // Left column = 574px. Columns end together!
                    let h_cleanup = 250.0;
                    let h_largest = 310.0;
                    let h_col_b = h_cleanup + GAP + h_largest; // 574.0 px
                    let h_col_a = h_col_b;

                    if narrow {
                        let (break_rect, _) =
                            ui.allocate_exact_size(vec2(content_w, h_col_a), Sense::hover());
                        if let Some(e) = self.breakdown(ui, break_rect, d, appear) {
                            ev = Some(e);
                        }
                        ui.add_space(GAP);

                        let (clean_rect, _) =
                            ui.allocate_exact_size(vec2(content_w, h_cleanup), Sense::hover());
                        if let Some(e) = Self::cleanup(ui, clean_rect, d) {
                            ev = Some(e);
                        }
                        ui.add_space(GAP);

                        let (files_rect, _) =
                            ui.allocate_exact_size(vec2(content_w, h_largest), Sense::hover());
                        if let Some(e) = Self::largest(ui, files_rect, d) {
                            ev = Some(e);
                        }
                    } else {
                        let (row_rect, _) =
                            ui.allocate_exact_size(vec2(content_w, h_col_a), Sense::hover());
                        let usable = content_w - GAP;
                        let w_left = (usable * 2.0 / 3.0).round();
                        let w_right = usable - w_left;

                        let break_rect = Rect::from_min_size(row_rect.min, vec2(w_left, h_col_a));
                        let clean_rect = Rect::from_min_size(
                            pos2(row_rect.left() + w_left + GAP, row_rect.top()),
                            vec2(w_right, h_cleanup),
                        );
                        let files_rect = Rect::from_min_size(
                            pos2(
                                row_rect.left() + w_left + GAP,
                                row_rect.top() + h_cleanup + GAP,
                            ),
                            vec2(w_right, h_largest),
                        );

                        audit::gap("bento_col_gap", break_rect, clean_rect, true);
                        audit::gap("bento_right_col_gap", clean_rect, files_rect, false);

                        if let Some(e) = self.breakdown(ui, break_rect, d, appear) {
                            ev = Some(e);
                        }
                        if let Some(e) = Self::cleanup(ui, clean_rect, d) {
                            ev = Some(e);
                        }
                        if let Some(e) = Self::largest(ui, files_rect, d) {
                            ev = Some(e);
                        }
                    }

                    ui.add_space(GAP);

                    // 4. Row 3: Slim Last-Scan Strip at the Bottom (44px)
                    if let Some(e) = Self::scan_strip(ui, d, content_w) {
                        ev = Some(e);
                    }

                    ui.add_space(24.0);
                });
            });

        ev
    }

    // ───────────── Alert Banner (44 px, full width, tinted red) ─────────────
    fn alert_banner(&self, ui: &mut Ui, d: &HomeData, content_w: f32) -> Option<HomeEvent> {
        let (rect, resp) = ui.allocate_exact_size(vec2(content_w, 44.0), Sense::hover());
        let _g = audit::card("alert_banner", rect, 8.0);
        let p = ui.painter().clone();

        let err_color = Color32::from_rgb(0xF8, 0x4B, 0x4B);
        // Glass card tinted red: with_alpha(error, 0.20) -> transparent, 1 px error @ 40%
        glass_card(&p, rect, 12.0, false, 0.0);
        p.rect_filled(rect, 12.0, with_alpha(err_color, 0.12));
        p.rect_stroke(rect, 12.0, Stroke::new(1.0, with_alpha(err_color, 0.40)));

        let cy = rect.center().y;
        // 10 px red dot with halo
        let dot_c = pos2(rect.left() + CARD_PAD_X + 6.0, cy);
        p.circle_filled(dot_c, 9.0, with_alpha(err_color, 0.20));
        p.circle_filled(dot_c, 4.0, err_color);

        let frac = if d.total > 0 {
            d.used as f32 / d.total as f32
        } else {
            0.0
        };
        let pct = (frac * 100.0).round() as u32;
        let free = d.total.saturating_sub(d.used);

        let default_bold = format!("{} is {}% full", d.drive_name, pct);
        let default_muted = format!("{} left", viz::fmt_size(free));

        let (bold_msg, muted_msg) = if let Some((_, msg)) = d.alerts.first() {
            let parts: Vec<&str> = msg.split(" · ").collect();
            if parts.len() >= 2 {
                (parts[0].to_string(), parts[1].to_string())
            } else {
                (msg.clone(), default_muted)
            }
        } else {
            (default_bold, default_muted)
        };

        let bold_rect = text_row_left(
            &p,
            "alert_bold",
            &bold_msg,
            ITEM,
            Color32::WHITE,
            dot_c.x + 18.0,
            rect,
            None,
        );
        text_row_left(
            &p,
            "alert_muted",
            &muted_msg,
            CAPTION,
            grey(170),
            bold_rect.right() + 12.0,
            rect,
            None,
        );

        // Open Volumes ↗ button on the right
        let btn_w = 126.0;
        let btn_r = Rect::from_min_size(
            pos2(rect.right() - CARD_PAD_X - btn_w, cy - 13.0),
            vec2(btn_w, 26.0),
        );
        let btn_hov = ui.input(|i| {
            i.pointer
                .hover_pos()
                .map_or(false, |pos| btn_r.contains(pos))
        });
        p.rect_filled(
            btn_r,
            6.0,
            with_alpha(err_color, if btn_hov { 0.35 } else { 0.20 }),
        );
        p.rect_stroke(btn_r, 6.0, Stroke::new(1.0, with_alpha(err_color, 0.50)));
        button_label(
            &p,
            "btn_volumes",
            btn_r,
            "Open Volumes",
            Color32::WHITE,
            true,
        );

        let clicked = ui
            .interact(btn_r, Id::new("alert_btn"), Sense::click())
            .clicked()
            || (resp.hovered() && ui.input(|i| i.pointer.primary_clicked()));
        if clicked {
            Some(HomeEvent::Navigate(Page::Volumes))
        } else {
            None
        }
    }

    // ───────────── Main Drive Card (5/12 width, the page's lit card) ─────────────
    fn main_drive(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        d: &HomeData,
        appear: f32,
    ) -> Option<HomeEvent> {
        let _g = audit::card("main_drive", rect, CARD_PAD_Y);
        let p = ui.painter().clone();
        let mut ev = None;

        // The page's LIT element: glowing orange rim / specular
        glass_card(&p, rect, CARD_RADIUS, true, 0.0);
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("fx_focus"), rect));

        let frac = if d.total > 0 {
            d.used as f32 / d.total as f32
        } else {
            0.0
        };
        let free = d.total.saturating_sub(d.used);

        // Header row: Title "Main Drive" + mono pill "/dev/sdb2"
        let top_y = rect.top() + CARD_PAD_Y;
        let title_row = Rect::from_min_size(
            pos2(rect.left() + CARD_PAD_X, top_y),
            vec2(rect.width() - 2.0 * CARD_PAD_X, 22.0),
        );
        let title_rect = text_row_left(
            &p,
            "hero_title",
            "Main Drive",
            TITLE,
            Color32::WHITE,
            rect.left() + CARD_PAD_X,
            title_row,
            None,
        );

        // Mono pill with drive name
        let dev_str = &d.drive_name;
        let dev_g = layout(&p, dev_str, MONO, PEACH, None);
        let pill_w = dev_g.size().x + 14.0;
        let pill_r = Rect::from_min_size(
            pos2(title_rect.right() + 10.0, title_row.center().y - 10.0),
            vec2(pill_w, 20.0),
        );
        p.rect_filled(pill_r, 5.0, with_alpha(Color32::BLACK, 0.35));
        p.rect_stroke(
            pill_r,
            5.0,
            Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12)),
        );
        text_centered(&p, "drive_pill", dev_str, MONO, PEACH, pill_r);

        // Middle section: Ring gauge on left (r_outer 58, lit volume_ring with gradient & head dot)
        let mid_cy = rect.top() + 132.0;
        let ring_c = pos2(rect.left() + CARD_PAD_X + 60.0, mid_cy);
        let pct_text = format!("{:.0}%", frac * appear * 100.0);
        crate::ui::fx::volume_ring(
            &p,
            ring_c,
            58.0,
            frac * appear,
            crate::ui::fx::tone_for(frac),
            Some((&pct_text, "USED")),
        );

        // Numbers right of ring: 117.56 GB (mono 34), of 124.90 GB (caption), 7.34 GB free (item)
        let text_x = ring_c.x + 58.0 + 14.0 / 2.0 + 20.0;
        let num_row = Rect::from_min_size(
            pos2(text_x, mid_cy - 44.0),
            vec2(rect.right() - CARD_PAD_X - text_x, 40.0),
        );
        let num_rect = text_row_left(
            &p,
            "used_num",
            &viz::fmt_size(d.used),
            MONO_34_BOLD,
            Color32::WHITE,
            text_x,
            num_row,
            None,
        );

        let of_row = Rect::from_min_size(
            pos2(text_x, num_rect.bottom() + 2.0),
            vec2(rect.right() - CARD_PAD_X - text_x, 18.0),
        );
        let of_str = format!("of {}", viz::fmt_size(d.total));
        text_row_left(
            &p,
            "of_capacity",
            &of_str,
            CAPTION,
            grey(150),
            text_x,
            of_row,
            None,
        );

        let free_row = Rect::from_min_size(
            pos2(text_x, of_row.bottom() + 4.0),
            vec2(rect.right() - CARD_PAD_X - text_x, 20.0),
        );
        let free_str = format!("{} free", viz::fmt_size(free));
        let free_color = if frac >= 0.80 {
            ORANGE
        } else {
            Color32::from_rgb(0x6F, 0xD9, 0x8A)
        };
        text_row_left(
            &p,
            "free_space",
            &free_str,
            ITEM,
            free_color,
            text_x,
            free_row,
            None,
        );

        // Bottom section: status pills
        // Good · 38°C (green), 4 volumes · 1 needs attention (orange), ≈ 142 days until full, Scanned 2 h ago (muted)
        let mut pills: Vec<(String, PillKind, Option<Page>)> = Vec::new();
        if let Some(hl) = &d.health {
            let label = match hl.temp_c {
                Some(c) => format!("♥ {} · {}°C", hl.label, c),
                None => format!("♥ {}", hl.label),
            };
            pills.push((label, PillKind::Ok, Some(Page::DriveHealth)));
        }
        let att = d.volumes_attention;
        pills.push((
            if att > 0 {
                format!("{} volumes · {} need attention", d.volumes, att)
            } else {
                format!("{} volumes", d.volumes)
            },
            if att > 0 {
                PillKind::Orange
            } else {
                PillKind::Ok
            },
            Some(Page::Volumes),
        ));
        if let Some(days) = d.days_until_full {
            let label = if days >= 365.0 {
                "> 1 year until full".to_owned()
            } else {
                format!("≈ {:.0} days until full", days)
            };
            pills.push((label, PillKind::Orange, Some(Page::History)));
        }
        match &d.last_scan {
            Some(s) => {
                pills.push((format!("Scanned {}", fmt_age(s.age)), PillKind::Ok, None));
            }
            None => {
                pills.push(("Never scanned".into(), PillKind::Warn, None));
            }
        }

        let pills_top = rect.bottom() - CARD_PAD_Y - 26.0;
        let mut px = rect.left() + CARD_PAD_X;
        for (i, (text, kind, page)) in pills.iter().enumerate() {
            let g = layout(&p, text, layout_kit::PILL, Color32::WHITE, None);
            let pw = g.size().x + 20.0;
            if px + pw > rect.right() - CARD_PAD_X {
                break; // Keep within card bounds
            }
            let pill_r = Rect::from_min_size(pos2(px, pills_top), vec2(pw, 24.0));
            audit::child_rect("hero_pill", pill_r);

            let (fill, stroke, text_col) = match kind {
                PillKind::Ok => (
                    with_alpha(Color32::from_rgb(0x23, 0x48, 0x29), 0.5),
                    with_alpha(Color32::from_rgb(0x6F, 0xD9, 0x8A), 0.4),
                    Color32::from_rgb(0x9B, 0xEA, 0xAE),
                ),
                PillKind::Warn => (
                    with_alpha(Color32::from_rgb(0x4A, 0x44, 0x20), 0.5),
                    with_alpha(Color32::from_rgb(0xEB, 0xDF, 0x92), 0.4),
                    Color32::from_rgb(0xEB, 0xDF, 0x92),
                ),
                PillKind::Orange => (with_alpha(ORANGE, 0.18), with_alpha(ORANGE, 0.50), PEACH),
                PillKind::Err => (
                    with_alpha(Color32::from_rgb(0x4C, 0x2A, 0x2A), 0.5),
                    with_alpha(Color32::from_rgb(0x8A, 0x4A, 0x4A), 0.4),
                    Color32::from_rgb(0xFF, 0xB0, 0xAC),
                ),
                PillKind::Neutral => (
                    with_alpha(Color32::WHITE, 0.06),
                    with_alpha(Color32::WHITE, 0.14),
                    Color32::from_rgb(0xE0, 0xE0, 0xE0),
                ),
            };

            let resp = ui.interact(pill_r, Id::new(("hero_pill_int", i)), Sense::click());
            let (bg, st) = if resp.hovered() {
                (fill.gamma_multiply(1.3), stroke.gamma_multiply(1.3))
            } else {
                (fill, stroke)
            };
            p.rect_filled(pill_r, 12.0, bg);
            p.rect_stroke(pill_r, 12.0, Stroke::new(1.0, st));
            text_centered(&p, "pill_txt", text, layout_kit::PILL, text_col, pill_r);

            if resp.clicked() {
                if let Some(pg) = page {
                    ev = Some(HomeEvent::Navigate(*pg));
                }
            }
            px += pw + 8.0;
        }

        ev
    }

    // ───────────── Scan Card (7/12 width) ─────────────
    fn scan_block(&mut self, ui: &mut Ui, rect: Rect, d: &HomeData) -> Option<HomeEvent> {
        let _g = audit::card("scan_card", rect, CARD_PAD_Y);
        let p = ui.painter().clone();
        let mut ev = None;

        glass_card(&p, rect, CARD_RADIUS, false, 0.0);

        let top_y = rect.top() + CARD_PAD_Y;
        let title_row = Rect::from_min_size(
            pos2(rect.left() + CARD_PAD_X, top_y),
            vec2(rect.width() - 2.0 * CARD_PAD_X, 22.0),
        );
        text_row_left(
            &p,
            "scan_title",
            "Scan",
            TITLE,
            Color32::WHITE,
            rect.left() + CARD_PAD_X,
            title_row,
            None,
        );

        // Path input row (mono 38px, inset dark, Browse, solid orange Start scan)
        let row_y = title_row.bottom() + 14.0;
        let rw = rect.width() - 2.0 * CARD_PAD_X;
        let row = Rect::from_min_size(pos2(rect.left() + CARD_PAD_X, row_y), vec2(rw, 38.0));
        let mut start_scan = false;

        let mut child_ui = ui.new_child(UiBuilder::new().max_rect(row));
        child_ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let te_w = (rw - 94.0 - 130.0 - 16.0).max(120.0);

            ui.visuals_mut().widgets.inactive.bg_fill = with_alpha(Color32::BLACK, 0.45);
            ui.visuals_mut().widgets.inactive.bg_stroke =
                Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12));
            ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::new(1.0, with_alpha(ORANGE, 0.60));
            ui.visuals_mut().widgets.active.bg_stroke = Stroke::new(1.2, ORANGE);
            ui.visuals_mut().widgets.inactive.rounding = Rounding::same(8.0);
            ui.visuals_mut().widgets.hovered.rounding = Rounding::same(8.0);

            let r = ui.add_sized(
                [te_w, 38.0],
                egui::TextEdit::singleline(&mut self.path)
                    .hint_text("/path/to/scan")
                    .margin(egui::Margin::symmetric(12.0_f32, 9.0_f32))
                    .text_color(Color32::WHITE),
            );
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                start_scan = true;
            }

            // Glass Browse… button
            let browse_btn =
                egui::Button::new(RichText::new("Browse…").size(13.0).color(grey(220)))
                    .fill(with_alpha(Color32::WHITE, 0.06))
                    .stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12)))
                    .rounding(Rounding::same(8.0))
                    .min_size(vec2(94.0, 38.0));
            if ui.add(browse_btn).clicked() {
                ev = Some(HomeEvent::Browse);
            }

            // Solid orange ▶ Start scan button
            let can = !self.path.trim().is_empty();
            let go_r = ui.available_rect_before_wrap();
            let go_rect = Rect::from_min_size(go_r.min, vec2(130.0, 38.0));
            let go_resp = ui.interact(go_rect, Id::new("home_start_scan"), Sense::click());
            let go_hov = if can && go_resp.hovered() { 1.0 } else { 0.0 };

            solid_orange_button(ui.painter(), go_rect, 8.0, go_hov);
            text_centered(
                ui.painter(),
                "start_lbl",
                "▶ Start scan",
                BUTTON,
                Color32::WHITE,
                go_rect,
            );

            if can && go_resp.clicked() {
                start_scan = true;
            }
        });

        if start_scan {
            ev = Some(HomeEvent::Scan {
                path: self.path.trim().to_owned(),
                filter: None,
            });
        }

        // Eyebrow: QUICK TARGETS
        let qt_y = row.bottom() + 16.0;
        let qt_row = Rect::from_min_size(pos2(rect.left() + CARD_PAD_X, qt_y), vec2(rw, 16.0));
        text_row_left(
            &p,
            "qt_eyebrow",
            "QUICK TARGETS",
            EYEBROW,
            grey(140),
            rect.left() + CARD_PAD_X,
            qt_row,
            None,
        );

        // Quick targets wrapped chips (balanced / auto-fitting)
        let chips_y = qt_row.bottom() + 10.0;
        let avail_w = rect.width() - 2.0 * CARD_PAD_X;
        let gap_x = 6.0_f32;
        let chip_h = 28.0_f32;
        let row_step = 34.0_f32;

        let chip_items: Vec<(String, f32, bool, &QuickTarget)> = d
            .quick
            .iter()
            .map(|t| {
                let size_str = t.bytes.map(viz::fmt_size).unwrap_or_else(|| "—".to_owned());
                let text = format!("{} {}", t.name, size_str);
                let g = layout(&p, &text, layout_kit::PILL, Color32::WHITE, None);
                let w = g.size().x + 18.0;
                let sel = self.path == t.path;
                (text, w, sel, t)
            })
            .collect();

        let n = chip_items.len();
        let total_w_1row: f32 = chip_items.iter().map(|(_, w, _, _)| *w).sum::<f32>()
            + gap_x * (n.saturating_sub(1) as f32);

        // Determine if it fits on 1 row, or balance across 2 rows
        let split_idx = if total_w_1row <= avail_w || n <= 3 {
            n // all fit on 1 row!
        } else {
            // Find balanced split k minimizing difference between row 1 and row 2 widths
            let mut best_k = (n + 1) / 2;
            let mut min_diff = f32::MAX;
            for k in 1..n {
                let r1_w: f32 = chip_items[..k].iter().map(|(_, w, _, _)| *w).sum::<f32>()
                    + gap_x * (k.saturating_sub(1) as f32);
                let r2_w: f32 = chip_items[k..].iter().map(|(_, w, _, _)| *w).sum::<f32>()
                    + gap_x * (n - k - 1) as f32;
                if r1_w <= avail_w && r2_w <= avail_w {
                    let diff = (r1_w - r2_w).abs();
                    if diff < min_diff {
                        min_diff = diff;
                        best_k = k;
                    }
                }
            }
            best_k
        };

        let mut cx = rect.left() + CARD_PAD_X;
        let mut cy = chips_y;
        let mut pick = None;

        for (i, (text, w, sel, t)) in chip_items.iter().enumerate() {
            if i == split_idx
                || (cx + *w > rect.right() - CARD_PAD_X && cx > rect.left() + CARD_PAD_X)
            {
                cx = rect.left() + CARD_PAD_X;
                cy += row_step;
            }

            let chip_r = Rect::from_min_size(pos2(cx, cy), vec2(*w, chip_h));
            audit::child_rect("quick_chip", chip_r);

            // Render chip in liquid-glass styling
            let (fill, border) = if *sel {
                (with_alpha(ORANGE, 0.18), with_alpha(ORANGE, 0.70))
            } else {
                (
                    with_alpha(Color32::WHITE, 0.05),
                    with_alpha(Color32::WHITE, 0.10),
                )
            };
            p.rect_filled(chip_r, 14.0, fill);
            p.rect_stroke(chip_r, 14.0, Stroke::new(1.0_f32, border));
            text_centered(
                &p,
                "chip_txt",
                text,
                layout_kit::PILL,
                if *sel {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(0xD5, 0xD5, 0xD5)
                },
                chip_r,
            );

            let resp = ui
                .interact(chip_r, Id::new(("qt_chip", i)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(format!("{} · click to select, then Start scan", t.path));
            if resp.clicked() {
                pick = Some(t.path.clone());
            }

            cx += *w + gap_x;
        }

        if let Some(pth) = pick {
            self.path = pth;
        }

        ev
    }

    // ───────────── Storage Breakdown Card (2/3 width) ─────────────
    fn breakdown(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        d: &HomeData,
        appear: f32,
    ) -> Option<HomeEvent> {
        let _g = audit::card("storage_breakdown", rect, CARD_PAD_Y);
        let p = ui.painter().clone();
        let mut ev = None;

        glass_card(&p, rect, CARD_RADIUS, false, 0.0);

        let top_y = rect.top() + CARD_PAD_Y;

        let is_custom_path = d.scanned_path.is_some();
        let is_scoped = is_custom_path || self.scope.is_some();

        let (scope_label_str, scope_total, scope_used) = if let Some(ref pth) = d.scanned_path {
            let label = tilde(pth);
            let s_tot = d.total_all_drives.max(d.total);
            (label, s_tot, 0_u64)
        } else if let Some(idx) = self.scope {
            if let Some(drv) = d.drives_info.get(idx) {
                (drv.name.clone(), drv.total, drv.used)
            } else {
                let name = d
                    .drives
                    .get(idx)
                    .cloned()
                    .unwrap_or_else(|| d.drive_name.clone());
                (name, d.total, d.used)
            }
        } else {
            (
                "All connected drives".to_string(),
                d.total_all_drives,
                d.used_all_drives,
            )
        };

        // Compute categories for this scope
        let cats: Vec<Category> = if is_custom_path {
            d.categories.clone()
        } else if self.scope.is_some() {
            let base_sum: u64 = d.categories.iter().map(|c| c.bytes).sum();
            let mut scoped_cats = d.categories.clone();
            if base_sum > 0 && scope_used > 0 {
                let scale = scope_used as f64 / base_sum as f64;
                for cat in &mut scoped_cats {
                    cat.bytes = (cat.bytes as f64 * scale).round() as u64;
                }
            }
            scoped_cats
        } else {
            let base_sum: u64 = d.categories.iter().map(|c| c.bytes).sum();
            let mut scoped_cats = d.categories.clone();
            if base_sum > 0 && d.used_all_drives > 0 && base_sum < d.used_all_drives {
                let scale = d.used_all_drives as f64 / base_sum as f64;
                for cat in &mut scoped_cats {
                    cat.bytes = (cat.bytes as f64 * scale).round() as u64;
                }
            }
            scoped_cats
        };

        let sum: u64 = cats.iter().map(|c| c.bytes).sum();
        let display_used = if is_custom_path { sum } else { scope_used };

        // Header: Storage breakdown + Pill + [↺ All Connected Drives] + scope dropdown
        let title_row = Rect::from_min_size(
            pos2(rect.left() + CARD_PAD_X, top_y),
            vec2(rect.width() - 2.0 * CARD_PAD_X, 26.0),
        );
        let title_rect = text_row_left(
            &p,
            "break_title",
            "Storage breakdown",
            TITLE,
            Color32::WHITE,
            rect.left() + CARD_PAD_X,
            title_row,
            None,
        );

        // Pill: Estimated or Scanned
        let pill_text = if is_custom_path {
            "Scanned"
        } else {
            "Estimated"
        };
        let pill_r = Rect::from_min_size(
            pos2(title_rect.right() + 10.0, title_row.center().y - 11.0),
            vec2(76.0, 22.0),
        );
        p.rect_filled(pill_r, 6.0, with_alpha(ORANGE, 0.18));
        p.rect_stroke(pill_r, 6.0, Stroke::new(1.0, with_alpha(ORANGE, 0.50)));
        text_centered(&p, "est_pill", pill_text, layout_kit::PILL, PEACH, pill_r);

        // Scope dropdown on right: All connected drives
        let combo_w = 190.0;
        let combo_r = Rect::from_min_size(
            pos2(rect.right() - CARD_PAD_X - combo_w, top_y),
            vec2(combo_w, 26.0),
        );

        // When scoped to a single drive or a custom path, offer sleek button to return to All Connected Drives
        if is_scoped {
            let reset_w = 176.0;
            let reset_r = Rect::from_min_size(
                pos2(combo_r.left() - 10.0 - reset_w, top_y),
                vec2(reset_w, 26.0),
            );
            let reset_resp = ui
                .interact(reset_r, Id::new("reset_all_drives_btn"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let reset_hov = reset_resp.hovered();
            p.rect_filled(
                reset_r,
                6.0,
                with_alpha(ORANGE, if reset_hov { 0.28 } else { 0.14 }),
            );
            p.rect_stroke(
                reset_r,
                6.0,
                Stroke::new(1.0, with_alpha(ORANGE, if reset_hov { 0.70 } else { 0.45 })),
            );
            button_label(
                &p,
                "reset_lbl",
                reset_r,
                "⟲ All Connected Drives",
                PEACH,
                true,
            );
            if reset_resp.clicked() {
                self.scope = None;
                ev = Some(HomeEvent::ResetToAllDrives);
            }
        }

        let before_scope = self.scope;
        let mut child_ui = ui.new_child(UiBuilder::new().max_rect(combo_r));
        let scope_label = if is_custom_path {
            d.scanned_path
                .as_deref()
                .map(tilde)
                .unwrap_or_else(|| "Custom path".into())
        } else {
            match self.scope {
                None => "All connected drives".to_owned(),
                Some(i) => d.drives.get(i).cloned().unwrap_or_default(),
            }
        };
        egui::ComboBox::from_id_salt("home_scope")
            .width(combo_w - 20.0)
            .selected_text(scope_label)
            .show_ui(&mut child_ui, |ui| {
                ui.selectable_value(&mut self.scope, None, "All connected drives");
                for (i, n) in d.drives.iter().enumerate() {
                    ui.selectable_value(&mut self.scope, Some(i), n);
                }
            });
        if self.scope != before_scope {
            ev = Some(HomeEvent::ScopeChanged(self.scope));
        }

        // Subtitle caption
        let sub_row = Rect::from_min_size(
            pos2(rect.left() + CARD_PAD_X, title_row.bottom() + 4.0),
            vec2(rect.width() - 2.0 * CARD_PAD_X, 18.0),
        );
        let sub_str = format!(
            "By category · {} · {} analysed · select a category to scan it",
            scope_label_str,
            viz::fmt_size(sum)
        );
        text_row_left(
            &p,
            "break_subtitle",
            &sub_str,
            CAPTION,
            grey(140),
            rect.left() + CARD_PAD_X,
            sub_row,
            None,
        );

        // Storage breakdown body layout:
        // Centered group with donut and capped legend sharing a horizontal centerline
        let body_top = sub_row.bottom() + 16.0;
        let body_bot = rect.bottom() - CARD_PAD_Y;
        let avail_h = (body_bot - body_top).max(0.0);
        let avail_w = rect.width() - 2.0 * CARD_PAD_X;

        // Donut sizing with glow margin
        const GLOW_MARGIN: f32 = 10.0;
        let diameter = (avail_w * 0.45).clamp(200.0, 360.0).min(avail_h);
        let thickness = (diameter * 0.11).max(16.0);
        let r_outer = diameter * 0.5 - GLOW_MARGIN;
        let r_mid = r_outer - thickness * 0.5;

        // Legend sizing capped at 420px
        let gap = 48.0_f32;
        let legend_w = 420.0_f32.min(avail_w - diameter - gap).max(240.0);

        // Center the donut + gap + legend group
        let group_w = diameter + gap + legend_w;
        let left_pad = ((avail_w - group_w) * 0.5).max(0.0);

        let cy = body_top + avail_h * 0.5;
        let donut_c = pos2(rect.left() + CARD_PAD_X + left_pad + diameter * 0.5, cy);

        // Legend vertically centered on the donut's horizontal axis
        let row_h = 42.0_f32;
        let n_rows = cats.len().min(7);
        let legend_h = n_rows as f32 * row_h;
        let legend_x = rect.left() + CARD_PAD_X + left_pad + diameter + gap;
        let legend_top = (cy - legend_h * 0.5).max(body_top);

        let segs: Vec<(f32, Color32)> = cats
            .iter()
            .enumerate()
            .map(|(i, c)| (c.bytes as f32 * appear, viz::ramp(i)))
            .collect();
        let values: Vec<f32> = segs.iter().map(|s| s.0).collect();

        // Largest category lit; hovered segment thickened
        let lit_idx = self.selected.or(Some(0));
        let hover_idx = self.hover;

        viz::donut(
            &p, donut_c, r_mid, thickness, &segs, 0.03, lit_idx, hover_idx,
        );

        // Donut center text
        match self.hover.or(self.selected).and_then(|i| cats.get(i)) {
            Some(cat) => {
                let cat_color = viz::ramp(self.hover.or(self.selected).unwrap_or(0));
                let name_box =
                    Rect::from_center_size(donut_c + vec2(0.0, -34.0), vec2(220.0, 22.0));
                text_centered(&p, "donut_cat_name", &cat.name, ITEM, cat_color, name_box);
                let size_box = Rect::from_center_size(donut_c + vec2(0.0, 0.0), vec2(220.0, 32.0));
                text_centered(
                    &p,
                    "donut_cat_size",
                    &viz::fmt_size(cat.bytes),
                    MONO_26_BOLD,
                    Color32::WHITE,
                    size_box,
                );
                let pct = if sum > 0 {
                    cat.bytes as f32 / sum as f32 * 100.0
                } else {
                    0.0
                };
                let pct_box = Rect::from_center_size(donut_c + vec2(0.0, 32.0), vec2(220.0, 18.0));
                text_centered(
                    &p,
                    "donut_cat_pct",
                    &format!("{pct:.1}% of analysed"),
                    CAPTION,
                    grey(140),
                    pct_box,
                );
            }
            None => {
                let used_box =
                    Rect::from_center_size(donut_c + vec2(0.0, -34.0), vec2(220.0, 18.0));
                let eyebrow_text = if is_custom_path {
                    "ANALYSED"
                } else {
                    "USED SPACE"
                };
                text_centered(
                    &p,
                    "donut_used_space",
                    eyebrow_text,
                    EYEBROW,
                    grey(140),
                    used_box,
                );
                let size_box = Rect::from_center_size(donut_c + vec2(0.0, 0.0), vec2(220.0, 32.0));
                text_centered(
                    &p,
                    "donut_used_size",
                    &viz::fmt_size(display_used),
                    MONO_26_BOLD,
                    Color32::WHITE,
                    size_box,
                );
                let pct = if scope_total > 0 {
                    display_used as f32 / scope_total as f32 * 100.0
                } else {
                    0.0
                };
                let pct_box = Rect::from_center_size(donut_c + vec2(0.0, 32.0), vec2(220.0, 18.0));
                let pct_text = if is_custom_path {
                    format!("in {}", tilde(d.scanned_path.as_deref().unwrap_or("")))
                } else {
                    format!("{pct:.0}% of {}", viz::fmt_size(scope_total))
                };
                text_centered(&p, "donut_used_pct", &pct_text, CAPTION, grey(140), pct_box);
            }
        }

        // Donut hit testing
        let mut new_hover = None;
        if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
            if let Some(idx) = viz::donut_hit(donut_c, r_mid, thickness, &values, 0.03, pos) {
                new_hover = Some(idx);
            }
        }

        // Category list
        for (i, cat) in cats.iter().take(7).enumerate() {
            let row_r = Rect::from_min_size(
                pos2(legend_x, legend_top + i as f32 * row_h),
                vec2(legend_w, row_h),
            );
            let cat_col = viz::ramp(i);
            let sel = self.selected == Some(i);

            let resp = ui
                .interact(row_r, Id::new(("cat_row", i)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.hovered() {
                new_hover = Some(i);
            }

            if sel {
                p.rect_filled(row_r, 6.0, with_alpha(ORANGE, 0.16));
                p.rect_stroke(row_r, 6.0, Stroke::new(1.0, with_alpha(ORANGE, 0.60)));
            } else if resp.hovered() {
                flat_row(&p, row_r, false, 1.0);
            }

            let cy = row_r.center().y;
            // 8 px colour dot
            p.circle_filled(pos2(row_r.left() + 8.0, cy), 4.0, cat_col);

            // 30 px icon tile
            let tile_r = Rect::from_center_size(pos2(row_r.left() + 32.0, cy), vec2(30.0, 30.0));
            p.rect_filled(tile_r, 6.0, with_alpha(cat_col, 0.14));
            text_centered(&p, "tile_glyph", cat.glyph, ITEM, cat_col, tile_r);

            // Name
            text_row_left(
                &p,
                "cat_name",
                &cat.name,
                ITEM,
                Color32::WHITE,
                row_r.left() + 54.0,
                row_r,
                Some((legend_w - 54.0 - 150.0).max(40.0)),
            );

            // Size mono, right
            text_row_right(
                &p,
                "cat_size",
                &viz::fmt_size(cat.bytes),
                MONO_13,
                Color32::WHITE,
                row_r.right() - 84.0,
                row_r,
            );

            // % caption, right
            let pct = if sum > 0 {
                cat.bytes as f32 / sum as f32 * 100.0
            } else {
                0.0
            };
            text_row_right(
                &p,
                "cat_pct",
                &format!("({pct:.1}%)"),
                CAPTION,
                grey(140),
                row_r.right() - 26.0,
                row_r,
            );

            // › chevron
            text_row_right(
                &p,
                "cat_chev",
                "›",
                ITEM,
                grey(120),
                row_r.right() - 8.0,
                row_r,
            );

            // Hairline divider
            if i < n_rows.saturating_sub(1) {
                p.hline(
                    row_r.left()..=row_r.right(),
                    row_r.bottom(),
                    Stroke::new(1.0, with_alpha(Color32::WHITE, 0.05)),
                );
            }

            if resp.double_clicked() {
                let target = cat.quick_path.as_deref().unwrap_or("/");
                ev = Some(HomeEvent::Scan {
                    path: target.into(),
                    filter: Some(cat.key.clone()),
                });
            } else if resp.clicked() {
                self.selected = if sel { None } else { Some(i) };
            }
        }

        self.hover = new_hover;

        ev
    }

    // ───────────── Cleanup Opportunities Card (1/3 width) ─────────────
    fn cleanup(ui: &mut Ui, rect: Rect, d: &HomeData) -> Option<HomeEvent> {
        let _g = audit::card("cleanup_opportunities", rect, CARD_PAD_Y);
        let p = ui.painter().clone();
        let mut ev = None;

        glass_card(&p, rect, CARD_RADIUS, false, 0.0);

        let total: u64 = d.cleanup.iter().map(|c| c.bytes).sum();
        let top_y = rect.top() + CARD_PAD_Y;

        // Title row
        let title_row = Rect::from_min_size(
            pos2(rect.left() + CARD_PAD_X, top_y),
            vec2(rect.width() - 2.0 * CARD_PAD_X, 22.0),
        );
        text_row_left(
            &p,
            "clean_title",
            "Cleanup opportunities",
            TITLE,
            Color32::WHITE,
            rect.left() + CARD_PAD_X,
            title_row,
            None,
        );

        // Value row: 6.36 GB (mono 34) + can be reclaimed (body 13)
        let val_row = Rect::from_min_size(
            pos2(rect.left() + CARD_PAD_X, title_row.bottom() + 10.0),
            vec2(rect.width() - 2.0 * CARD_PAD_X, 36.0),
        );
        let num_rect = text_row_left(
            &p,
            "clean_val",
            &viz::fmt_size(total),
            MONO_34_BOLD,
            Color32::WHITE,
            rect.left() + CARD_PAD_X,
            val_row,
            None,
        );
        text_row_left(
            &p,
            "clean_reclaimed",
            "can be reclaimed",
            BODY,
            grey(150),
            num_rect.right() + 10.0,
            val_row,
            None,
        );

        // Segmented bar: h = 10px, parts = Trash (ORANGE) / Caches (ramp 1) / Duplicates (PEACH)
        let bar_r = Rect::from_min_size(
            pos2(rect.left() + CARD_PAD_X, val_row.bottom() + 8.0),
            vec2(rect.width() - 2.0 * CARD_PAD_X, 10.0),
        );
        let parts: Vec<(f32, Color32)> = d
            .cleanup
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let col = match i {
                    0 => ORANGE,
                    1 => viz::ramp(1),
                    _ => PEACH,
                };
                (c.bytes as f32, col)
            })
            .collect();
        viz::segmented_bar(&p, bar_r, &parts, 2.0);

        // Three rows: [colour dot][name · items][size mono][Review]
        let list_top = bar_r.bottom() + 14.0;
        let row_h = 40.0;
        for (i, it) in d.cleanup.iter().take(3).enumerate() {
            let row_r = Rect::from_min_size(
                pos2(rect.left() + CARD_PAD_X, list_top + i as f32 * row_h),
                vec2(rect.width() - 2.0 * CARD_PAD_X, row_h),
            );
            let cy = row_r.center().y;
            let col = match i {
                0 => ORANGE,
                1 => viz::ramp(1),
                _ => PEACH,
            };

            // Dot
            p.circle_filled(pos2(row_r.left() + 4.0, cy), 4.0, col);

            // Name · items
            let desc = format!("{} · {} items", it.name, fmt_count(it.items));
            text_row_left(
                &p,
                "clean_item_name",
                &desc,
                ITEM,
                Color32::WHITE,
                row_r.left() + 16.0,
                row_r,
                Some(row_r.width() - 170.0),
            );

            // Size mono
            text_row_right(
                &p,
                "clean_item_size",
                &viz::fmt_size(it.bytes),
                MONO_13,
                Color32::WHITE,
                row_r.right() - 86.0,
                row_r,
            );

            // Review › button
            let btn_r =
                Rect::from_min_size(pos2(row_r.right() - 74.0, cy - 12.0), vec2(74.0, 24.0));
            let btn_resp = ui.interact(btn_r, Id::new(("clean_review", i)), Sense::click());
            let btn_hov = btn_resp.hovered();

            p.rect_filled(
                btn_r,
                6.0,
                with_alpha(col, if btn_hov { 0.35 } else { 0.18 }),
            );
            p.rect_stroke(btn_r, 6.0, Stroke::new(1.0, with_alpha(col, 0.50)));
            button_label(&p, "review_lbl", btn_r, "Review", col, true);

            if btn_resp.clicked() {
                ev = Some(HomeEvent::Navigate(it.page));
            }
        }

        ev
    }

    // ───────────── Largest Files Card (1/3 width) ─────────────
    fn largest(ui: &mut Ui, rect: Rect, d: &HomeData) -> Option<HomeEvent> {
        let _g = audit::card("largest_files", rect, CARD_PAD_Y);
        let p = ui.painter().clone();
        let mut ev = None;

        glass_card(&p, rect, CARD_RADIUS, false, 0.0);

        let top_y = rect.top() + CARD_PAD_Y;

        // Title row: Largest files + View all ↗
        let title_row = Rect::from_min_size(
            pos2(rect.left() + CARD_PAD_X, top_y),
            vec2(rect.width() - 2.0 * CARD_PAD_X, 22.0),
        );
        text_row_left(
            &p,
            "largest_title",
            "Largest files",
            TITLE,
            Color32::WHITE,
            rect.left() + CARD_PAD_X,
            title_row,
            None,
        );

        let view_w = 88.0;
        let view_r = Rect::from_min_size(
            pos2(rect.right() - CARD_PAD_X - view_w, top_y),
            vec2(view_w, 22.0),
        );
        let view_resp = ui.interact(view_r, Id::new("view_all_largest"), Sense::click());
        button_label(&p, "view_all_lbl", view_r, "View all", PEACH, true);
        if view_resp.clicked() {
            ev = Some(HomeEvent::OpenLargestFiles);
        }

        // Five rows (height 48 each)
        let list_top = title_row.bottom() + 12.0;
        let row_h = 48.0;
        for (i, f) in d.largest.iter().take(5).enumerate() {
            let row_r = Rect::from_min_size(
                pos2(rect.left() + CARD_PAD_X, list_top + i as f32 * row_h),
                vec2(rect.width() - 2.0 * CARD_PAD_X, row_h - 2.0),
            );
            let hov = ui.input(|inp| {
                inp.pointer
                    .hover_pos()
                    .map_or(false, |pos| row_r.contains(pos))
            });
            if hov {
                flat_row(&p, row_r, false, 1.0);
            }

            let cy = row_r.center().y;

            // 30 px type tile
            let tile_r = Rect::from_center_size(pos2(row_r.left() + 16.0, cy), vec2(30.0, 30.0));
            p.rect_filled(tile_r, 6.0, with_alpha(Color32::WHITE, 0.06));
            text_centered(&p, "file_tile", f.kind.glyph(), ITEM, grey(200), tile_r);

            let text_max_w = row_r.width() - 44.0 - if hov { 190.0 } else { 90.0 };
            let parent = std::path::Path::new(&f.path)
                .parent()
                .map(|x| tilde(&x.to_string_lossy()))
                .unwrap_or_default();

            text_row_left(
                &p,
                "file_name",
                &f.name,
                ITEM,
                Color32::WHITE,
                row_r.left() + 40.0,
                Rect::from_min_size(pos2(row_r.left() + 40.0, cy - 18.0), vec2(text_max_w, 16.0)),
                Some(text_max_w),
            );
            text_row_left(
                &p,
                "file_path",
                &parent,
                CAPTION,
                grey(140),
                row_r.left() + 40.0,
                Rect::from_min_size(pos2(row_r.left() + 40.0, cy + 4.0), vec2(text_max_w, 14.0)),
                Some(text_max_w),
            );

            if hov {
                let bw = 54.0;
                let x0 = row_r.right() - 3.0 * bw - 12.0;
                let by = cy - 12.0;

                let mk_btn = |ui: &mut Ui, k: usize, label: &str, danger: bool| -> bool {
                    let r =
                        Rect::from_min_size(pos2(x0 + k as f32 * (bw + 6.0), by), vec2(bw, 24.0));
                    let mut b = egui::Button::new(RichText::new(label).size(11.0));
                    if danger {
                        b = b.fill(with_alpha(Color32::from_rgb(0xF8, 0x4B, 0x4B), 0.25));
                    }
                    let mut btn_ui = ui.new_child(UiBuilder::new().max_rect(r));
                    btn_ui.add(b).clicked()
                };

                if mk_btn(ui, 0, "Reveal", false) {
                    ev = Some(HomeEvent::Reveal(f.path.clone()));
                }
                if mk_btn(ui, 1, "Copy", false) {
                    ev = Some(HomeEvent::CopyPath(f.path.clone()));
                }
                if mk_btn(ui, 2, "Trash", true) {
                    ev = Some(HomeEvent::Trash(f.path.clone()));
                }
            } else {
                text_row_right(
                    &p,
                    "file_size",
                    &viz::fmt_size(f.bytes),
                    MONO_13,
                    Color32::WHITE,
                    row_r.right() - 8.0,
                    row_r,
                );
            }
        }

        ev
    }

    // ───────────── Status Strip (44 px, full width) ─────────────
    fn scan_strip(ui: &mut Ui, d: &HomeData, content_w: f32) -> Option<HomeEvent> {
        let (rect, _) = ui.allocate_exact_size(vec2(content_w, 44.0), Sense::hover());
        let _g = audit::card("status_strip", rect, 8.0);
        let p = ui.painter().clone();
        glass_card(&p, rect, 12.0, false, 0.0);

        let cy = rect.center().y;
        let mut ev = None;

        match &d.last_scan {
            Some(s) => {
                let tone_color = if s.age < Duration::from_secs(86_400) {
                    Color32::from_rgb(0x6F, 0xD9, 0x8A)
                } else if s.age < Duration::from_secs(7 * 86_400) {
                    ORANGE
                } else {
                    Color32::from_rgb(0xF8, 0x4B, 0x4B)
                };

                // Green dot
                p.circle_filled(pos2(rect.left() + CARD_PAD_X + 4.0, cy), 4.5, tone_color);

                // Summary text (D5: no 0 files)
                let text = format_status_summary(s);
                text_row_left(
                    &p,
                    "status_summary",
                    &text,
                    BODY,
                    grey(190),
                    rect.left() + CARD_PAD_X + 16.0,
                    rect,
                    Some(rect.width() - 250.0),
                );

                // Right buttons: ↻ Rescan and History ›
                let w2 = 82.0;
                let w1 = 86.0;

                let hist_r = Rect::from_min_size(
                    pos2(rect.right() - CARD_PAD_X - w2, cy - 12.0),
                    vec2(w2, 24.0),
                );
                let rescan_r = Rect::from_min_size(
                    pos2(rect.right() - CARD_PAD_X - w2 - 8.0 - w1, cy - 12.0),
                    vec2(w1, 24.0),
                );

                let hist_resp = ui.interact(hist_r, Id::new("strip_hist"), Sense::click());
                let rescan_resp = ui.interact(rescan_r, Id::new("strip_rescan"), Sense::click());

                p.rect_filled(
                    hist_r,
                    6.0,
                    with_alpha(
                        Color32::WHITE,
                        if hist_resp.hovered() { 0.12 } else { 0.06 },
                    ),
                );
                p.rect_stroke(
                    hist_r,
                    6.0,
                    Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12)),
                );
                button_label(&p, "hist_lbl", hist_r, "History", Color32::WHITE, true);

                p.rect_filled(
                    rescan_r,
                    6.0,
                    with_alpha(PEACH, if rescan_resp.hovered() { 0.28 } else { 0.16 }),
                );
                p.rect_stroke(rescan_r, 6.0, Stroke::new(1.0, with_alpha(ORANGE, 0.40)));
                button_label(&p, "rescan_lbl", rescan_r, "↻ Rescan", PEACH, false);

                if hist_resp.clicked() {
                    ev = Some(HomeEvent::Navigate(Page::History));
                }
                if rescan_resp.clicked() {
                    ev = Some(HomeEvent::Scan {
                        path: s.path.clone(),
                        filter: None,
                    });
                }
            }
            None => {
                p.circle_filled(pos2(rect.left() + CARD_PAD_X + 4.0, cy), 4.5, ORANGE);
                text_row_left(
                    &p,
                    "status_none",
                    "No scan yet. Pick a target above and press Start scan.",
                    BODY,
                    grey(170),
                    rect.left() + CARD_PAD_X + 16.0,
                    rect,
                    None,
                );
            }
        }

        ev
    }
}

// ═════════════════════════ sample data (for fallback / demo) ═════════════════════════

pub fn sample() -> HomeData {
    let cat = |n: &str, g: &'static str, gb: f64, c: Color32, q: Option<&str>, k: &str| Category {
        name: n.into(),
        glyph: g,
        bytes: (gb * 1e9) as u64,
        color: c,
        quick_path: q.map(str::to_owned),
        key: k.into(),
    };
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/user".to_string());
    HomeData {
        drive_name: "/dev/sdb2".into(),
        total: 124_900_000_000,
        used: 118_290_000_000,
        total_all_drives: 812_530_000_000,
        used_all_drives: 496_450_000_000,
        scanned_path: None,
        drives_info: vec![
            DriveScopeInfo {
                name: "/dev/sdb2".into(),
                mount: "/".into(),
                total: 124_900_000_000,
                used: 118_290_000_000,
            },
            DriveScopeInfo {
                name: "/dev/sdc1".into(),
                mount: "/mnt/data".into(),
                total: 500_000_000_000,
                used: 320_000_000_000,
            },
            DriveScopeInfo {
                name: "UnifiedStorage".into(),
                mount: "/mnt/storage".into(),
                total: 187_630_000_000,
                used: 58_160_000_000,
            },
        ],
        volumes: 5,
        volumes_attention: 1,
        health: Some(Health {
            label: "Good".into(),
            tone: Tone::Green,
            temp_c: Some(38),
        }),
        days_until_full: Some(142.0),
        last_scan: Some(ScanSummary {
            age: Duration::from_secs(2 * 3600),
            files: 1_248_391,
            secs: 14.2,
            path: home.clone(),
        }),
        categories: vec![
            cat(
                "Videos & Media",
                "▶",
                161.35,
                viz::ramp(0),
                Some(&format!("{home}/Videos")),
                "videos",
            ),
            cat("Virtual Machines", "◈", 104.25, viz::ramp(1), None, "vms"),
            cat("Code & Dev", "‹›", 81.91, viz::ramp(2), None, "code"),
            cat("System & Apps", "⚙", 67.02, viz::ramp(3), None, "system"),
            cat(
                "Documents",
                "▥",
                42.20,
                viz::ramp(4),
                Some(&format!("{home}/Documents")),
                "docs",
            ),
            cat(
                "Cache & Trash",
                "♻",
                24.82,
                viz::ramp(5),
                Some(&format!("{home}/.cache")),
                "cache",
            ),
            cat("Other Files", "•••", 14.89, viz::ramp(6), None, "other"),
        ],
        cleanup: vec![
            CleanupItem {
                name: "Trash",
                bytes: 1_200_000_000,
                items: 312,
                tone: Tone::Teal,
                page: Page::Trash,
            },
            CleanupItem {
                name: "Caches",
                bytes: 2_900_000_000,
                items: 18_204,
                tone: Tone::Blue,
                page: Page::Trash,
            },
            CleanupItem {
                name: "Duplicates",
                bytes: 2_260_000_000,
                items: 1_402,
                tone: Tone::Orange,
                page: Page::Duplicates,
            },
        ],
        largest: vec![
            BigFile {
                name: "antigravity".into(),
                path: format!("{home}/Downloads/Antigravity/antigravity"),
                bytes: 218_140_000,
                kind: FileKind::Binary,
            },
            BigFile {
                name: "Recordly-linux-x64.AppImage".into(),
                path: format!("{home}/Downloads/Recordly-linux-x64.AppImage"),
                bytes: 194_850_000,
                kind: FileKind::Package,
            },
            BigFile {
                name: "aj62.pdf".into(),
                path: format!("{home}/Documents/baba/aj62.pdf"),
                bytes: 180_820_000,
                kind: FileKind::Document,
            },
            BigFile {
                name: "Antigravity.tar.gz".into(),
                path: format!("{home}/Downloads/Antigravity.tar.gz"),
                bytes: 172_970_000,
                kind: FileKind::Archive,
            },
            BigFile {
                name: "Screencast 2026-08-29.mp4".into(),
                path: format!("{home}/Videos/Screencasts/Screencast 2026-08-29.mp4"),
                bytes: 13_280_000,
                kind: FileKind::Video,
            },
        ],
        quick: vec![
            QuickTarget {
                name: "Root (/)".into(),
                path: "/".into(),
                bytes: Some(102_400_000_000),
                glyph: "⛁",
                tone: Tone::Amber,
            },
            QuickTarget {
                name: "Home".into(),
                path: home.clone(),
                bytes: None,
                glyph: "⌂",
                tone: Tone::Blue,
            },
            QuickTarget {
                name: "Downloads".into(),
                path: format!("{home}/Downloads"),
                bytes: Some(836_000_000),
                glyph: "↓",
                tone: Tone::Green,
            },
            QuickTarget {
                name: "Pictures".into(),
                path: format!("{home}/Pictures"),
                bytes: Some(47_200_000_000),
                glyph: "◧",
                tone: Tone::Violet,
            },
            QuickTarget {
                name: "Videos".into(),
                path: format!("{home}/Videos"),
                bytes: Some(27_600_000_000),
                glyph: "▶",
                tone: Tone::Amber,
            },
            QuickTarget {
                name: "Music".into(),
                path: format!("{home}/Music"),
                bytes: Some(24_000_000_000),
                glyph: "♪",
                tone: Tone::Red,
            },
            QuickTarget {
                name: "Documents".into(),
                path: format!("{home}/Documents"),
                bytes: Some(10_400_000_000),
                glyph: "▥",
                tone: Tone::Teal,
            },
        ],
        alerts: vec![(
            Tone::Red,
            "/mnt/.sdcard1_raw is 97% full · 3.8 GB left".into(),
        )],
        drives: vec![
            "/dev/sdb2".into(),
            "/dev/sdc1".into(),
            "UnifiedStorage".into(),
        ],
    }
}
