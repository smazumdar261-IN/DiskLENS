//! trash.rs: Cleanup page (caches + trash bin). Hero ring, segmented bar, group cards,
//! inline inspect, sticky footer, confirmation dialog.

use crate::manage::CleanupTargetCategory;
use crate::ui::fx::{self, CheckState};
use crate::ui::glass::{self, glass_card, with_alpha, CARD_PAD_X, CARD_PAD_Y, CARD_RADIUS, ORANGE};
use crate::ui::kpi_card::{fmt_bytes, Tone};
use crate::ui::layout::grey;
use crate::ui::layout_kit::{
    self, layout, pill, text_centered, text_row_left, PillKind, BODY, BUTTON, CAPTION, EYEBROW,
    ITEM, MONO, NUMBER, PILL, TITLE,
};
use crate::ui::ui_kit::{arc, txt};
use crate::ui::viz::{self, columns, Col};
use egui::{
    pos2, vec2, Align, Align2, Color32, FontId, Frame, Id, Layout, Margin, Painter, Pos2, Rect,
    RichText, Sense, Shape, Stroke, Ui, UiBuilder,
};
use std::{
    collections::{HashMap, HashSet},
    f32::consts::{PI, TAU},
    time::Instant,
};

// ═════════════════════════ data the page needs ═════════════════════════
// Build this from ONE scan of the cache locations. Home reads its "Caches" number from here too.

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Group {
    App,
    Dev,
    System,
    Bin,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::App, Group::Dev, Group::System, Group::Bin];
    fn title(self) -> &'static str {
        match self {
            Group::App => "User application caches",
            Group::Dev => "Development package & toolchain caches",
            Group::System => "System package manager caches",
            Group::Bin => "Trash bin",
        }
    }
    fn short(self) -> &'static str {
        match self {
            Group::App => "App caches",
            Group::Dev => "Dev caches",
            Group::System => "System caches",
            Group::Bin => "Trash bin",
        }
    }
    fn glyph(self) -> &'static str {
        match self {
            Group::App => "▤",
            Group::Dev => "‹›",
            Group::System => "◈",
            Group::Bin => "♻",
        }
    }
    fn tone(self) -> Tone {
        match self {
            Group::App => Tone::Blue,
            Group::Dev => Tone::Violet,
            Group::System => Tone::Amber,
            Group::Bin => Tone::Teal,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CacheItem {
    pub path: String,
    /// Tool or app name, e.g. "runt-nightly". Primary text of the row.
    pub name: String,
    /// What it is, e.g. "Rust toolchain cache". Use "Unknown cache" when you cannot tell. Never guess.
    pub label: String,
    pub group: Group,
    pub bytes: u64,
    /// Days since the newest file inside was modified.
    pub age_days: u32,
    pub glyph: &'static str,
    pub tone: Tone,
    pub needs_root: bool,
    /// A matching process is running right now (browser, IDE...).
    pub in_use: bool,
    /// Rebuilding costs real time or bandwidth (toolchains, big registries).
    pub slow_rebuild: bool,
    /// e.g. "cargo fetch", "npm cache verify". None = rebuilt automatically on next use.
    pub rebuild_cmd: Option<String>,
}

/// Loaded lazily when a row is inspected (`TrashEvent::LoadDetails`).
#[derive(Clone, Debug, Default)]
pub struct Details {
    pub files: u64,
    pub modified_days: u32,
    /// Largest subfolders, biggest first (name, bytes).
    pub top: Vec<(String, u64)>,
}

#[derive(Clone, Debug)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    pub freed: u64,
    pub current: String,
}
#[derive(Clone, Debug)]
pub struct Freed {
    pub bytes: u64,
    pub count: usize,
    pub failed: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct TrashData {
    pub items: Vec<CacheItem>,
    pub details: HashMap<String, Details>,
    pub scanning: bool,
    /// True once the user authorised root access (system caches become selectable).
    pub root_granted: bool,
    pub deleting: Option<Progress>,
    pub result: Option<Freed>,
}

pub enum TrashEvent {
    Reveal(String), // open in file manager (the ONLY control that does this)
    CopyPath(String),
    OpenTerminal(String),
    LoadDetails(String),
    ExcludedChanged(Vec<String>), // persist these
    Preview(Vec<String>),         // simulate
    Delete(Vec<String>),          // user confirmed
    CancelDelete,
    UnlockRoot,
    Rescan,
    DismissResult,
}

// ═════════════════════════ layout tokens ═════════════════════════

const GAP: f32 = 10.0; // STACK_GAP from layout.rs
const PAD: f32 = 22.0;
const HERO_H: f32 = 160.0;
const FOOT_H: f32 = 84.0;
const HEAD_H: f32 = 60.0;
const ROW_H: f32 = 54.0;
const MORE_H: f32 = 38.0;
const DETAIL_H: f32 = 132.0;
const ZONE_W: f32 = 200.0;
const MODAL_H: f32 = 270.0;
const PREVIEW_ROWS: usize = 5;
/// Rows modified more recently than this are flagged "Recently used" and start unselected.
const RECENT_DAYS: u32 = 3;
/// At or above this the Delete button must be held.
const HOLD_OVER: u64 = 10_000_000_000;
const HOLD_SECS: f32 = 1.0;
const WHITE: Color32 = Color32::WHITE;

// ═════════════════════════ small helpers ═════════════════════════

fn neutral_pill(p: &Painter, rect: Rect, text: &str) {
    p.rect_filled(rect, 10.0, with_alpha(Color32::WHITE, 0.06));
    p.rect_stroke(
        rect,
        10.0,
        Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.12)),
    );
    text_centered(p, "trash_npill", text, PILL, grey(190), rect);
}

fn neutral_pill_w(p: &Painter, text: &str) -> f32 {
    layout(p, text, PILL, Color32::WHITE, None).size().x + 16.0
}

fn secondary_button(
    ui: &mut Ui,
    p: &Painter,
    r: Rect,
    text: &str,
    id: Id,
    enabled: bool,
) -> egui::Response {
    let resp = ui
        .interact(
            r,
            id,
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        )
        .on_hover_cursor(if enabled {
            egui::CursorIcon::PointingHand
        } else {
            egui::CursorIcon::Default
        });
    let hover = resp.hovered() && enabled;
    let fill = if !enabled {
        with_alpha(Color32::WHITE, 0.02)
    } else if hover {
        with_alpha(Color32::WHITE, 0.12)
    } else {
        with_alpha(Color32::WHITE, 0.06)
    };
    let border = if !enabled {
        with_alpha(Color32::WHITE, 0.05)
    } else if hover {
        with_alpha(Color32::WHITE, 0.24)
    } else {
        with_alpha(Color32::WHITE, 0.10)
    };
    p.rect(r, 11.0, fill, Stroke::new(1.0_f32, border));
    let text_c = if !enabled {
        grey(100)
    } else if hover {
        Color32::WHITE
    } else {
        grey(210)
    };
    text_centered(p, "trash_sec_btn", text, BUTTON, text_c, r);
    resp
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn fmt_days(d: u32) -> String {
    match d {
        0 => "today".into(),
        1 => "1d ago".into(),
        _ => format!("{d}d ago"),
    }
}

fn fmt_count(n: u64) -> String {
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

/// Middle truncation that keeps the end of the path (the part you recognise).
fn mid_trunc(s: &str, max_chars: usize) -> String {
    let n = s.chars().count();
    if n <= max_chars || max_chars < 10 {
        return s.to_owned();
    }
    let keep = max_chars - 1;
    let head = keep * 2 / 5;
    let tail = keep - head;
    let h: String = s.chars().take(head).collect();
    let t: String = s.chars().skip(n - tail).collect();
    format!("{h}…{t}")
}

fn lock_icon(p: &Painter, c: Pos2, color: Color32) {
    let mut pts = Vec::new();
    arc(c + vec2(0.0, -2.0), 3.5, PI, TAU, 8, &mut pts);
    p.add(Shape::line(pts, Stroke::new(1.6_f32, color)));
    p.rect_filled(
        Rect::from_center_size(c + vec2(0.0, 2.5), vec2(11.0, 8.0)),
        2.0,
        color,
    );
}

#[derive(Clone, Copy)]
enum Dir {
    Right,
    Down,
    Up,
}

fn chevron(p: &Painter, c: Pos2, dir: Dir, color: Color32) {
    let s = Stroke::new(1.6_f32, color);
    let (a, b, e) = match dir {
        Dir::Down => (vec2(-4.0, -2.0), vec2(0.0, 2.0), vec2(4.0, -2.0)),
        Dir::Up => (vec2(-4.0, 2.0), vec2(0.0, -2.0), vec2(4.0, 2.0)),
        Dir::Right => (vec2(-2.0, -4.0), vec2(2.0, 0.0), vec2(-2.0, 4.0)),
    };
    p.line_segment([c + a, c + b], s);
    p.line_segment([c + b, c + e], s);
}

// ═════════════════════════ the page ═════════════════════════

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Size,
    Oldest,
    Name,
}
impl Sort {
    const ALL: [Sort; 3] = [Sort::Size, Sort::Oldest, Sort::Name];
    fn label(self) -> &'static str {
        match self {
            Sort::Size => "Largest first",
            Sort::Oldest => "Oldest first",
            Sort::Name => "Name",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PurgeAgeThreshold {
    #[default]
    All,
    OlderThan7Days,
    OlderThan30Days,
    OlderThan60Days,
    OlderThan90Days,
}

impl PurgeAgeThreshold {
    pub const ALL: [PurgeAgeThreshold; 5] = [
        PurgeAgeThreshold::All,
        PurgeAgeThreshold::OlderThan7Days,
        PurgeAgeThreshold::OlderThan30Days,
        PurgeAgeThreshold::OlderThan60Days,
        PurgeAgeThreshold::OlderThan90Days,
    ];

    pub fn min_days(self) -> u32 {
        match self {
            PurgeAgeThreshold::All => 0,
            PurgeAgeThreshold::OlderThan7Days => 7,
            PurgeAgeThreshold::OlderThan30Days => 30,
            PurgeAgeThreshold::OlderThan60Days => 60,
            PurgeAgeThreshold::OlderThan90Days => 90,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PurgeAgeThreshold::All => "All ages",
            PurgeAgeThreshold::OlderThan7Days => "> 7 days old",
            PurgeAgeThreshold::OlderThan30Days => "> 30 days old",
            PurgeAgeThreshold::OlderThan60Days => "> 60 days old",
            PurgeAgeThreshold::OlderThan90Days => "> 90 days old",
        }
    }
}

#[derive(Clone)]
struct Confirm {
    paths: Vec<String>,
    bytes: u64,
}

#[derive(Default, Debug, Clone)]
pub struct Totals {
    pub total: u64,
    pub selected: u64,
    pub sel_count: usize,
    pub locked: u64,
    pub excluded: u64,
}

pub struct TrashPage {
    selected: HashSet<String>,
    known: HashSet<String>,
    excluded: HashSet<String>,
    collapsed: HashSet<Group>,
    show_all: HashSet<Group>,
    expanded: HashSet<String>,
    requested: HashSet<String>,
    filter: Option<Group>,
    search: String,
    sort: Sort,
    age_threshold: PurgeAgeThreshold,
    confirm: Option<Confirm>,
    hold_start: Option<Instant>,
    root_seen: bool,
    appeared: bool,
    pub focus_search: bool,
    pub blur: crate::ui::fx::BlurBackdrop,
}

impl Default for TrashPage {
    fn default() -> Self {
        Self::new()
    }
}

impl TrashPage {
    pub fn new() -> Self {
        Self {
            selected: HashSet::new(),
            known: HashSet::new(),
            excluded: HashSet::new(),
            collapsed: HashSet::new(),
            show_all: HashSet::new(),
            expanded: HashSet::new(),
            requested: HashSet::new(),
            filter: None,
            search: String::new(),
            sort: Sort::Size,
            age_threshold: PurgeAgeThreshold::All,
            confirm: None,
            hold_start: None,
            root_seen: false,
            appeared: false,
            focus_search: false,
            blur: crate::ui::fx::BlurBackdrop::new(),
        }
    }

    pub fn set_excluded(&mut self, paths: Vec<String>) {
        self.excluded = paths.into_iter().collect();
        for p in &self.excluded {
            self.selected.remove(p);
        }
    }
    pub fn excluded(&self) -> Vec<String> {
        let mut v: Vec<String> = self.excluded.iter().cloned().collect();
        v.sort();
        v
    }

    // ───── selection model ─────

    fn selectable(&self, it: &CacheItem, d: &TrashData) -> bool {
        (!it.needs_root || d.root_granted) && !self.excluded.contains(&it.path)
    }
    fn is_selected(&self, it: &CacheItem, d: &TrashData) -> bool {
        self.selectable(it, d) && self.selected.contains(&it.path)
    }
    fn default_selected(&self, it: &CacheItem, d: &TrashData) -> bool {
        self.selectable(it, d) && !it.in_use && it.age_days >= RECENT_DAYS
    }
    fn selected_paths(&self, d: &TrashData) -> Vec<String> {
        d.items
            .iter()
            .filter(|i| self.is_selected(i, d))
            .map(|i| i.path.clone())
            .collect()
    }

    /// Automatically select items according to an age threshold (e.g. >30 days)
    pub fn select_by_age(&mut self, threshold: PurgeAgeThreshold, d: &TrashData) {
        let min_d = threshold.min_days();
        for it in &d.items {
            if self.selectable(it, d) {
                if it.age_days >= min_d {
                    self.selected.insert(it.path.clone());
                } else {
                    self.selected.remove(&it.path);
                }
            }
        }
    }

    /// Select stale developer build caches and toolchains (>14 days, not currently in use)
    pub fn select_stale_junk(&mut self, d: &TrashData) {
        for it in &d.items {
            if self.selectable(it, d) {
                let is_stale_dev = (it.group == Group::Dev || it.group == Group::App)
                    && it.age_days >= 14
                    && !it.in_use;
                if is_stale_dev {
                    self.selected.insert(it.path.clone());
                } else {
                    self.selected.remove(&it.path);
                }
            }
        }
    }

    /// Count and total bytes of items matching the age threshold
    pub fn age_threshold_stats(&self, threshold: PurgeAgeThreshold, d: &TrashData) -> (usize, u64) {
        let min_d = threshold.min_days();
        let mut count = 0;
        let mut bytes = 0;
        for it in &d.items {
            if self.selectable(it, d) && it.age_days >= min_d {
                count += 1;
                bytes += it.bytes;
            }
        }
        (count, bytes)
    }

    pub fn totals(&self, d: &TrashData) -> Totals {
        let mut t = Totals::default();
        for it in &d.items {
            t.total += it.bytes;
            if it.needs_root && !d.root_granted {
                t.locked += it.bytes;
            } else if self.excluded.contains(&it.path) {
                t.excluded += it.bytes;
            } else if self.selected.contains(&it.path) {
                t.selected += it.bytes;
                t.sel_count += 1;
            }
        }
        t
    }

    /// New items get a sensible default selection; vanished items are forgotten.
    pub fn sync(&mut self, d: &TrashData) {
        let cur: HashSet<String> = d.items.iter().map(|i| i.path.clone()).collect();
        for it in &d.items {
            if self.known.insert(it.path.clone()) && self.default_selected(it, d) {
                self.selected.insert(it.path.clone());
            }
        }
        if d.root_granted && !self.root_seen {
            self.root_seen = true;
            for it in d.items.iter().filter(|i| i.needs_root) {
                if self.default_selected(it, d) {
                    self.selected.insert(it.path.clone());
                }
            }
        }
        self.known.retain(|k| cur.contains(k));
        self.selected.retain(|k| cur.contains(k));
        self.expanded.retain(|k| cur.contains(k));
        self.requested.retain(|k| cur.contains(k));
    }

    fn visible<'a>(&self, d: &'a TrashData) -> Vec<&'a CacheItem> {
        let q = self.search.to_lowercase();
        let mut v: Vec<&CacheItem> = d
            .items
            .iter()
            .filter(|i| {
                self.filter.map_or(true, |g| g == i.group)
                    && (q.is_empty()
                        || i.path.to_lowercase().contains(&q)
                        || i.name.to_lowercase().contains(&q)
                        || i.label.to_lowercase().contains(&q))
            })
            .collect();
        match self.sort {
            Sort::Size => v.sort_by(|a, b| b.bytes.cmp(&a.bytes)),
            Sort::Oldest => v.sort_by(|a, b| b.age_days.cmp(&a.age_days)),
            Sort::Name => v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        }
        v
    }

    fn open_confirm(&mut self, paths: Vec<String>, d: &TrashData) {
        if paths.is_empty() {
            return;
        }
        let bytes = d
            .items
            .iter()
            .filter(|i| paths.contains(&i.path))
            .map(|i| i.bytes)
            .sum();
        self.confirm = Some(Confirm { paths, bytes });
    }

    // ───── UI ─────

    /// Call every frame in the Trash tab. Do NOT wrap in a ScrollArea (it has its own).
    pub fn ui(&mut self, ui: &mut Ui, d: &TrashData) -> Option<TrashEvent> {
        let ctx = ui.ctx().clone();
        self.sync(d);
        let appear = egui::emath::easing::cubic_out(ctx.animate_bool_with_time(
            Id::new("trash_appear"),
            self.appeared,
            0.9,
        ));
        if !self.appeared {
            self.appeared = true;
            ctx.request_repaint();
        }
        let mut ev: Option<TrashEvent> = None;

        // keyboard: Esc closes the dialog, Ctrl+A selects visible, Delete opens the dialog
        if self.confirm.is_some() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.confirm = None;
                self.hold_start = None;
            }
        } else if !ctx.wants_keyboard_input() && d.deleting.is_none() {
            if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::A)) {
                let ids: Vec<String> = self
                    .visible(d)
                    .iter()
                    .filter(|i| self.selectable(i, d))
                    .map(|i| i.path.clone())
                    .collect();
                self.selected.extend(ids);
            }
            if ui.input(|i| i.key_pressed(egui::Key::Delete)) {
                let paths = self.selected_paths(d);
                self.open_confirm(paths, d);
            }
        }

        let t = self.totals(d);

        // sticky footer (must come before the scroll area)
        egui::TopBottomPanel::bottom("trash_footer")
            .exact_height(FOOT_H)
            .frame(Frame::default())
            .show_inside(ui, |ui| {
                if let Some(e) = self.footer(ui, d, &t) {
                    ev = Some(e);
                }
            });

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                crate::layout::page(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = GAP;
                    if let Some(e) = Self::result_banner(ui, d) {
                        ev = Some(e);
                    }
                    if let Some(e) = self.hero(ui, d, &t, appear) {
                        ev = Some(e);
                    }
                    self.toolbar(ui, d);

                    let vis = self.visible(d);
                    let max_bytes = d.items.iter().map(|i| i.bytes).max().unwrap_or(1);
                    let mut any = false;
                    for g in Group::ALL {
                        let items: Vec<&CacheItem> =
                            vis.iter().copied().filter(|i| i.group == g).collect();
                        if items.is_empty() {
                            continue;
                        }
                        any = true;
                        if let Some(e) = self.group_card(ui, d, g, &items, max_bytes) {
                            ev = Some(e);
                        }
                    }
                    if !any {
                        ui.add_space(30.0);
                        ui.vertical_centered(|ui| {
                            ui.weak(if d.scanning {
                                "Scanning caches…"
                            } else if d.items.is_empty() {
                                "Nothing to clean right now"
                            } else {
                                "No locations match your filter"
                            });
                        });
                    }
                    ui.add_space(8.0);
                });
            });

        if self.confirm.is_some() {
            if let Some(e) = self.confirm_modal(&ctx, d) {
                ev = Some(e);
            }
        }
        if matches!(ev, Some(TrashEvent::Rescan)) {
            self.requested.clear();
        }
        ev
    }

    // ───────────── result banner ─────────────
    fn result_banner(ui: &mut Ui, d: &TrashData) -> Option<TrashEvent> {
        let r = d.result.as_ref()?;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
        let p = ui.painter().clone();
        let is_ok = r.failed.is_empty();
        glass_card(&p, rect, 10.0, false, 0.0);
        let cy = rect.center().y;
        let dot_col = if is_ok {
            Color32::from_rgb(0x4E, 0xD4, 0x76)
        } else {
            Color32::from_rgb(0xEB, 0xDF, 0x92)
        };
        p.circle_filled(
            pos2(rect.left() + CARD_PAD_X + 6.0, cy),
            8.0,
            with_alpha(dot_col, 0.2),
        );
        p.circle_filled(pos2(rect.left() + CARD_PAD_X + 6.0, cy), 3.5, dot_col);
        let msg = if is_ok {
            format!(
                "Freed {} from {}",
                fmt_bytes(r.bytes),
                plural(r.count, "folder", "folders")
            )
        } else {
            format!(
                "Freed {} from {} · {} failed",
                fmt_bytes(r.bytes),
                plural(r.count, "folder", "folders"),
                r.failed.len()
            )
        };
        let msg_r = Rect::from_min_size(
            pos2(rect.left() + CARD_PAD_X + 22.0, cy - 9.0),
            vec2(rect.width() - 180.0, 18.0),
        );
        text_row_left(
            &p,
            "result_msg",
            &msg,
            BODY,
            Color32::WHITE,
            rect.left() + CARD_PAD_X + 22.0,
            msg_r,
            Some(rect.width() - 180.0),
        );
        if !r.failed.is_empty() {
            let tip: Vec<String> = r
                .failed
                .iter()
                .take(6)
                .map(|(p, e)| format!("{}: {}", tilde(p), e))
                .collect();
            ui.interact(
                Rect::from_min_size(rect.min, vec2(rect.width() - 140.0, rect.height())),
                Id::new("trash_fail_tip"),
                Sense::hover(),
            )
            .on_hover_text(tip.join("\n"));
        }
        let dis_w = layout(&p, "Dismiss", BUTTON, Color32::WHITE, None).size().x + 20.0;
        let dis_r = Rect::from_min_size(
            pos2(rect.right() - CARD_PAD_X - dis_w, cy - 13.0),
            vec2(dis_w, 26.0),
        );
        let clicked =
            secondary_button(ui, &p, dis_r, "Dismiss", Id::new("trash_dismiss"), true).clicked();
        clicked.then_some(TrashEvent::DismissResult)
    }

    // ───────────── hero: ring + numbers + segmented bar ─────────────
    fn hero(&mut self, ui: &mut Ui, d: &TrashData, t: &Totals, appear: f32) -> Option<TrashEvent> {
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(w, HERO_H), Sense::hover());
        let p = ui.painter().clone();
        glass_card(&p, rect, CARD_RADIUS, true, 0.0);
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("fx_focus"), rect));
        let mut ev = None;

        // ring: how much of the reclaimable space is selected
        let target = if t.total > 0 {
            t.selected as f32 / t.total as f32
        } else {
            0.0
        };
        let frac = ui
            .ctx()
            .animate_value_with_time(Id::new("trash_ring"), target, 0.25);
        let rc = pos2(rect.left() + CARD_PAD_X + 54.0, rect.center().y);
        let pct_str = format!("{:.0}%", frac * appear * 100.0);
        crate::ui::fx::volume_ring(
            &p,
            rc,
            54.0,
            frac * appear,
            crate::ui::fx::tone_for(frac),
            Some((&pct_str, "SELECTED")),
        );

        let x0 = rc.x + 54.0 + 24.0;
        let limit = rect.right() - CARD_PAD_X;

        // Eyebrow RECLAIMABLE
        let ey_r = Rect::from_min_size(pos2(x0, rect.top() + CARD_PAD_Y), vec2(limit - x0, 16.0));
        text_row_left(
            &p,
            "trash_eyebrow",
            "RECLAIMABLE",
            EYEBROW,
            grey(140),
            x0,
            ey_r,
            None,
        );

        // Main stat: 1.18 GB of 1.99 GB
        let stat_y = ey_r.bottom() + 6.0;
        let sel_str = fmt_bytes(t.selected);
        let big = layout(&p, &sel_str, NUMBER, Color32::WHITE, None);
        let big_w = big.size().x;
        p.galley(pos2(x0, stat_y), big, Color32::WHITE);

        let of_text = format!("of {}", fmt_bytes(t.total));
        let of_r = Rect::from_min_size(
            pos2(x0 + big_w + 10.0, stat_y + 10.0),
            vec2((limit - (x0 + big_w + 10.0) - 100.0).max(20.0), 18.0),
        );
        text_row_left(
            &p,
            "trash_of",
            &of_text,
            BODY,
            grey(150),
            x0 + big_w + 10.0,
            of_r,
            None,
        );

        // rescan (top right)
        let rescan_label = if d.scanning {
            "Scanning…"
        } else {
            "↻ Rescan"
        };
        let rw = layout(&p, rescan_label, BUTTON, Color32::WHITE, None)
            .size()
            .x
            + 24.0;
        let rescan_r =
            Rect::from_min_size(pos2(limit - rw, rect.top() + CARD_PAD_Y), vec2(rw, 30.0));
        if secondary_button(
            ui,
            &p,
            rescan_r,
            rescan_label,
            Id::new("trash_rescan"),
            !d.scanning,
        )
        .clicked()
        {
            ev = Some(TrashEvent::Rescan);
        }

        // pills row
        let mut px = x0;
        let py = stat_y + 36.0;
        // Locations pill (neutral)
        let loc_str = format!("{} locations", d.items.len());
        let loc_w = neutral_pill_w(&p, &loc_str);
        if px + loc_w <= limit {
            neutral_pill(
                &p,
                Rect::from_min_size(pos2(px, py), vec2(loc_w, 22.0)),
                &loc_str,
            );
            px += loc_w + 8.0;
        }

        // Warn pill: locked root items
        if t.locked > 0 {
            let lock_str = format!("{} needs root · Unlock", fmt_bytes(t.locked));
            let lw = layout(&p, &lock_str, PILL, Color32::WHITE, None).size().x + 20.0;
            if px + lw <= limit {
                let lock_r = Rect::from_min_size(pos2(px, py), vec2(lw, 22.0));
                pill(
                    &p,
                    "trash_root_pill",
                    lock_r,
                    px + lw,
                    PillKind::Warn,
                    &lock_str,
                );
                let resp = ui
                    .interact(lock_r, Id::new("trash_root_unlock_click"), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Authorize once with pkexec to include system caches");
                if resp.clicked() {
                    ev = Some(TrashEvent::UnlockRoot);
                }
                px += lw + 8.0;
            }
        }

        // Neutral pill: permanent
        let perm_str = "Permanent · apps rebuild caches";
        let perm_w = neutral_pill_w(&p, perm_str);
        if px + perm_w <= limit {
            neutral_pill(
                &p,
                Rect::from_min_size(pos2(px, py), vec2(perm_w, 22.0)),
                perm_str,
            );
        }

        // Segmented bar by group
        let mut segs: Vec<(Group, u64, u64)> = Vec::new();
        for g in Group::ALL {
            let tot: u64 = d
                .items
                .iter()
                .filter(|i| i.group == g)
                .map(|i| i.bytes)
                .sum();
            if tot == 0 {
                continue;
            }
            let sel: u64 = d
                .items
                .iter()
                .filter(|i| i.group == g && self.is_selected(i, d))
                .map(|i| i.bytes)
                .sum();
            segs.push((g, tot, sel));
        }
        if !segs.is_empty() {
            let gap = 4.0;
            let usable = (limit - x0) - gap * (segs.len() as f32 - 1.0);
            let sum: f32 = segs.iter().map(|s| s.1 as f32).sum::<f32>().max(1.0);
            let raw: Vec<f32> = segs
                .iter()
                .map(|s| (usable * s.1 as f32 / sum).max(14.0))
                .collect();
            let k = usable / raw.iter().sum::<f32>();
            let by = rect.top() + 118.0;
            let mut sx = x0;
            for (i, (g, tot, sel)) in segs.iter().enumerate() {
                let sw = raw[i] * k;
                let seg = Rect::from_min_size(pos2(sx, by), vec2(sw, 14.0));
                let is_sys = *g == Group::System;
                let col = if is_sys { grey(100) } else { ORANGE };
                p.rect_filled(seg, 6.0, grey(30));
                let fw = (sw * *sel as f32 / *tot as f32 * appear).min(sw);
                if fw > 0.5 {
                    let fill = Rect::from_min_size(seg.min, vec2(fw.max(6.0), 14.0));
                    p.rect_filled(fill.expand(2.0), 7.0, with_alpha(col, 0.15));
                    p.rect_filled(fill, 6.0, col);
                    p.rect_filled(
                        Rect::from_min_size(fill.min, vec2(fill.width(), 4.0)),
                        6.0,
                        with_alpha(Color32::WHITE, 0.18),
                    );
                }
                if self.filter == Some(*g) {
                    p.rect_stroke(seg.expand(2.0), 7.0, Stroke::new(1.5_f32, ORANGE));
                }
                let r = ui
                    .interact(seg, Id::new(("trash_seg", i)), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!(
                        "{} · {} · {} selected · click to filter",
                        g.title(),
                        fmt_bytes(*tot),
                        fmt_bytes(*sel)
                    ));
                if r.clicked() {
                    self.filter = if self.filter == Some(*g) {
                        None
                    } else {
                        Some(*g)
                    };
                }
                if sw > 90.0 {
                    let lbl = if is_sys {
                        format!("🔒 {} · {}", g.short(), fmt_bytes(*tot))
                    } else {
                        format!("{} · {}", g.short(), fmt_bytes(*tot))
                    };
                    let lbl_r =
                        Rect::from_min_size(pos2(seg.left(), seg.bottom() + 4.0), vec2(sw, 14.0));
                    text_row_left(
                        &p,
                        "trash_seg_lbl",
                        &lbl,
                        CAPTION,
                        grey(140),
                        seg.left(),
                        lbl_r,
                        Some(sw),
                    );
                }
                sx += sw + gap;
            }
        }

        ev
    }

    fn toolbar_pill_button(ui: &mut Ui, label: &str, height: f32) -> egui::Response {
        let text_w = layout(ui.painter(), label, BODY, Color32::WHITE, None)
            .size()
            .x;
        let w = text_w + 22.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(w, height), Sense::click());
        let p = ui.painter();
        let fill = if resp.is_pointer_button_down_on() {
            with_alpha(ORANGE, 0.22)
        } else if resp.hovered() {
            with_alpha(Color32::WHITE, 0.08)
        } else {
            with_alpha(Color32::WHITE, 0.04)
        };
        let stroke = if resp.hovered() {
            Stroke::new(1.0, with_alpha(Color32::WHITE, 0.20))
        } else {
            Stroke::new(1.0, with_alpha(Color32::WHITE, 0.10))
        };
        p.rect_filled(rect, height * 0.5, fill);
        p.rect_stroke(rect, height * 0.5, stroke);
        let text_color = if resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xD0, 0xD0, 0xD0)
        };
        text_centered(p, "tb_btn", label, BODY, text_color, rect);
        resp
    }

    fn render_search_box(ui: &mut Ui, search: &mut String, focus_search: &mut bool, width: f32) {
        Frame::none()
            .fill(with_alpha(Color32::WHITE, 0.04))
            .stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 0.10)))
            .rounding(15.0)
            .inner_margin(Margin::symmetric(10.0, 5.0))
            .show(ui, |ui| {
                ui.set_height(20.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(
                        egui::RichText::new("🔍")
                            .font(FontId::proportional(11.0))
                            .color(Color32::from_rgb(0x80, 0x80, 0x80)),
                    );
                    let edit_w = (width - 48.0).max(60.0);
                    let edit = egui::TextEdit::singleline(search)
                        .hint_text(
                            egui::RichText::new("Search path, app or folder…")
                                .font(FontId::proportional(12.0))
                                .color(Color32::from_rgb(0x75, 0x75, 0x75)), // subtle / blunt guide
                        )
                        .text_color(Color32::WHITE)
                        .vertical_align(egui::Align::Center)
                        .frame(false);
                    let edit_resp = ui.add_sized(vec2(edit_w, 20.0), edit);
                    if *focus_search {
                        edit_resp.request_focus();
                        *focus_search = false;
                    }
                    if !search.is_empty() {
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
                            search.clear();
                        }
                    }
                });
            });
    }

    // ───────────── toolbar ─────────────
    fn toolbar(&mut self, ui: &mut Ui, d: &TrashData) {
        let is_typing = ui.memory(|m| m.focused().is_some()) || ui.ctx().wants_keyboard_input();
        let no_modifiers =
            !ui.input(|i| i.modifiers.ctrl || i.modifiers.alt || i.modifiers.command);
        if !is_typing
            && no_modifiers
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Slash))
        {
            self.focus_search = true;
        }

        // Row 1: Category Filter Chips on the left, Search Box + Bulk Select on the right
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;

            // Filter chips
            let all_sel = self.filter.is_none();
            let all_str = format!("All {}", d.items.len());
            let all_w = layout(ui.painter(), &all_str, BODY, Color32::WHITE, None)
                .size()
                .x
                + 24.0;
            let (all_r, all_resp) = ui.allocate_exact_size(vec2(all_w, 30.0), Sense::click());
            viz::chip(ui.painter(), all_r.min, &all_str, all_sel);
            if all_resp.clicked() {
                self.filter = None;
            }

            for g in Group::ALL {
                let n = d.items.iter().filter(|i| i.group == g).count();
                if n == 0 {
                    continue;
                }
                let g_sel = self.filter == Some(g);
                let g_str = format!("{} {}", g.short(), n);
                let gw = layout(ui.painter(), &g_str, BODY, Color32::WHITE, None)
                    .size()
                    .x
                    + 24.0;
                let (gr_r, gr_resp) = ui.allocate_exact_size(vec2(gw, 30.0), Sense::click());
                viz::chip(ui.painter(), gr_r.min, &g_str, g_sel);
                if gr_resp.clicked() {
                    self.filter = if g_sel { None } else { Some(g) };
                }
            }

            // Right side of Row 1: Select none & Select all pills + Search Box (placed here per user brief)
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if Self::toolbar_pill_button(ui, "Select none", 30.0).clicked() {
                    let ids: Vec<String> = self.visible(d).iter().map(|i| i.path.clone()).collect();
                    for i in ids {
                        self.selected.remove(&i);
                    }
                }
                if Self::toolbar_pill_button(ui, "Select all", 30.0).clicked() {
                    let ids: Vec<String> = self
                        .visible(d)
                        .iter()
                        .filter(|i| self.selectable(i, d))
                        .map(|i| i.path.clone())
                        .collect();
                    self.selected.extend(ids);
                }

                // Search box placed on Row 1 before Select buttons
                let rem_w = ui.available_width() - 560.0;
                let search_w = rem_w.clamp(140.0, 230.0);
                if search_w >= 120.0 {
                    Self::render_search_box(ui, &mut self.search, &mut self.focus_search, search_w);
                }
            });
        });

        // Row 2: Sort Dropdown, Purge Age Threshold, Stale Junk, & Summary Stats
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.spacing_mut().interact_size.y = 30.0;
            ui.spacing_mut().button_padding = vec2(10.0, 5.0);

            // Glass visuals for ComboBoxes
            ui.visuals_mut().widgets.inactive.rounding = egui::Rounding::same(8.0);
            ui.visuals_mut().widgets.hovered.rounding = egui::Rounding::same(8.0);
            ui.visuals_mut().widgets.active.rounding = egui::Rounding::same(8.0);
            ui.visuals_mut().widgets.open.rounding = egui::Rounding::same(8.0);
            ui.visuals_mut().widgets.inactive.weak_bg_fill = with_alpha(Color32::WHITE, 0.04);
            ui.visuals_mut().widgets.inactive.bg_stroke =
                Stroke::new(1.0, with_alpha(Color32::WHITE, 0.10));
            ui.visuals_mut().widgets.hovered.weak_bg_fill = with_alpha(Color32::WHITE, 0.08);
            ui.visuals_mut().widgets.hovered.bg_stroke =
                Stroke::new(1.0, with_alpha(Color32::WHITE, 0.20));

            // 1. Sort Dropdown (30px high, starts on the left of Row 2)
            egui::ComboBox::from_id_salt("trash_sort")
                .selected_text(self.sort.label())
                .show_ui(ui, |ui| {
                    for s in Sort::ALL {
                        ui.selectable_value(&mut self.sort, s, s.label());
                    }
                });

            // 2. Purge Age Combo (30px high)
            let prev_age = self.age_threshold;
            egui::ComboBox::from_id_salt("trash_age_combo")
                .selected_text(format!("Purge Age: {}", self.age_threshold.label()))
                .show_ui(ui, |ui| {
                    for t in PurgeAgeThreshold::ALL {
                        ui.selectable_value(&mut self.age_threshold, t, t.label());
                    }
                });
            if prev_age != self.age_threshold && self.age_threshold != PurgeAgeThreshold::All {
                self.select_by_age(self.age_threshold, d);
            }

            // 3. Select Age Threshold button (30px high)
            if Self::toolbar_pill_button(
                ui,
                &format!("Select {}", self.age_threshold.label()),
                30.0,
            )
            .on_hover_text("Select all caches meeting the selected age threshold")
            .clicked()
            {
                self.select_by_age(self.age_threshold, d);
            }

            // 4. Select Stale Dev Junk (>14d) button (30px high)
            if Self::toolbar_pill_button(ui, "Select Stale Dev Junk (>14d)", 30.0)
                .on_hover_text("Select developer packages and build artifacts older than 14 days")
                .clicked()
            {
                self.select_stale_junk(d);
            }

            // 5. Summary Stats Label (Right-aligned, vertically centered)
            let (m_count, m_bytes) = self.age_threshold_stats(self.age_threshold, d);
            let stat_str = if self.age_threshold == PurgeAgeThreshold::All {
                format!("{} total caches ({})", m_count, fmt_bytes(m_bytes))
            } else {
                format!(
                    "{} caches ({}) qualify for purge",
                    m_count,
                    fmt_bytes(m_bytes)
                )
            };

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(stat_str)
                        .font(FontId::proportional(11.5))
                        .color(grey(140)),
                );
            });
        });
    }

    // ───────────── one group card (header + rows) ─────────────
    fn group_card(
        &mut self,
        ui: &mut Ui,
        d: &TrashData,
        g: Group,
        items: &[&CacheItem],
        max_bytes: u64,
    ) -> Option<TrashEvent> {
        let mut ev = None;
        let all: Vec<&CacheItem> = d.items.iter().filter(|i| i.group == g).collect();
        let selectable: Vec<&CacheItem> = all
            .iter()
            .copied()
            .filter(|i| self.selectable(i, d))
            .collect();
        let n_sel = selectable
            .iter()
            .filter(|i| self.selected.contains(&i.path))
            .count();
        let st = if n_sel == 0 {
            CheckState::Off
        } else if n_sel == selectable.len() {
            CheckState::On
        } else {
            CheckState::Mixed
        };
        let g_total: u64 = all.iter().map(|i| i.bytes).sum();
        let any_locked = all.iter().any(|i| i.needs_root && !d.root_granted);
        let all_locked = !all.is_empty() && all.iter().all(|i| i.needs_root && !d.root_granted);
        let collapsed = self.collapsed.contains(&g);
        let show_all = self.show_all.contains(&g);
        let limit = if show_all {
            items.len()
        } else {
            items.len().min(PREVIEW_ROWS)
        };

        // heights are deterministic, so the card can be allocated up front
        let mut h = HEAD_H;
        if !collapsed {
            let n_exp = items
                .iter()
                .take(limit)
                .filter(|i| self.expanded.contains(&i.path))
                .count();
            h += 6.0 + limit as f32 * ROW_H + n_exp as f32 * (DETAIL_H + 6.0) + 10.0;
            if items.len() > PREVIEW_ROWS {
                h += MORE_H;
            }
        }
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let p = ui.painter().clone();

        // ── header
        let head = Rect::from_min_size(rect.min, vec2(w, HEAD_H));
        let (head_resp, halo_amount) =
            crate::ui::fx::card_interaction(ui, ui.id().with(("ghead", g as u8)), head);
        glass_card(&p, rect, CARD_RADIUS, false, halo_amount);
        crate::ui::fx::card_hover_halo(&p, rect, CARD_RADIUS, halo_amount);
        let cy = head.center().y;

        // vertical vector chevron
        chevron(
            &p,
            pos2(rect.left() + CARD_PAD_X + 4.0, cy),
            if collapsed { Dir::Right } else { Dir::Down },
            grey(160),
        );

        // tri-state fx::checkbox (Off/On/Mixed)
        let cb_r =
            Rect::from_center_size(pos2(rect.left() + CARD_PAD_X + 26.0, cy), vec2(18.0, 18.0));
        let cb_resp = ui
            .interact(
                cb_r.expand(4.0),
                ui.id().with(("gcb", g as u8)),
                Sense::click(),
            )
            .on_hover_cursor(if all_locked {
                egui::CursorIcon::Default
            } else {
                egui::CursorIcon::PointingHand
            });
        let cb_hov = if cb_resp.hovered() && !all_locked {
            1.0
        } else {
            0.0
        };
        fx::checkbox(&p, cb_r, st, cb_hov);
        if cb_resp.clicked() && !all_locked {
            if st == CheckState::On {
                for i in &selectable {
                    self.selected.remove(&i.path);
                }
            } else {
                for i in &selectable {
                    self.selected.insert(i.path.clone());
                }
            }
        } else if head_resp.clicked() && !cb_resp.hovered() {
            if collapsed {
                self.collapsed.remove(&g);
            } else {
                self.collapsed.insert(g);
            }
        }

        // 34 px icon tile
        let ic =
            Rect::from_center_size(pos2(rect.left() + CARD_PAD_X + 62.0, cy), vec2(34.0, 34.0));
        p.rect_filled(ic, 8.0, with_alpha(Color32::WHITE, 0.06));
        p.rect_stroke(
            ic,
            8.0,
            Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.12)),
        );
        p.text(
            ic.center(),
            Align2::CENTER_CENTER,
            g.glyph(),
            FontId::proportional(15.0),
            grey(220),
        );

        // right-aligned size (MONO 20)
        let size_str = fmt_bytes(g_total);
        let size_g = p.layout_no_wrap(size_str, FontId::monospace(18.0), Color32::WHITE);
        let (size_w, size_h) = (size_g.size().x, size_g.size().y);
        p.galley(
            pos2(rect.right() - CARD_PAD_X - size_w, cy - size_h / 2.0),
            size_g,
            Color32::WHITE,
        );

        let tx = ic.right() + 14.0;
        let mut right_edge = rect.right() - CARD_PAD_X - size_w - 16.0;

        // for root groups a lock icon + warn pill "Unlock with sudo…"
        if any_locked {
            let label = "Unlock with sudo…";
            let pw = layout(&p, label, PILL, Color32::WHITE, None).size().x + 20.0;
            let pill_r = Rect::from_min_size(pos2(right_edge - pw, cy - 11.0), vec2(pw, 22.0));
            pill(
                &p,
                "trash_gunlock",
                pill_r,
                right_edge,
                PillKind::Warn,
                label,
            );
            let resp = ui
                .interact(pill_r, Id::new(("trash_unlock", g as u8)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Authorize once with pkexec to include system caches");
            if resp.clicked() {
                ev = Some(TrashEvent::UnlockRoot);
            }
            right_edge -= pw + 12.0;
        }

        // TITLE 16 + caption
        let title_w = (right_edge - tx).max(60.0);
        let t_rect = Rect::from_min_size(pos2(tx, cy - 18.0), vec2(title_w, 20.0));
        text_row_left(
            &p,
            "g_title",
            g.title(),
            TITLE,
            Color32::WHITE,
            tx,
            t_rect,
            Some(title_w),
        );

        let sub = if all_locked {
            format!(
                "{} · needs root",
                plural(all.len(), "location", "locations")
            )
        } else {
            format!(
                "{} · {} selected",
                plural(all.len(), "location", "locations"),
                n_sel
            )
        };
        let s_rect = Rect::from_min_size(pos2(tx, cy + 2.0), vec2(title_w, 16.0));
        text_row_left(
            &p,
            "g_sub",
            &sub,
            CAPTION,
            grey(140),
            tx,
            s_rect,
            Some(title_w),
        );

        // ── rows
        if !collapsed {
            p.hline(
                (rect.left() + CARD_PAD_X)..=(rect.right() - CARD_PAD_X),
                rect.top() + HEAD_H,
                Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.08)),
            );
            let mut y = rect.top() + HEAD_H + 6.0;
            for it in items.iter().take(limit) {
                let was_exp = self.expanded.contains(&it.path);
                let rr = Rect::from_min_size(pos2(rect.left() + 8.0, y), vec2(w - 16.0, ROW_H));
                if let Some(e) = self.row(ui, rr, it, d, max_bytes) {
                    ev = Some(e);
                }
                y += ROW_H;
                if was_exp {
                    let dr = Rect::from_min_size(
                        pos2(rect.left() + CARD_PAD_X, y),
                        vec2(w - 2.0 * CARD_PAD_X, DETAIL_H),
                    );
                    if let Some(e) = self.detail(ui, dr, it, d) {
                        ev = Some(e);
                    }
                    if !d.details.contains_key(&it.path) && self.requested.insert(it.path.clone()) {
                        ev = Some(TrashEvent::LoadDetails(it.path.clone()));
                    }
                    y += DETAIL_H + 6.0;
                }
            }
            if items.len() > PREVIEW_ROWS {
                let mr = Rect::from_min_size(pos2(rect.left() + 8.0, y), vec2(w - 16.0, MORE_H));
                let resp = ui
                    .interact(mr, ui.id().with(("more", g as u8)), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.hovered() {
                    p.rect_filled(mr, 8.0, with_alpha(Color32::WHITE, 0.04));
                }
                let label = if show_all {
                    "Show less".to_owned()
                } else {
                    format!("Show {} more", items.len() - limit)
                };
                let lg = layout(&p, &label, CAPTION, grey(160), None);
                let tw = lg.size().x;
                let lx = mr.center().x - tw / 2.0 - 8.0;
                p.galley(pos2(lx, mr.center().y - lg.size().y / 2.0), lg, grey(160));
                chevron(
                    &p,
                    pos2(lx + tw + 14.0, mr.center().y),
                    if show_all { Dir::Up } else { Dir::Down },
                    grey(160),
                );
                if resp.clicked() {
                    if show_all {
                        self.show_all.remove(&g);
                    } else {
                        self.show_all.insert(g);
                    }
                }
            }
        }
        ev
    }

    // ───────────── one row ─────────────
    fn row(
        &mut self,
        ui: &mut Ui,
        rr: Rect,
        it: &CacheItem,
        d: &TrashData,
        max_bytes: u64,
    ) -> Option<TrashEvent> {
        let mut ev: Option<TrashEvent> = None;
        let p = ui.painter().clone();
        let locked = it.needs_root && !d.root_granted;
        let excluded = self.excluded.contains(&it.path);
        let in_use = it.in_use;
        let dim = locked || excluded;
        let selected = !dim && self.selected.contains(&it.path);

        let resp = ui.interact(rr, ui.id().with(("row", &it.path)), Sense::click());
        let hov = resp.hovered();
        if selected {
            p.rect_filled(rr, 8.0, with_alpha(ORANGE, 0.08));
        } else if hov {
            p.rect_filled(rr, 8.0, with_alpha(Color32::WHITE, 0.04));
        }

        // Columns:
        // [Fixed 28 checkbox][Fixed 34 tile][Flex name block][Fixed 76 status pill][Fixed 64 age][Fixed 88 size][Fixed 28 ⋮ menu]
        let cols = columns(
            rr,
            &[
                Col::Fixed(28.0),
                Col::Fixed(34.0),
                Col::Flex(1.0),
                Col::Fixed(76.0),
                Col::Fixed(64.0),
                Col::Fixed(88.0),
                Col::Fixed(28.0),
            ],
            8.0,
            12.0,
        );

        let cb_col = cols[0];
        let tile_col = cols[1];
        let name_col = cols[2];
        let pill_col = cols[3];
        let age_col = cols[4];
        let size_col = cols[5];
        let menu_col = cols[6];

        // 1. Checkbox
        let cb_r = Rect::from_center_size(cb_col.center(), vec2(18.0, 18.0));
        let mut cb_clicked = false;
        if locked {
            lock_icon(&p, cb_col.center(), Color32::from_rgb(0xEB, 0xDF, 0x92));
            ui.interact(cb_col, ui.id().with(("lock", &it.path)), Sense::hover())
                .on_hover_text("Requires root privileges");
        } else if in_use {
            fx::checkbox(&p, cb_r, CheckState::Off, 0.0);
            ui.interact(cb_col, ui.id().with(("inuse", &it.path)), Sense::hover())
                .on_hover_text(format!("In use by {}: close it to clean", it.name));
        } else {
            let cb_st = if selected {
                CheckState::On
            } else {
                CheckState::Off
            };
            let cb_resp = ui
                .interact(cb_col, ui.id().with(("row_cb", &it.path)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            fx::checkbox(&p, cb_r, cb_st, if cb_resp.hovered() { 1.0 } else { 0.0 });
            if cb_resp.clicked() {
                cb_clicked = true;
            }
        }

        // 2. Tile: 34 px icon tile
        let tile_r = Rect::from_center_size(tile_col.center(), vec2(30.0, 30.0));
        p.rect_filled(tile_r, 6.0, with_alpha(Color32::WHITE, 0.05));
        p.rect_stroke(
            tile_r,
            6.0,
            Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.08)),
        );
        p.text(
            tile_r.center(),
            Align2::CENTER_CENTER,
            it.glyph,
            FontId::proportional(13.5),
            if dim { grey(120) } else { grey(210) },
        );

        // 3. Name block: ITEM name + CAPTION type + MONO path (one line) with a 4 px relative-size bar under it (orange @ 60 %, scaled to group's largest)
        let cy = rr.center().y;
        let line_y = cy - 8.0;
        let name_fg = if dim { grey(140) } else { Color32::WHITE };
        let name_g = layout(&p, &it.name, ITEM, name_fg, None);
        let nw = name_g.size().x;
        p.galley(
            pos2(name_col.left(), line_y - name_g.size().y / 2.0),
            name_g,
            name_fg,
        );

        let mut nx = name_col.left() + nw + 8.0;
        let max_nx = name_col.right();
        if nx + 40.0 < max_nx {
            let label_g = layout(&p, &it.label, CAPTION, grey(140), None);
            let lw = label_g.size().x;
            if nx + lw < max_nx {
                p.galley(
                    pos2(nx, line_y - label_g.size().y / 2.0),
                    label_g,
                    grey(140),
                );
                nx += lw + 8.0;
            }
        }
        if nx + 30.0 < max_nx {
            let path_avail = max_nx - nx;
            let path_chars = (path_avail / 6.8).max(8.0) as usize;
            let trunc_path = mid_trunc(&tilde(&it.path), path_chars);
            let path_g = layout(&p, &trunc_path, MONO, grey(120), None);
            p.galley(pos2(nx, line_y - path_g.size().y / 2.0), path_g, grey(120));
        }

        // 4 px relative-size bar under it
        let track =
            Rect::from_min_size(pos2(name_col.left(), cy + 9.0), vec2(name_col.width(), 4.0));
        p.rect_filled(track, 2.0, with_alpha(Color32::WHITE, 0.06));
        let frac = (it.bytes as f32 / max_bytes.max(1) as f32).clamp(0.01, 1.0);
        let fill_w = name_col.width() * frac;
        p.rect_filled(
            Rect::from_min_size(track.min, vec2(fill_w, 4.0)),
            2.0,
            with_alpha(ORANGE, if dim { 0.20 } else { 0.60 }),
        );

        // 4. Status pill: Safe (ok), In use (error), Needs root (warn), Excluded (neutral)
        let pill_r = Rect::from_center_size(pill_col.center(), vec2(pill_col.width(), 20.0));
        if locked {
            pill(
                &p,
                "trash_pill",
                pill_r,
                pill_col.right(),
                PillKind::Warn,
                "Needs root",
            );
        } else if excluded {
            neutral_pill(&p, pill_r, "Excluded");
        } else if in_use {
            pill(
                &p,
                "trash_pill",
                pill_r,
                pill_col.right(),
                PillKind::Err,
                "In use",
            );
        } else if it.age_days < RECENT_DAYS {
            pill(
                &p,
                "trash_pill",
                pill_r,
                pill_col.right(),
                PillKind::Warn,
                "Recent",
            );
        } else {
            pill(
                &p,
                "trash_pill",
                pill_r,
                pill_col.right(),
                PillKind::Ok,
                "Safe",
            );
        }

        // 5. Age: fmt_days in CAPTION (grey 140)
        let age_str = fmt_days(it.age_days);
        let age_g = layout(&p, &age_str, CAPTION, grey(140), None);
        p.galley(
            pos2(age_col.right() - age_g.size().x, cy - age_g.size().y / 2.0),
            age_g,
            grey(140),
        );

        // 6. Size: fmt_bytes in MONO
        let size_str = fmt_bytes(it.bytes);
        let size_fg = if dim { grey(130) } else { Color32::WHITE };
        let size_g = layout(&p, &size_str, MONO, size_fg, None);
        p.galley(
            pos2(
                size_col.right() - size_g.size().x,
                cy - size_g.size().y / 2.0,
            ),
            size_g,
            size_fg,
        );

        // 7. Menu: ⋮
        let menu_r = Rect::from_center_size(menu_col.center(), vec2(26.0, 26.0));
        {
            let mut mui = ui.new_child(UiBuilder::new().max_rect(menu_r));
            let ui = &mut mui;
            ui.spacing_mut().button_padding = vec2(8.0, 4.0);
            ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
            ui.menu_button("⋮", |ui| {
                if ui.button("Copy path").clicked() {
                    ev = Some(TrashEvent::CopyPath(it.path.clone()));
                    ui.close_menu();
                }
                if ui.button("Open terminal here").clicked() {
                    ev = Some(TrashEvent::OpenTerminal(it.path.clone()));
                    ui.close_menu();
                }
                ui.separator();
                let exp = self.expanded.contains(&it.path);
                if ui
                    .button(if exp {
                        "Hide details"
                    } else {
                        "Inspect details"
                    })
                    .clicked()
                {
                    if exp {
                        self.expanded.remove(&it.path);
                    } else {
                        self.expanded.insert(it.path.clone());
                    }
                    ui.close_menu();
                }
                if ui.button("Reveal in file manager").clicked() {
                    ev = Some(TrashEvent::Reveal(it.path.clone()));
                    ui.close_menu();
                }
                ui.separator();
                if excluded {
                    if ui.button("Include in cleanups").clicked() {
                        self.excluded.remove(&it.path);
                        ev = Some(TrashEvent::ExcludedChanged(self.excluded()));
                        ui.close_menu();
                    }
                } else if ui.button("Exclude from cleanups").clicked() {
                    self.excluded.insert(it.path.clone());
                    self.selected.remove(&it.path);
                    ev = Some(TrashEvent::ExcludedChanged(self.excluded()));
                    ui.close_menu();
                }
                ui.separator();
                let red = Color32::from_rgb(0xFF, 0x6B, 0x6B);
                let del = egui::Button::new(RichText::new("Delete only this…").color(red));
                if ui.add_enabled(!locked, del).clicked() {
                    self.open_confirm(vec![it.path.clone()], d);
                    ui.close_menu();
                }
            });
        }

        // row click toggles the selection (checkbox behaviour for the whole row)
        let clicked = resp.clicked();
        resp.on_hover_text(it.path.clone());
        if (clicked || cb_clicked)
            && !dim
            && !in_use
            && !menu_r.contains(ui.input(|i| i.pointer.interact_pos().unwrap_or_default()))
        {
            if !self.selected.remove(&it.path) {
                self.selected.insert(it.path.clone());
            }
        }
        ev
    }

    // ───────────── inline inspect panel ─────────────
    fn detail(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        it: &CacheItem,
        d: &TrashData,
    ) -> Option<TrashEvent> {
        let p = ui.painter().clone();
        p.rect_filled(rect, 12.0, with_alpha(Color32::WHITE, 0.03));
        p.rect_stroke(
            rect,
            12.0,
            Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.08)),
        );
        let lx = rect.left() + 18.0;
        match d.details.get(&it.path) {
            None => {
                p.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "Reading folder…",
                    FontId::proportional(12.5),
                    grey(130),
                );
            }
            Some(dt) => {
                let col2 = rect.left() + rect.width() * 0.40;
                let kv = |y: f32, k: &str, v: &str| {
                    p.text(
                        pos2(lx, rect.top() + y),
                        Align2::LEFT_CENTER,
                        k,
                        FontId::proportional(9.5),
                        grey(110),
                    );
                    p.text(
                        pos2(lx, rect.top() + y + 16.0),
                        Align2::LEFT_CENTER,
                        v,
                        FontId::monospace(12.5),
                        WHITE,
                    );
                };
                kv(18.0, "FILES", &fmt_count(dt.files));
                kv(52.0, "LAST MODIFIED", &fmt_days(dt.modified_days));
                p.text(
                    pos2(lx, rect.top() + 86.0),
                    Align2::LEFT_CENTER,
                    "REBUILDS WITH",
                    FontId::proportional(9.5),
                    grey(110),
                );
                match &it.rebuild_cmd {
                    Some(cmd) => {
                        let cr = Rect::from_min_size(
                            pos2(lx, rect.top() + 92.0),
                            vec2(col2 - lx - 16.0, 20.0),
                        );
                        let r = ui
                            .interact(cr, ui.id().with(("rebuild", &it.path)), Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Click to copy");
                        txt(
                            &p,
                            pos2(lx, rect.top() + 95.0),
                            cmd,
                            FontId::monospace(12.0),
                            ORANGE,
                            cr.width(),
                        );
                        if r.clicked() {
                            ui.ctx().copy_text(cmd.clone());
                        }
                    }
                    None => {
                        p.text(
                            pos2(lx, rect.top() + 102.0),
                            Align2::LEFT_CENTER,
                            "Automatically, on next use",
                            FontId::proportional(12.0),
                            grey(150),
                        );
                    }
                }
                p.text(
                    pos2(col2, rect.top() + 18.0),
                    Align2::LEFT_CENTER,
                    "LARGEST SUBFOLDERS",
                    FontId::proportional(9.5),
                    grey(110),
                );
                let top_max = dt.top.first().map(|t| t.1).unwrap_or(1).max(1);
                let list_w = rect.right() - 18.0 - col2;
                for (i, (name, b)) in dt.top.iter().take(5).enumerate() {
                    let y = rect.top() + 42.0 + i as f32 * 17.0;
                    let f = *b as f32 / top_max as f32;
                    p.rect_filled(
                        Rect::from_min_size(pos2(col2, y - 7.0), vec2(list_w * f, 14.0)),
                        4.0,
                        with_alpha(ORANGE, 0.18),
                    );
                    txt(
                        &p,
                        pos2(col2 + 6.0, y - 6.5),
                        name,
                        FontId::monospace(11.5),
                        grey(200),
                        list_w - 90.0,
                    );
                    p.text(
                        pos2(col2 + list_w - 6.0, y),
                        Align2::RIGHT_CENTER,
                        fmt_bytes(*b),
                        FontId::monospace(11.5),
                        WHITE,
                    );
                }
            }
        }
        None
    }

    // ───────────── sticky footer ─────────────
    fn footer(&mut self, ui: &mut Ui, d: &TrashData, t: &Totals) -> Option<TrashEvent> {
        let mut ev = None;
        let scrollbar_margin = ui.spacing().scroll.bar_width + 17.0_f32;
        let content_w = (ui.available_width() - scrollbar_margin).max(320.0);
        let (full, _) = ui.allocate_exact_size(vec2(ui.available_width(), FOOT_H), Sense::hover());
        let rect = Rect::from_min_size(
            pos2(full.left(), full.top() + 8.0),
            vec2(content_w, FOOT_H - 16.0),
        );
        let p = ui.painter().clone();
        glass_card(&p, rect, CARD_RADIUS, false, 0.0);
        let cy = rect.center().y;

        // while deleting: progress + cancel
        if let Some(pr) = &d.deleting {
            let frac = if pr.total > 0 {
                pr.done as f32 / pr.total as f32
            } else {
                0.0
            };
            let msg = format!(
                "Deleting {} of {} · {} freed",
                pr.done,
                pr.total,
                fmt_bytes(pr.freed)
            );
            let msg_r = Rect::from_min_size(
                pos2(rect.left() + CARD_PAD_X, cy - 18.0),
                vec2(rect.width() - 2.0 * CARD_PAD_X - 140.0, 18.0),
            );
            text_row_left(
                &p,
                "del_msg",
                &msg,
                BODY,
                Color32::WHITE,
                rect.left() + CARD_PAD_X,
                msg_r,
                None,
            );

            let br = Rect::from_min_size(
                pos2(rect.left() + CARD_PAD_X, cy + 6.0),
                vec2(rect.width() - 2.0 * CARD_PAD_X - 140.0, 8.0),
            );
            p.rect_filled(br, 4.0, grey(30));
            p.rect_filled(
                Rect::from_min_size(br.min, vec2(br.width() * frac, 8.0)),
                4.0,
                ORANGE,
            );

            let cancel_r = Rect::from_min_size(
                pos2(rect.right() - CARD_PAD_X - 110.0, cy - 17.0),
                vec2(110.0, 34.0),
            );
            if secondary_button(
                ui,
                &p,
                cancel_r,
                "Cancel",
                Id::new("trash_cancel_del"),
                true,
            )
            .clicked()
            {
                ev = Some(TrashEvent::CancelDelete);
            }
            ui.ctx().request_repaint();
            return ev;
        }

        // selected total MONO 24 + caption
        let sel_str = fmt_bytes(t.selected);
        let big = layout(&p, &sel_str, NUMBER, Color32::WHITE, None);
        p.galley(
            pos2(rect.left() + CARD_PAD_X, cy - big.size().y / 2.0 - 6.0),
            big,
            Color32::WHITE,
        );

        let mut sub = format!(
            "{} selected of {} reclaimable",
            plural(t.sel_count, "folder", "folders"),
            fmt_bytes(t.total)
        );
        if t.locked > 0 {
            sub += &format!(" · {} needs root", fmt_bytes(t.locked));
        }
        if t.excluded > 0 {
            sub += &format!(" · {} excluded", fmt_bytes(t.excluded));
        }
        let sub_r = Rect::from_min_size(
            pos2(rect.left() + CARD_PAD_X, cy + 10.0),
            vec2(rect.width() - 2.0 * CARD_PAD_X - 360.0, 16.0),
        );
        text_row_left(
            &p,
            "foot_sub",
            &sub,
            CAPTION,
            grey(140),
            rect.left() + CARD_PAD_X,
            sub_r,
            Some(rect.width() - 2.0 * CARD_PAD_X - 360.0),
        );

        let can = t.sel_count > 0 && !d.scanning;

        // Right side: [Preview cleanup] [Reclaim <bytes>]
        let reclaim_label = format!("Reclaim {}", fmt_bytes(t.selected));
        let rec_w = (layout(&p, &reclaim_label, BUTTON, Color32::WHITE, None)
            .size()
            .x
            + 28.0)
            .max(160.0);
        let rec_r = Rect::from_min_size(
            pos2(rect.right() - CARD_PAD_X - rec_w, cy - 19.0),
            vec2(rec_w, 38.0),
        );
        let rec_resp = ui
            .interact(
                rec_r,
                Id::new("trash_reclaim_btn"),
                if can { Sense::click() } else { Sense::hover() },
            )
            .on_hover_cursor(if can {
                egui::CursorIcon::PointingHand
            } else {
                egui::CursorIcon::Default
            });
        let rec_resp = if can {
            rec_resp
        } else {
            rec_resp.on_disabled_hover_text("Select at least one cache to reclaim")
        };

        if can {
            glass::solid_orange_button(&p, rec_r, 10.0, if rec_resp.hovered() { 1.0 } else { 0.0 });
            layout_kit::button_label(
                &p,
                "trash_reclaim_lbl",
                rec_r,
                &reclaim_label,
                glass::ORANGE_LABEL,
                false,
            );
        } else {
            p.rect(
                rec_r,
                10.0,
                with_alpha(Color32::WHITE, 0.03),
                Stroke::new(1.0, with_alpha(Color32::WHITE, 0.06)),
            );
            text_centered(
                &p,
                "trash_reclaim_dis",
                &reclaim_label,
                BUTTON,
                grey(100),
                rec_r,
            );
        }

        if rec_resp.clicked() && can {
            let paths = self.selected_paths(d);
            self.open_confirm(paths, d);
        }

        let prev_w = 140.0;
        let prev_r = Rect::from_min_size(
            pos2(rec_r.left() - 12.0 - prev_w, cy - 19.0),
            vec2(prev_w, 38.0),
        );
        let prev_resp = secondary_button(
            ui,
            &p,
            prev_r,
            "Preview cleanup",
            Id::new("trash_preview_btn"),
            can,
        )
        .on_hover_text(if can {
            "Simulate: shows what would be removed, deletes nothing"
        } else {
            "Select at least one cache to preview"
        });
        if prev_resp.clicked() && can {
            ev = Some(TrashEvent::Preview(self.selected_paths(d)));
        }

        ev
    }

    // ───────────── confirmation dialog ─────────────
    fn confirm_modal(&mut self, ctx: &egui::Context, d: &TrashData) -> Option<TrashEvent> {
        let is_open = self.confirm.is_some();
        if !self.blur.update(ctx, is_open) {
            return None;
        }
        let c = self.confirm.clone()?;
        let (mut close, mut go) = (false, false);
        let screen = ctx.screen_rect();

        egui::Area::new(Id::new("trash_dim"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                self.blur.paint(ctx, ui.painter(), screen);
                let (_r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                if resp.clicked() {
                    close = true;
                }
            });

        let mut shown: Vec<&CacheItem> = d
            .items
            .iter()
            .filter(|i| c.paths.contains(&i.path))
            .collect();
        shown.sort_by(|a, b| b.bytes.cmp(&a.bytes));
        let root_bytes: u64 = shown
            .iter()
            .filter(|i| i.needs_root && !d.root_granted)
            .map(|i| i.bytes)
            .sum();
        let big = c.bytes >= HOLD_OVER;

        egui::Window::new("trash_confirm")
            .order(egui::Order::Tooltip)
            .title_bar(false).collapsible(false).resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .fixed_size(vec2(480.0, 360.0))
            .frame(Frame::none().fill(Color32::from_rgba_premultiplied(21, 21, 21, 245)).rounding(14.0).stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12))).inner_margin(24.0))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 10.0);
                let p = ui.painter().clone();

                // Title: Reclaim 1.18 GB?
                let title = format!("Reclaim {}?", fmt_bytes(c.bytes));
                ui.label(RichText::new(&title).size(20.0).color(Color32::WHITE));

                // Warn pill: Permanent · apps rebuild caches
                let pw = neutral_pill_w(&p, "Permanent · apps rebuild caches");
                let (pr, _) = ui.allocate_exact_size(vec2(pw, 22.0), Sense::hover());
                pill(&p, "trash_conf_pill", pr, pr.right(), PillKind::Warn, "Permanent · apps rebuild caches");

                ui.label(RichText::new(
                    "These are caches: apps rebuild them when needed, so the first launch afterwards \
                     can be slower. Deleted items are removed permanently, not moved to Trash.")
                    .color(grey(170)).size(12.5));

                if root_bytes > 0 {
                    ui.label(RichText::new(format!(
                        "{} needs administrator rights — you will be asked by pkexec.",
                        fmt_bytes(root_bytes)
                    )).color(Color32::from_rgb(0xEB, 0xDF, 0x92)).size(12.5));
                }

                ui.separator();

                // List top items
                for it in shown.iter().take(4) {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&it.name).monospace().color(Color32::WHITE));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(fmt_bytes(it.bytes)).monospace().color(grey(170)));
                        });
                    });
                }
                if shown.len() > 4 {
                    ui.label(RichText::new(format!("+ {} more", shown.len() - 4)).small().color(grey(140)));
                }

                if big {
                    ui.label(RichText::new("Large cleanup: hold the button for 1 second to confirm.").small().color(grey(150)));
                }

                ui.add_space(8.0);

                // Footer: Cancel · Delete permanently (error-tinted, NEVER orange)
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let btn_label = if big { "Hold to delete" } else { "Delete permanently" };
                        let red = Color32::from_rgb(0xFF, 0x6B, 0x6B);
                        let del_btn = egui::Button::new(RichText::new(btn_label).size(13.0).color(Color32::WHITE))
                            .fill(with_alpha(red, 0.40))
                            .stroke(Stroke::new(1.0, with_alpha(red, 0.80)))
                            .min_size(vec2(160.0, 34.0));
                        let r = ui.add(del_btn);

                        if big {
                            if r.is_pointer_button_down_on() {
                                let t0 = *self.hold_start.get_or_insert_with(Instant::now);
                                let f = (t0.elapsed().as_secs_f32() / HOLD_SECS).min(1.0);
                                let fill = Rect::from_min_size(r.rect.min, vec2(r.rect.width() * f, r.rect.height()));
                                ui.painter().rect_filled(fill, 4.0, with_alpha(red, 0.60));
                                ui.ctx().request_repaint();
                                if f >= 1.0 { go = true; }
                            } else {
                                self.hold_start = None;
                            }
                        } else if r.clicked() {
                            go = true;
                        }

                        ui.add_space(10.0);

                        if ui.add(egui::Button::new("Cancel").min_size(vec2(90.0, 34.0))).clicked() {
                            close = true;
                        }
                    });
                });
            });

        if go {
            self.confirm = None;
            self.hold_start = None;
            return Some(TrashEvent::Delete(c.paths));
        }
        if close {
            self.confirm = None;
            self.hold_start = None;
        }
        None
    }
}

// ═════════════════════════ sample data (try the page without wiring) ═════════════════════════

pub fn sample() -> TrashData {
    let item = |path: &str,
                name: &str,
                label: &str,
                g: Group,
                mb: f64,
                age: u32,
                glyph: &'static str,
                tone: Tone,
                root: bool,
                slow: bool,
                cmd: Option<&str>| CacheItem {
        path: path.into(),
        name: name.into(),
        label: label.into(),
        group: g,
        bytes: (mb * 1e6) as u64,
        age_days: age,
        glyph,
        tone,
        needs_root: root,
        in_use: false,
        slow_rebuild: slow,
        rebuild_cmd: cmd.map(str::to_owned),
    };
    let h = "/home/you";
    let mut details = HashMap::new();
    details.insert(
        format!("{h}/.cache/runt-nightly"),
        Details {
            files: 18_204,
            modified_days: 14,
            top: vec![
                ("toolchains/nightly".into(), 812_000_000),
                ("registry".into(), 301_000_000),
                ("tmp".into(), 96_000_000),
                ("logs".into(), 21_000_000),
            ],
        },
    );
    TrashData {
        items: vec![
            item(
                &format!("{h}/.cache/runt-nightly"),
                "runt-nightly",
                "Rust toolchain cache",
                Group::App,
                1240.0,
                14,
                "▣",
                Tone::Orange,
                false,
                true,
                None,
            ),
            item(
                &format!("{h}/.cache/rattler"),
                "rattler",
                "Conda package cache",
                Group::App,
                1240.0,
                19,
                "▣",
                Tone::Violet,
                false,
                false,
                None,
            ),
            item(
                &format!("{h}/.cache/uv"),
                "uv",
                "Python package cache",
                Group::App,
                594.52,
                19,
                "▣",
                Tone::Violet,
                false,
                false,
                Some("uv sync"),
            ),
            item(
                &format!("{h}/.cache/BraveSoftware"),
                "BraveSoftware",
                "Brave browser cache",
                Group::App,
                386.48,
                69,
                "▣",
                Tone::Blue,
                false,
                false,
                None,
            ),
            item(
                &format!("{h}/.cache/neo"),
                "neo",
                "Unknown cache",
                Group::App,
                299.81,
                59,
                "▣",
                Tone::Blue,
                false,
                false,
                None,
            ),
            item(
                &format!("{h}/.cache/codex-runtimes"),
                "codex-runtimes",
                "Unknown cache",
                Group::App,
                248.97,
                2,
                "▣",
                Tone::Orange,
                false,
                false,
                None,
            ),
            item(
                &format!("{h}/.cargo/registry/cache"),
                "cargo registry",
                "Cargo crate cache",
                Group::Dev,
                163.22,
                14,
                "‹›",
                Tone::Orange,
                false,
                true,
                Some("cargo fetch"),
            ),
            item(
                &format!("{h}/.npm/_cacache"),
                "npm cache",
                "Node npm cache",
                Group::Dev,
                118.62,
                21,
                "‹›",
                Tone::Red,
                false,
                false,
                Some("npm cache verify"),
            ),
            item(
                "/var/cache/apt/archives",
                "apt archives",
                "Debian / Ubuntu package archives",
                Group::System,
                1390.0,
                45,
                "◈",
                Tone::Blue,
                true,
                false,
                Some("apt-get update"),
            ),
        ],
        details,
        scanning: false,
        root_granted: false,
        deleting: None,
        result: None,
    }
}

pub fn label_for_cache_dir<'a>(
    name: &'a str,
) -> (&'a str, &'static str, Tone, bool, Option<&'static str>) {
    match name {
        "runt-nightly" => (
            "runt-nightly",
            "Rust toolchain cache",
            Tone::Orange,
            true,
            None,
        ),
        "rattler" => ("rattler", "Conda package cache", Tone::Violet, false, None),
        "uv" => (
            "uv",
            "Python package cache",
            Tone::Violet,
            false,
            Some("uv sync"),
        ),
        "BraveSoftware" => (
            "BraveSoftware",
            "Brave browser cache",
            Tone::Blue,
            false,
            None,
        ),
        "google-chrome" => (
            "Google Chrome",
            "Google Chrome cache",
            Tone::Blue,
            false,
            None,
        ),
        "google-chrome-headless" => (
            "Chrome Headless",
            "Chrome headless cache",
            Tone::Blue,
            false,
            None,
        ),
        "chromium" => (
            "Chromium",
            "Chromium browser cache",
            Tone::Blue,
            false,
            None,
        ),
        "mozilla" | "firefox" => (
            "Firefox",
            "Firefox browser cache",
            Tone::Orange,
            false,
            None,
        ),
        "pip" => (
            "pip",
            "Python pip cache",
            Tone::Violet,
            false,
            Some("pip cache list"),
        ),
        "neo" => ("neo", "Unknown cache", Tone::Blue, false, None),
        "codex-runtimes" => ("codex-runtimes", "Unknown cache", Tone::Orange, false, None),
        "thumbnails" | "gnome-desktop-thumbnailer" => (
            "Thumbnails",
            "Desktop thumbnail cache",
            Tone::Slate,
            false,
            None,
        ),
        "mesa_shader_cache" => ("Mesa Shaders", "GPU shader cache", Tone::Slate, false, None),
        "fontconfig" => (
            "fontconfig",
            "System font cache",
            Tone::Slate,
            false,
            Some("fc-cache -r"),
        ),
        "electron" => (
            "Electron",
            "Electron runtime cache",
            Tone::Blue,
            false,
            None,
        ),
        "flatpak" => (
            "Flatpak",
            "Flatpak app cache",
            Tone::Violet,
            false,
            Some("flatpak repair"),
        ),
        "cargo" | "cargo registry" => (
            "cargo registry",
            "Cargo crate cache",
            Tone::Orange,
            true,
            Some("cargo fetch"),
        ),
        "npm" | "npm cache" | "_cacache" => (
            "npm cache",
            "Node npm cache",
            Tone::Red,
            false,
            Some("npm cache verify"),
        ),
        "yarn" => (
            "Yarn",
            "Yarn package cache",
            Tone::Blue,
            false,
            Some("yarn cache clean"),
        ),
        "pnpm" => (
            "pnpm",
            "pnpm package store cache",
            Tone::Orange,
            false,
            Some("pnpm store prune"),
        ),
        "apt" | "apt archives" | "archives" => (
            "apt archives",
            "Debian / Ubuntu package archives",
            Tone::Blue,
            false,
            Some("apt-get update"),
        ),
        "pacman" | "pacman pkg" => (
            "pacman pkg",
            "Arch Linux package cache",
            Tone::Amber,
            false,
            Some("pacman -Sc"),
        ),
        "Trash" | "files" => (
            "Trash bin",
            "Staged files in Trash",
            Tone::Teal,
            false,
            None,
        ),
        other => (other, "Application cache", Tone::Blue, false, None),
    }
}

/// Safety net: only ever delete things inside known cache roots, and never follow a symlink.
pub fn is_safe_cache_path(path: &str) -> bool {
    use std::path::PathBuf;
    if let Ok(m) = std::fs::symlink_metadata(path) {
        if m.file_type().is_symlink() {
            return false;
        }
    }
    let p = std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path));
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return false;
    };
    let roots = [
        home.join(".cache"),
        home.join(".cargo/registry"),
        home.join(".npm"),
        home.join(".local/share/Trash"),
        PathBuf::from("/var/cache/apt/archives"),
        PathBuf::from("/var/cache/pacman/pkg"),
    ];
    roots
        .iter()
        .any(|r| p.starts_with(r) && (p != *r || r.starts_with("/var/cache")))
}

fn is_app_in_use(name: &str) -> bool {
    let proc_key = match name {
        "BraveSoftware" => "brave",
        "google-chrome" | "google-chrome-headless" => "chrome",
        "chromium" => "chromium",
        "firefox" | "mozilla" => "firefox",
        "electron" => "electron",
        _ => return false,
    };
    std::process::Command::new("pgrep")
        .arg("-x")
        .arg(proc_key)
        .output()
        .map(|o| o.status.success() && !o.stdout.is_empty())
        .unwrap_or(false)
}

pub fn build_trash_data_from_categories(categories: &[CleanupTargetCategory]) -> TrashData {
    let mut items = Vec::new();

    for cat in categories {
        let default_group = match cat.id.as_str() {
            "user-cache" => Group::App,
            "dev-cache" => Group::Dev,
            "system-cache" => Group::System,
            "user-trash" => Group::Bin,
            _ => Group::App,
        };

        for item in &cat.items {
            let path_str = item.path.to_string_lossy().to_string();
            let file_name = item
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let (disp_name, label, tone, slow_rebuild, rebuild_cmd) =
                label_for_cache_dir(&file_name);

            let group = if path_str.contains(".cargo")
                || path_str.contains(".npm")
                || path_str.contains("pip")
            {
                Group::Dev
            } else if path_str.contains("/var/cache") {
                Group::System
            } else if path_str.contains("Trash") {
                Group::Bin
            } else {
                default_group
            };

            let glyph = match group {
                Group::App => "▤",
                Group::Dev => "‹›",
                Group::System => "◈",
                Group::Bin => "♻",
            };

            let in_use = is_app_in_use(&file_name);
            let needs_root = cat.requires_sudo || path_str.starts_with("/var/cache");

            items.push(CacheItem {
                path: path_str,
                name: if disp_name == file_name && !item.name.is_empty() && item.name != file_name {
                    item.name.clone()
                } else {
                    disp_name.to_string()
                },
                label: label.to_string(),
                group,
                bytes: item.size_bytes,
                age_days: item.age_days,
                glyph,
                tone,
                needs_root,
                in_use,
                slow_rebuild,
                rebuild_cmd: rebuild_cmd.map(str::to_owned),
            });
        }
    }

    TrashData {
        items,
        details: HashMap::new(),
        scanning: false,
        root_granted: false,
        deleting: None,
        result: None,
    }
}

// ═════════════════════════ sample data (try the page without wiring) ═════════════════════════
