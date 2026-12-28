//! health_logs.rs — helpers for the Drive Health and Logs pages (egui 0.30). Pure logic + two painters,
//! built on `glass.rs`, `layout_kit.rs`, `viz.rs`.
//!
//! Drive Health: `classify_drive` (SD cards are not "rotational spindles"), `trim_message`, `assess`
//!               (never "PASSED" for estimated data), `temps_agree` (one temperature, everywhere), `drive_icon`.
//! Logs:         `LogBuffer` (bounded, drop-oldest), `LogFilter`, `visible_range` (row virtualisation),
//!               `is_at_bottom` (auto-follow), `log_row` (full-width row painter).

use crate::ui::glass::with_alpha;
use crate::ui::layout_kit::{audit, text_row_left, CAPTION, MONO};
use crate::ui::viz::{columns, Col};
use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke};
use std::collections::VecDeque;
use std::ops::Range;

// ═════════════════════════════════════════════════════════════════════════════
// Drive Health
// ═════════════════════════════════════════════════════════════════════════════

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DriveKind {
    Hdd,
    Ssd,
    Nvme,
    /// SD / MMC / memory-stick / USB flash.
    Flash,
    Unknown,
}

impl DriveKind {
    pub fn label(self) -> &'static str {
        match self {
            DriveKind::Ssd => "SATA SSD",
            DriveKind::Nvme => "NVMe PCIe SSD",
            DriveKind::Hdd => "SATA HDD",
            DriveKind::Flash => "Flash / SD Card",
            DriveKind::Unknown => "Unknown Drive",
        }
    }
}

pub struct DriveFacts<'a> {
    /// Kernel name: `sda`, `nvme0n1`, `mmcblk0`.
    pub name: &'a str,
    /// `/sys/block/<dev>/queue/rotational`.
    pub rotational: Option<bool>,
    /// `/sys/block/<dev>/removable`.
    pub removable: Option<bool>,
    pub model: &'a str,
}

/// Decides the drive kind. Many USB card readers report `rotational = 1`, so that flag alone is not
/// trusted: name, model and the removable flag win. (The current page called an SD card
/// "Rotational mechanical spindle".)
pub fn classify_drive(f: &DriveFacts) -> DriveKind {
    let model = f.model.to_ascii_lowercase();
    if f.name.starts_with("nvme") {
        return DriveKind::Nvme;
    }
    let flash_hint = ["sd/mmc", "sdhc", "microsd", "card reader", "ms pro", "memory stick", "usb flash", "cf card"]
        .iter()
        .any(|h| model.contains(h));
    if f.name.starts_with("mmcblk") || flash_hint || f.removable == Some(true) {
        return DriveKind::Flash;
    }
    match f.rotational {
        Some(true) => DriveKind::Hdd,
        Some(false) => DriveKind::Ssd,
        None => DriveKind::Unknown,
    }
}

pub struct TrimInfo {
    pub applicable: bool,
    pub text: String,
}

/// Maintenance-card copy that matches the device kind.
pub fn trim_message(kind: DriveKind, fs: &str) -> TrimInfo {
    match kind {
        DriveKind::Hdd => TrimInfo { applicable: false, text: "TRIM does not apply to rotational hard disks.".into() },
        DriveKind::Unknown => TrimInfo { applicable: false, text: "The drive type could not be determined, so TRIM is not offered.".into() },
        _ => TrimInfo {
            applicable: true,
            text: format!("Flash storage can discard unused blocks (TRIM). Support depends on the device and the {fs} filesystem; DiskLENS asks the kernel and reports the result. Administrator rights are requested each time."),
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SmartSource {
    /// Read from the drive's S.M.A.R.T. / NVMe log.
    Real,
    /// Computed by DiskLENS (heuristics from wear, temperature, errors).
    Derived,
    Unavailable,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Ok,
    Warn,
    Error,
    Neutral,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Assessment {
    pub label: &'static str,
    pub tone: Tone,
}

/// The header verdict. "PASSED" is only ever shown for a REAL S.M.A.R.T. pass; estimated data is labelled
/// as an estimate, so nobody is told an SD card "passed" a test that was never run.
pub fn assess(source: SmartSource, passed: Option<bool>) -> Assessment {
    match (source, passed) {
        (SmartSource::Real, Some(true)) => Assessment { label: "PASSED", tone: Tone::Ok },
        (SmartSource::Real, Some(false)) => Assessment { label: "FAILING", tone: Tone::Error },
        (SmartSource::Real, None) => Assessment { label: "NO VERDICT", tone: Tone::Neutral },
        (SmartSource::Derived, _) => Assessment { label: "ESTIMATED", tone: Tone::Neutral },
        (SmartSource::Unavailable, _) => Assessment { label: "NO S.M.A.R.T. DATA", tone: Tone::Neutral },
    }
}

/// `98%` for real data, `98% est.` for derived, `n/a` otherwise.
pub fn health_text(source: SmartSource, pct: Option<u8>) -> String {
    match (source, pct) {
        (SmartSource::Real, Some(p)) => format!("{p}%"),
        (SmartSource::Derived, Some(p)) => format!("{p}% est."),
        _ => "n/a".into(),
    }
}

/// The same temperature appears in several places (bay card, metric card, attribute #194): they must agree.
pub fn temps_agree(a_c: f32, b_c: f32, tolerance_c: f32) -> bool {
    (a_c - b_c).abs() <= tolerance_c
}

/// Vector drive glyph inside `rect` (22–30 px): SSD, NVMe, SD card, HDD.
pub fn drive_icon(p: &Painter, rect: Rect, kind: DriveKind, color: Color32) {
    let r = rect.shrink(rect.width() * 0.14);
    let s = Stroke::new(1.6_f32, color);
    let pts = |v: &[(f32, f32)]| -> Vec<Pos2> { v.iter().map(|(x, y)| Pos2::new(r.left() + x * r.width(), r.top() + y * r.height())).collect() };
    match kind {
        DriveKind::Flash => {
            p.add(Shape::line(pts(&[(0.28, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.28), (0.28, 0.0)]), s));
            for x in [0.38, 0.55, 0.72] {
                p.line_segment([Pos2::new(r.left() + x * r.width(), r.top() + 0.12 * r.height()), Pos2::new(r.left() + x * r.width(), r.top() + 0.34 * r.height())], s);
            }
        }
        DriveKind::Nvme => {
            p.add(Shape::line(pts(&[(0.0, 0.2), (1.0, 0.2), (1.0, 0.8), (0.0, 0.8), (0.0, 0.58), (0.12, 0.5), (0.0, 0.42), (0.0, 0.2)]), s));
            let bar = pts(&[(0.4, 0.42), (0.78, 0.42)]);
            p.line_segment([bar[0], bar[1]], s);
        }
        DriveKind::Hdd => {
            p.add(Shape::line(pts(&[(0.0, 0.1), (1.0, 0.1), (1.0, 0.9), (0.0, 0.9), (0.0, 0.1)]), s));
            let c = Pos2::new(r.center().x, r.top() + 0.5 * r.height());
            crate::ui::viz::ring_stroke(p, c, r.width() * 0.22, s.width, s.color);
            p.circle_filled(c, 1.5, color);
        }
        DriveKind::Ssd | DriveKind::Unknown => {
            p.add(Shape::line(pts(&[(0.0, 0.1), (1.0, 0.1), (1.0, 0.8), (0.0, 0.8), (0.0, 0.1)]), s));
            for x in [0.25, 0.5, 0.75] {
                p.line_segment([Pos2::new(r.left() + x * r.width(), r.top() + 0.8 * r.height()), Pos2::new(r.left() + x * r.width(), r.top() + 1.0 * r.height())], s);
            }
        }
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// Logs
// ═════════════════════════════════════════════════════════════════════════════

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn label(self) -> &'static str {
        match self {
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        }
    }
    fn index(self) -> usize {
        self as usize
    }
    /// Text colour: muted / accent / amber / red-tint (single accent; semantic colours only for severity).
    pub fn color(self) -> Color32 {
        match self {
            LogLevel::Debug => Color32::from_rgb(0xA0, 0xA0, 0xA0),
            LogLevel::Info => Color32::from_rgb(0xFF, 0x9A, 0x5C),
            LogLevel::Warn => Color32::from_rgb(0xFF, 0xC6, 0x6B),
            LogLevel::Error => Color32::from_rgb(0xFF, 0x8F, 0x8A),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    /// Already formatted at insert time (`HH:MM:SS`), never per frame.
    pub time: String,
    pub level: LogLevel,
    pub source: String,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct LogFilter {
    pub levels: [bool; 4],
    /// Case-insensitive substring over source + message. Keep it lower-cased.
    pub query: String,
}

impl Default for LogFilter {
    fn default() -> Self {
        Self { levels: [true; 4], query: String::new() }
    }
}

impl LogFilter {
    pub fn set_query(&mut self, q: &str) {
        self.query = q.trim().to_lowercase();
    }
    pub fn matches(&self, e: &LogEntry) -> bool {
        self.levels[e.level.index()]
            && (self.query.is_empty() || e.message.to_lowercase().contains(&self.query) || e.source.to_lowercase().contains(&self.query))
    }
}

/// Bounded log store: oldest entries are dropped at capacity, so a long session cannot grow without bound.
pub struct LogBuffer {
    entries: VecDeque<LogEntry>,
    cap: usize,
    dropped: u64,
}

impl LogBuffer {
    pub fn new(cap: usize) -> Self {
        Self { entries: VecDeque::with_capacity(cap.min(1024)), cap: cap.max(1), dropped: 0 }
    }
    pub fn push(&mut self, e: LogEntry) {
        if self.entries.len() == self.cap {
            self.entries.pop_front();
            self.dropped += 1;
        }
        self.entries.push_back(e);
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn dropped(&self) -> u64 {
        self.dropped
    }
    pub fn get(&self, i: usize) -> Option<&LogEntry> {
        self.entries.get(i)
    }
    pub fn counts(&self) -> [usize; 4] {
        let mut c = [0; 4];
        for e in &self.entries {
            c[e.level.index()] += 1;
        }
        c
    }
    /// Indices of entries passing the filter (compute when the filter or the buffer changes, not per frame).
    pub fn matching(&self, f: &LogFilter) -> Vec<usize> {
        self.entries.iter().enumerate().filter(|(_, e)| f.matches(e)).map(|(i, _)| i).collect()
    }
}

/// Rows to draw for a scroll position (`overscan` extra rows each side). Draw only these.
pub fn visible_range(scroll_y: f32, viewport_h: f32, row_h: f32, total: usize, overscan: usize) -> Range<usize> {
    if total == 0 || row_h <= 0.0 {
        return 0..0;
    }
    let first = (scroll_y / row_h).floor().max(0.0) as usize;
    let last = ((scroll_y + viewport_h) / row_h).ceil() as usize;
    first.saturating_sub(overscan).min(total)..(last + overscan).min(total)
}

/// Auto-follow: stay glued to the newest entry only while the user is at (or near) the bottom.
pub fn is_at_bottom(offset_y: f32, max_offset_y: f32, tolerance: f32) -> bool {
    offset_y >= max_offset_y - tolerance
}

pub const LOG_ROW_H: f32 = 32.0;

/// One full-width log row: `time | LEVEL | [source] | message`, text vertically centred, zebra on odd rows.
/// Same column split every row, so everything lines up; the message truncates only on real overflow.
pub fn log_row(p: &Painter, row: Rect, e: &LogEntry, zebra: bool) {
    if zebra {
        p.rect_filled(row, 10.0, with_alpha(Color32::WHITE, 0.03));
    }
    let cols = columns(row, &[Col::Fixed(74.0), Col::Fixed(56.0), Col::Fixed(88.0), Col::Flex(1.0)], 12.0, 12.0);
    let muted = Color32::from_rgb(0xA0, 0xA0, 0xA0);
    text_row_left(p, "log-time", &e.time, MONO, muted, cols[0].left(), row, Some(cols[0].width()));
    let lvl = crate::ui::layout_kit::TypeStyle { size: 11.0, bold: true, tracking: 0.4, upper: false, mono: true };
    text_row_left(p, "log-level", e.level.label(), lvl, e.level.color(), cols[1].left(), row, Some(cols[1].width()));
    text_row_left(p, "log-source", &format!("[{}]", e.source), MONO, muted, cols[2].left(), row, Some(cols[2].width()));
    text_row_left(p, "log-message", &e.message, CAPTION_BODY, Color32::from_rgb(0xF4, 0xF4, 0xF4), cols[3].left(), row, Some(cols[3].width()));
    audit::child_rect("log-row", row);
}

const CAPTION_BODY: crate::ui::layout_kit::TypeStyle = crate::ui::layout_kit::TypeStyle { size: 13.0, bold: false, tracking: 0.0, upper: false, mono: false };
#[allow(dead_code)]
const _USE: crate::ui::layout_kit::TypeStyle = CAPTION;

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{epaint::Primitive, Context, LayerId, RawInput, Vec2};

    fn e(level: LogLevel, src: &str, msg: &str) -> LogEntry {
        LogEntry { time: "14:22:01".into(), level, source: src.into(), message: msg.into() }
    }

    #[test]
    fn an_sd_card_behind_a_reader_is_flash_not_a_spindle() {
        // /dev/sdd as shown on the page: model "SD/MMC/MS PRO", reader reports rotational=1.
        let sdd = DriveFacts { name: "sdd", rotational: Some(true), removable: Some(true), model: "SD/MMC/MS PRO" };
        assert_eq!(classify_drive(&sdd), DriveKind::Flash);
        let sdb = DriveFacts { name: "sdb", rotational: Some(false), removable: Some(false), model: "EVM25/128GB" };
        assert_eq!(classify_drive(&sdb), DriveKind::Ssd);
        let hdd = DriveFacts { name: "sdx", rotational: Some(true), removable: Some(false), model: "ST1000DM010" };
        assert_eq!(classify_drive(&hdd), DriveKind::Hdd);
        assert_eq!(classify_drive(&DriveFacts { name: "nvme0n1", rotational: Some(false), removable: Some(false), model: "WD" }), DriveKind::Nvme);
        assert_eq!(classify_drive(&DriveFacts { name: "mmcblk0", rotational: None, removable: None, model: "" }), DriveKind::Flash);
        assert_eq!(classify_drive(&DriveFacts { name: "sdz", rotational: None, removable: None, model: "?" }), DriveKind::Unknown);
    }

    #[test]
    fn trim_copy_matches_the_device() {
        let flash = trim_message(DriveKind::Flash, "exfat");
        assert!(flash.applicable && !flash.text.to_lowercase().contains("mechanical") && flash.text.contains("exfat"));
        let hdd = trim_message(DriveKind::Hdd, "ext4");
        assert!(!hdd.applicable);
        assert!(!trim_message(DriveKind::Unknown, "").applicable);
    }

    #[test]
    fn estimated_health_is_never_reported_as_passed() {
        assert_eq!(assess(SmartSource::Derived, Some(true)), Assessment { label: "ESTIMATED", tone: Tone::Neutral });
        assert_eq!(assess(SmartSource::Unavailable, None).label, "NO S.M.A.R.T. DATA");
        assert_eq!(assess(SmartSource::Real, Some(true)), Assessment { label: "PASSED", tone: Tone::Ok });
        assert_eq!(assess(SmartSource::Real, Some(false)).tone, Tone::Error);
        assert_eq!(health_text(SmartSource::Derived, Some(98)), "98% est.");
        assert_eq!(health_text(SmartSource::Real, Some(98)), "98%");
        assert_eq!(health_text(SmartSource::Unavailable, Some(98)), "n/a");
    }

    #[test]
    fn the_temperature_shown_in_two_places_must_agree() {
        // Metric card says 43 °C; attribute #194 raw value says 36 °C.
        assert!(!temps_agree(43.0, 36.0, 2.0));
        assert!(temps_agree(43.0, 42.0, 2.0));
    }

    #[test]
    fn drive_icons_stay_inside_their_box() {
        let ctx = Context::default();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 100.0)));
        let rect = Rect::from_min_size(Pos2::new(40.0, 30.0), Vec2::splat(28.0));
        for kind in [DriveKind::Ssd, DriveKind::Nvme, DriveKind::Flash, DriveKind::Hdd, DriveKind::Unknown] {
            let out = ctx.run(input.clone(), |c| drive_icon(&c.layer_painter(LayerId::background()), rect, kind, Color32::WHITE));
            let mut n = 0;
            for prim in ctx.tessellate(out.shapes, out.pixels_per_point) {
                if let Primitive::Mesh(m) = prim.primitive {
                    for v in &m.vertices {
                        n += 1;
                        assert!(rect.expand(2.0).contains(v.pos), "{kind:?} vertex {:?} escapes {:?}", v.pos, rect);
                    }
                }
            }
            assert!(n > 8, "{kind:?} draws something");
        }
    }

    #[test]
    fn log_buffer_is_bounded_and_counts_levels() {
        let mut b = LogBuffer::new(3);
        for i in 0..5 {
            b.push(e(if i % 2 == 0 { LogLevel::Info } else { LogLevel::Debug }, "engine", &format!("m{i}")));
        }
        assert_eq!((b.len(), b.dropped()), (3, 2));
        assert_eq!(b.get(0).unwrap().message, "m2", "oldest dropped first");
        assert_eq!(b.counts(), [1, 2, 0, 0]);
    }

    #[test]
    fn log_filter_by_level_and_text() {
        let mut b = LogBuffer::new(10);
        b.push(e(LogLevel::Info, "engine", "DiskLENS engine initialized on Linux x86_64"));
        b.push(e(LogLevel::Debug, "engine", "Enumerated kernel mounts via /proc/mounts"));
        b.push(e(LogLevel::Warn, "udev", "Device /dev/sdd reported rotational=1"));
        let mut f = LogFilter::default();
        assert_eq!(b.matching(&f), vec![0, 1, 2]);
        f.levels[LogLevel::Debug as usize] = false;
        assert_eq!(b.matching(&f), vec![0, 2]);
        f.set_query("  UDEV ");
        assert_eq!(b.matching(&f), vec![2], "case-insensitive over source and message");
        f.set_query("mounts");
        f.levels[LogLevel::Debug as usize] = true;
        assert_eq!(b.matching(&f), vec![1]);
    }

    #[test]
    fn only_visible_rows_are_drawn() {
        assert_eq!(visible_range(0.0, 320.0, 32.0, 100_000, 2), 0..12);
        assert_eq!(visible_range(3200.0, 320.0, 32.0, 100_000, 2), 98..112);
        assert_eq!(visible_range(0.0, 320.0, 32.0, 4, 2), 0..4, "short lists are clamped");
        assert_eq!(visible_range(0.0, 320.0, 32.0, 0, 2), 0..0);
        assert!(is_at_bottom(995.0, 1000.0, 8.0) && !is_at_bottom(500.0, 1000.0, 8.0));
    }

    #[test]
    fn log_rows_align_and_pass_the_layout_audit() {
        let ctx = Context::default();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1700.0, 300.0)));
        let _ = ctx.run(input, |c| {
            let p = c.layer_painter(LayerId::background());
            audit::begin();
            let card = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(1600.0, 200.0));
            let g = audit::card("stream", card, 4.0);
            for (i, (lvl, msg)) in [(LogLevel::Info, "DiskLENS engine initialized on Linux x86_64"), (LogLevel::Debug, "Enumerated kernel mounts via /proc/mounts"), (LogLevel::Error, "A very long message that must truncate with an ellipsis only when it really overflows the available width of the row")].iter().enumerate() {
                let row = Rect::from_min_size(Pos2::new(20.0, 20.0 + i as f32 * LOG_ROW_H), Vec2::new(if i == 2 { 520.0 } else { 1500.0 }, LOG_ROW_H));
                log_row(&p, row, &e(*lvl, "engine", msg), i % 2 == 1);
            }
            drop(g);
            let problems = audit::end();
            assert!(problems.is_empty(), "{problems:#?}");
        });
    }
}
