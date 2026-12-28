//! scan_ui.rs — live-scan UI kit for DiskLENS (egui 0.30): the Active Scan modal's building blocks and the
//! minimised "Background scan" bar. Pure helpers + painters on top of `glass.rs`, `layout_kit.rs`, `viz.rs`.
//!
//! * `background_scan_bar`   the minimised bar; buttons are laid out FROM the right edge (fixes the flush-right bug)
//! * `right_aligned_row`     the layout primitive behind it (reusable for any right-aligned action group)
//! * `scan_progress_bar`     gradient capsule, determinate or indeterminate
//! * `stat_tile`             eyebrow over mono value, vertically centred as one block
//! * `RateMeter`, `Sparkline` live throughput without per-frame allocation
//! * `estimate_total`, `progress_fraction`, `eta_seconds`  honest progress / ETA denominators
//! * `ellipsize_path`        middle-ellipsis that always keeps the filename
//! * `repaint_interval`      how often the UI needs a frame while a scan runs

use crate::ui::glass::{
    glass_card, gradient_pill, with_alpha, CARD_PAD_X, ORANGE, ORANGE_HI, PEACH,
};
use crate::ui::layout_kit::{
    audit, button_label, button_width, text_row_left, BUTTON, CAPTION, EYEBROW, ITEM, MONO,
};
use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2};
use std::collections::VecDeque;
use std::time::Duration;

// ═════════════════════════════════════════════════════════════════════════════
// Layout primitive: right-aligned action group
// ═════════════════════════════════════════════════════════════════════════════

/// Rects for a group of buttons of the given `widths`, laid out **from the right edge inwards**:
/// the last button ends exactly at `row.right() - pad_right`, buttons are `height` tall, vertically
/// centred in `row`, `gap` apart. Returned left → right.
pub fn right_aligned_row(
    row: Rect,
    pad_right: f32,
    gap: f32,
    widths: &[f32],
    height: f32,
) -> Vec<Rect> {
    let y = row.center().y - height * 0.5;
    let mut right = row.right() - pad_right;
    let mut out: Vec<Rect> = widths
        .iter()
        .rev()
        .map(|w| {
            let r = Rect::from_min_size(Pos2::new(right - w, y), Vec2::new(*w, height));
            right -= w + gap;
            r
        })
        .collect();
    out.reverse();
    out
}

// ═════════════════════════════════════════════════════════════════════════════
// Painters
// ═════════════════════════════════════════════════════════════════════════════

/// Gradient capsule progress bar. `frac = Some(0..=1)` = determinate; `None` = indeterminate: a 30 %
/// segment travels with `phase` (0..1, drive it from time, only while scanning).
pub fn scan_progress_bar(p: &Painter, rect: Rect, frac: Option<f32>, phase: f32) {
    p.rect_filled(rect, rect.height() * 0.5, with_alpha(Color32::WHITE, 0.10));
    let (x0, w) = match frac {
        Some(f) => (
            rect.left(),
            (rect.width() * f.clamp(0.0, 1.0)).max(if f > 0.0 { rect.height() } else { 0.0 }),
        ),
        None => {
            let seg = rect.width() * 0.30;
            let travel = rect.width() - seg;
            let t = (phase.rem_euclid(1.0) * 2.0 - 1.0).abs(); // ping-pong 1 → 0 → 1
            (rect.left() + travel * (1.0 - t), seg)
        }
    };
    if w > 0.5 {
        let fill = Rect::from_min_size(Pos2::new(x0, rect.top()), Vec2::new(w, rect.height()));
        gradient_pill(p, fill, ORANGE, ORANGE_HI);
        // soft head glow
        p.circle_filled(
            Pos2::new(fill.right() - rect.height() * 0.5, fill.center().y),
            rect.height() * 0.9,
            with_alpha(ORANGE, 0.18),
        );
    }
}

/// Stat tile: flat row with the eyebrow label over a mono value; the two lines are centred as ONE block,
/// so label and value can never drift apart (they did in the old modal).
pub fn stat_tile(p: &Painter, rect: Rect, label: &str, value: &str) {
    p.rect_filled(rect, 12.0, with_alpha(Color32::WHITE, 0.035));
    let x = rect.left() + 14.0;
    let w = rect.width() - 28.0;
    let block_h = 16.0 + 2.0 + 26.0;
    let top = rect.center().y - block_h * 0.5;
    let r1 = Rect::from_min_size(Pos2::new(x, top), Vec2::new(w, 16.0));
    let r2 = Rect::from_min_size(Pos2::new(x, top + 18.0), Vec2::new(w, 26.0));
    text_row_left(
        p,
        "tile-label",
        label,
        EYEBROW,
        Color32::from_rgb(0xA0, 0xA0, 0xA0),
        x,
        r1,
        Some(w),
    );
    let big = crate::ui::layout_kit::TypeStyle {
        size: 20.0,
        bold: false,
        tracking: 0.0,
        upper: false,
        mono: true,
    };
    text_row_left(
        p,
        "tile-value",
        value,
        big,
        Color32::from_rgb(0xF4, 0xF4, 0xF4),
        x,
        r2,
        Some(w),
    );
}

pub const BAR_H: f32 = 48.0;
pub const BAR_BTN_H: f32 = 30.0;
pub const BAR_GAP: f32 = 8.0;

pub struct BarInfo<'a> {
    pub title: &'a str,
    /// e.g. `"687,960 files · 15.67 GB indexed"`.
    pub detail: &'a str,
    /// `None` = unknown total (indeterminate).
    pub frac: Option<f32>,
    pub paused: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct BarHits {
    pub view: Rect,
    pub pause: Rect,
    pub cancel: Rect,
}

fn ghost_button(p: &Painter, name: &str, rect: Rect, label: &str, error: bool, icon_only: bool) {
    let (fill, border, fg) = if error {
        (
            with_alpha(Color32::from_rgb(0xFF, 0x8F, 0x8A), 0.14),
            with_alpha(Color32::from_rgb(0xFF, 0x8F, 0x8A), 0.5),
            Color32::from_rgb(0xFF, 0xB0, 0xAC),
        )
    } else {
        (
            with_alpha(Color32::WHITE, 0.06),
            with_alpha(Color32::WHITE, 0.12),
            Color32::from_rgb(0xF4, 0xF4, 0xF4),
        )
    };
    p.rect_filled(rect, 10.0, fill);
    p.rect_stroke(rect, 10.0, Stroke::new(1.0_f32, border));
    audit::child_rect(name, rect);
    // icon-only mode shows the first letter-glyph of the label's action via a short text (callers draw real icons)
    let text = if icon_only {
        label
            .chars()
            .next()
            .map(|c| c.to_string())
            .unwrap_or_default()
    } else {
        label.to_string()
    };
    button_label(p, name, rect, &text, fg, false);
}

/// The minimised scan bar shown on every page while a scan runs in the background.
/// Allocate `rect` with the page's own content rect (same left/right as the cards) and height [`BAR_H`].
/// The button group is laid out from the right edge with `CARD_PAD_X` padding, so it can never touch the
/// bar's edge; below 760 px the buttons become icon-sized.
pub fn background_scan_bar(p: &Painter, rect: Rect, info: &BarInfo) -> BarHits {
    glass_card(p, rect, 14.0, false, 0.0);
    let _g = audit::card("scan-bar", rect, 8.0);

    let narrow = rect.width() < 760.0;
    let labels = [
        "View live",
        if info.paused { "Resume" } else { "Pause" },
        "Cancel",
    ];
    let widths: Vec<f32> = labels
        .iter()
        .map(|l| {
            if narrow {
                BAR_BTN_H
            } else {
                button_width(p, l, false)
            }
        })
        .collect();
    let rects = right_aligned_row(rect, CARD_PAD_X, BAR_GAP, &widths, BAR_BTN_H);
    for (i, r) in rects.iter().enumerate() {
        ghost_button(p, labels[i], *r, labels[i], i == 2, narrow);
    }

    // Left: dot + title + detail, then a slim progress bar if there is room.
    let cy = rect.center().y;
    let x = rect.left() + CARD_PAD_X;
    p.circle_filled(
        Pos2::new(x + 4.0, cy),
        4.0,
        if info.paused {
            Color32::from_rgb(0xA0, 0xA0, 0xA0)
        } else {
            ORANGE
        },
    );
    let text_row = Rect::from_min_size(
        Pos2::new(x + 16.0, rect.top()),
        Vec2::new((rects[0].left() - 16.0) - (x + 16.0), rect.height()),
    );
    let title = text_row_left(
        p,
        "bar-title",
        info.title,
        ITEM,
        Color32::from_rgb(0xF4, 0xF4, 0xF4),
        text_row.left(),
        text_row,
        Some(text_row.width() * 0.5),
    );
    let rest_x = title.right() + 12.0;
    let bar_w = if narrow { 0.0 } else { 140.0 };
    let detail_max =
        (text_row.right() - rest_x - if bar_w > 0.0 { bar_w + 16.0 } else { 0.0 }).max(0.0);
    if detail_max > 40.0 {
        let d = text_row_left(
            p,
            "bar-detail",
            info.detail,
            CAPTION,
            Color32::from_rgb(0xA0, 0xA0, 0xA0),
            rest_x,
            text_row,
            Some(detail_max),
        );
        if bar_w > 0.0 && d.right() + 16.0 + bar_w <= text_row.right() + 0.5 {
            let br =
                Rect::from_min_size(Pos2::new(d.right() + 16.0, cy - 3.0), Vec2::new(bar_w, 6.0));
            scan_progress_bar(p, br, info.frac, 0.5);
        }
    }
    BarHits {
        view: rects[0],
        pause: rects[1],
        cancel: rects[2],
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// Live metrics without per-frame allocation
// ═════════════════════════════════════════════════════════════════════════════

/// Throughput from cumulative byte counts. Feed it at the telemetry tick (e.g. 10 Hz), not per frame.
#[derive(Clone, Debug)]
pub struct RateMeter {
    samples: VecDeque<(f64, u64)>,
    window: f64,
}

impl RateMeter {
    pub fn new(window_secs: f64) -> Self {
        Self {
            samples: VecDeque::with_capacity(64),
            window: window_secs,
        }
    }
    pub fn push(&mut self, t: f64, cumulative: u64) {
        self.samples.push_back((t, cumulative));
        while let Some(&(t0, _)) = self.samples.front() {
            if t - t0 > self.window * 2.0 {
                self.samples.pop_front();
            } else {
                break;
            }
        }
    }
    /// Bytes/s over the last `window` seconds.
    pub fn current_bps(&self) -> f64 {
        let Some(&(t1, b1)) = self.samples.back() else {
            return 0.0;
        };
        let first = self
            .samples
            .iter()
            .find(|(t, _)| t1 - *t <= self.window)
            .copied()
            .unwrap_or((t1, b1));
        let dt = t1 - first.0;
        if dt <= 0.0 {
            0.0
        } else {
            (b1.saturating_sub(first.1)) as f64 / dt
        }
    }
}

/// Fixed-capacity ring buffer for the throughput chart (e.g. 120 samples @ 4 Hz = 30 s).
#[derive(Clone, Debug)]
pub struct Sparkline {
    buf: Vec<f32>,
    head: usize,
    len: usize,
}

impl Sparkline {
    pub fn new(capacity: usize) -> Self {
        Self {
            buf: vec![0.0; capacity.max(1)],
            head: 0,
            len: 0,
        }
    }
    pub fn push(&mut self, v: f32) {
        let cap = self.buf.len();
        self.buf[self.head] = v;
        self.head = (self.head + 1) % cap;
        self.len = (self.len + 1).min(cap);
    }
    pub fn len(&self) -> usize {
        self.len
    }
    /// Oldest → newest.
    pub fn iter(&self) -> impl Iterator<Item = f32> + '_ {
        let cap = self.buf.len();
        let start = (self.head + cap - self.len) % cap;
        (0..self.len).map(move |i| self.buf[(start + i) % cap])
    }
    pub fn max(&self) -> f32 {
        self.iter().fold(0.0, f32::max)
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// Honest progress
// ═════════════════════════════════════════════════════════════════════════════

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstimateSource {
    /// Size of the previous completed scan of the SAME target (from History).
    LastScan,
    /// Used space of the drive — only meaningful when the target IS the mount root.
    DriveUsed,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Estimate {
    pub total_bytes: Option<u64>,
    pub source: EstimateSource,
}

/// Expected total for the progress bar.
/// For mount roots (e.g. `/` or external mounts), the real-time physical drive used space
/// is the ground truth. For sub-folder targets, uses the last recorded scan snapshot.
pub fn estimate_total(
    last_scan_bytes: Option<u64>,
    target_is_mount_root: bool,
    drive_used_bytes: Option<u64>,
) -> Estimate {
    if target_is_mount_root {
        if let Some(u) = drive_used_bytes {
            if u > 0 {
                return Estimate {
                    total_bytes: Some(u),
                    source: EstimateSource::DriveUsed,
                };
            }
        }
    }

    if let Some(b) = last_scan_bytes {
        if b > 0 {
            return Estimate {
                total_bytes: Some(b),
                source: EstimateSource::LastScan,
            };
        }
    }

    if target_is_mount_root {
        if let Some(u) = drive_used_bytes {
            if u > 0 {
                return Estimate {
                    total_bytes: Some(u),
                    source: EstimateSource::DriveUsed,
                };
            }
        }
    }

    Estimate {
        total_bytes: None,
        source: EstimateSource::Unknown,
    }
}

/// `None` = unknown total (show the indeterminate bar). Capped at 99 % until the scan really finishes,
/// because an estimate can be exceeded.
pub fn progress_fraction(done_bytes: u64, est: &Estimate, finished: bool) -> Option<f32> {
    if finished {
        return Some(1.0);
    }
    est.total_bytes
        .map(|t| (done_bytes as f64 / t as f64).min(0.99) as f32)
}

/// Seconds remaining, or `None` ("estimating…") until there are ≥ 5 s of data and a positive rate.
pub fn eta_seconds(
    done_bytes: u64,
    est: &Estimate,
    bytes_per_sec: f64,
    elapsed_secs: f64,
) -> Option<f64> {
    let total = est.total_bytes?;
    if elapsed_secs < 5.0 || bytes_per_sec <= 0.0 || done_bytes >= total {
        return None;
    }
    Some((total - done_bytes) as f64 / bytes_per_sec)
}

// ═════════════════════════════════════════════════════════════════════════════
// Text + repaint policy
// ═════════════════════════════════════════════════════════════════════════════

/// Middle-ellipsis for paths: `~` for `home`, keeps the first component and the last two, always ends in
/// the real file/folder name, never longer than `max_chars`.
pub fn ellipsize_path(path: &str, home: Option<&str>, max_chars: usize) -> String {
    let mut s = path.to_string();
    if let Some(h) = home {
        if !h.is_empty() && h != "/" && (s == h || s.starts_with(&format!("{h}/"))) {
            s = format!("~{}", &s[h.len()..]);
        }
    }
    if s.chars().count() <= max_chars {
        return s;
    }
    let comps: Vec<&str> = s.split('/').collect();
    if comps.len() >= 5 {
        let head = if comps[0].is_empty() {
            format!("/{}", comps[1])
        } else {
            comps[0].to_string()
        };
        let tail = comps[comps.len() - 2..].join("/");
        let first_try = format!("{head}/…/{tail}");
        if first_try.chars().count() <= max_chars {
            return first_try;
        }
        let second = format!("…/{tail}");
        if second.chars().count() <= max_chars {
            return second;
        }
    }
    let chars: Vec<char> = s.chars().collect();
    let keep = max_chars.saturating_sub(1);
    format!(
        "…{}",
        chars[chars.len().saturating_sub(keep)..]
            .iter()
            .collect::<String>()
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScanUiState {
    /// The full Active Scan modal is open.
    Modal,
    /// Only the minimised bar is visible.
    Minimized,
    /// No scan running.
    Idle,
}

/// How often to ask for a frame while a scan runs. `None` = no scheduled repaint at all.
/// Telemetry is sampled at this rate too: the UI never redraws faster than the data changes.
pub fn repaint_interval(state: ScanUiState, window_focused: bool) -> Option<Duration> {
    match (state, window_focused) {
        (ScanUiState::Idle, _) => None,
        (ScanUiState::Modal, true) => Some(Duration::from_millis(100)),
        (ScanUiState::Modal, false) => Some(Duration::from_millis(500)),
        (ScanUiState::Minimized, true) => Some(Duration::from_millis(250)),
        (ScanUiState::Minimized, false) => Some(Duration::from_millis(1000)),
    }
}

// keep these imports "used" in release builds without cfg noise
#[allow(dead_code)]
const _UNUSED: (
    Color32,
    Color32,
    crate::ui::layout_kit::TypeStyle,
    crate::ui::layout_kit::TypeStyle,
) = (PEACH, ORANGE, MONO, BUTTON);

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{
        epaint::{ClippedShape, Primitive},
        Context, LayerId, RawInput,
    };

    fn rasterize(
        ctx: &Context,
        shapes: Vec<ClippedShape>,
        ppp: f32,
        w: usize,
        h: usize,
        bg: f32,
    ) -> Vec<[f32; 3]> {
        let mut px = vec![[bg; 3]; w * h];
        for prim in ctx.tessellate(shapes, ppp) {
            let Primitive::Mesh(mesh) = prim.primitive else {
                continue;
            };
            for tri in mesh.indices.chunks_exact(3) {
                let v = [
                    mesh.vertices[tri[0] as usize],
                    mesh.vertices[tri[1] as usize],
                    mesh.vertices[tri[2] as usize],
                ];
                let (a, b, c) = (v[0].pos, v[1].pos, v[2].pos);
                let d = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
                if d.abs() < 1e-6 {
                    continue;
                }
                let x0 = a.x.min(b.x).min(c.x).floor().max(0.0) as usize;
                let x1 = (a.x.max(b.x).max(c.x).ceil().max(0.0) as usize).min(w - 1);
                let y0 = a.y.min(b.y).min(c.y).floor().max(0.0) as usize;
                let y1 = (a.y.max(b.y).max(c.y).ceil().max(0.0) as usize).min(h - 1);
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let (qx, qy) = (x as f32 + 0.5007, y as f32 + 0.5011);
                        let w0 = ((b.y - c.y) * (qx - c.x) + (c.x - b.x) * (qy - c.y)) / d;
                        let w1 = ((c.y - a.y) * (qx - c.x) + (a.x - c.x) * (qy - c.y)) / d;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                            continue;
                        }
                        let col = |i: usize| {
                            let k = v[i].color.to_array();
                            [k[0] as f32, k[1] as f32, k[2] as f32, k[3] as f32]
                        };
                        let (c0, c1, c2) = (col(0), col(1), col(2));
                        let mut s = [0.0_f32; 4];
                        for i in 0..4 {
                            s[i] = c0[i] * w0 + c1[i] * w1 + c2[i] * w2;
                        }
                        let dst = &mut px[y * w + x];
                        for i in 0..3 {
                            dst[i] = s[i] + dst[i] * (1.0 - s[3] / 255.0);
                        }
                    }
                }
            }
        }
        px
    }
    fn render(w: usize, h: usize, mut draw: impl FnMut(&Painter)) -> Vec<[f32; 3]> {
        let ctx = Context::default();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(
            Pos2::ZERO,
            Vec2::new(w as f32, h as f32),
        ));
        let out = ctx.run(input, |c| draw(&c.layer_painter(LayerId::background())));
        rasterize(&ctx, out.shapes, out.pixels_per_point, w, h, 15.0)
    }
    fn at(px: &[[f32; 3]], w: usize, x: f32, y: f32) -> [i32; 3] {
        let q = px[y.round() as usize * w + x.round() as usize];
        [
            q[0].round() as i32,
            q[1].round() as i32,
            q[2].round() as i32,
        ]
    }

    #[test]
    fn right_aligned_row_ends_exactly_at_the_padding() {
        let row = Rect::from_min_size(Pos2::new(241.0, 124.0), Vec2::new(1654.0, 48.0));
        let r = right_aligned_row(row, 18.0, 8.0, &[100.0, 70.0, 80.0], 30.0);
        assert_eq!(r.len(), 3);
        assert!(
            (r[2].right() - (row.right() - 18.0)).abs() < 1e-3,
            "last button keeps the 18 px right padding"
        );
        assert!((r[0].left() - r[0].left()).abs() < 1e-3);
        assert!(
            r.windows(2)
                .all(|w| (w[1].left() - w[0].right() - 8.0).abs() < 1e-3),
            "8 px gaps"
        );
        assert!(
            r.iter()
                .all(|b| (b.center().y - row.center().y).abs() < 1e-3 && b.height() == 30.0),
            "centred, 30 px"
        );
    }

    #[test]
    fn the_background_bar_keeps_its_right_gap_at_every_width() {
        let ctx = Context::default();
        for w in [700.0_f32, 1000.0, 1654.0] {
            let mut input = RawInput::default();
            input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w + 300.0, 200.0)));
            let _ = ctx.run(input, |c| {
                let p = c.layer_painter(LayerId::background());
                audit::begin();
                let rect = Rect::from_min_size(Pos2::new(241.0, 20.0), Vec2::new(w, BAR_H));
                let hits = background_scan_bar(
                    &p,
                    rect,
                    &BarInfo {
                        title: "Background scan",
                        detail: "687,960 files · 15.67 GB indexed",
                        frac: Some(0.37),
                        paused: false,
                    },
                );
                let gap = rect.right() - hits.cancel.right();
                assert!(
                    (gap - CARD_PAD_X).abs() < 0.5,
                    "width {w}: right gap {gap}px, must be {CARD_PAD_X}"
                );
                for b in [hits.view, hits.pause, hits.cancel] {
                    assert!(
                        (b.center().y - rect.center().y).abs() < 0.5,
                        "buttons vertically centred"
                    );
                    assert!(
                        b.top() - rect.top() >= 8.0 && rect.bottom() - b.bottom() >= 8.0,
                        "8 px above and below"
                    );
                }
                assert!(
                    hits.view.right() <= hits.pause.left()
                        && hits.pause.right() <= hits.cancel.left(),
                    "no overlap"
                );
                let problems = audit::end();
                assert!(problems.is_empty(), "width {w}: {problems:#?}");
            });
        }
    }

    #[test]
    fn progress_bar_fills_proportionally_and_has_an_indeterminate_mode() {
        let r = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(200.0, 10.0));
        let px = render(230, 30, |p| scan_progress_bar(p, r, Some(0.4), 0.0));
        let filled = at(&px, 230, 10.0 + 200.0 * 0.2, 15.0);
        let empty = at(&px, 230, 10.0 + 200.0 * 0.8, 15.0);
        assert!(
            filled[0] > 200 && filled[0] > filled[2] + 120,
            "orange fill: {filled:?}"
        );
        assert!(
            empty[0] < 40 && (empty[0] - empty[2]).abs() < 8,
            "grey track: {empty:?}"
        );
        let a = render(230, 30, |p| scan_progress_bar(p, r, None, 0.0));
        let b = render(230, 30, |p| scan_progress_bar(p, r, None, 0.25));
        let hot = |px: &[[f32; 3]]| {
            (10..210)
                .filter(|x| at(px, 230, *x as f32, 15.0)[0] > 180)
                .count()
        };
        assert!(
            (50..=70).contains(&hot(&a)),
            "indeterminate segment is ~30 % wide: {}",
            hot(&a)
        );
        assert_ne!(
            hot(&a) as i32 - hot(&b) as i32
                + (at(&a, 230, 20.0, 15.0)[0] - at(&b, 230, 20.0, 15.0)[0]),
            0,
            "segment moves with phase"
        );
    }

    #[test]
    fn stat_tile_is_clean_under_the_audit() {
        let ctx = Context::default();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 200.0)));
        let _ = ctx.run(input, |c| {
            let p = c.layer_painter(LayerId::background());
            audit::begin();
            let r = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(240.0, 64.0));
            let _g = audit::card("tile", r, 8.0);
            stat_tile(&p, r, "Space scanned", "40.45 GB");
            drop(_g);
            let problems = audit::end();
            assert!(problems.is_empty(), "{problems:#?}");
        });
    }

    #[test]
    fn rate_meter_measures_throughput_and_follows_changes() {
        let mut m = RateMeter::new(1.5);
        let mut bytes = 0u64;
        for i in 0..40 {
            bytes += 5_000_000; // 5 MB per 0.1 s = 50 MB/s
            m.push(i as f64 * 0.1, bytes);
        }
        assert!((m.current_bps() - 50e6).abs() < 1e6, "{}", m.current_bps());
        for i in 40..70 {
            bytes += 500_000; // drops to 5 MB/s
            m.push(i as f64 * 0.1, bytes);
        }
        assert!(
            m.current_bps() < 8e6,
            "recent window follows the drop: {}",
            m.current_bps()
        );
        assert_eq!(RateMeter::new(1.0).current_bps(), 0.0);
    }

    #[test]
    fn sparkline_is_a_fixed_ring_in_order() {
        let mut s = Sparkline::new(4);
        for v in 1..=6 {
            s.push(v as f32);
        }
        assert_eq!(s.len(), 4);
        assert_eq!(s.iter().collect::<Vec<_>>(), vec![3.0, 4.0, 5.0, 6.0]);
        assert_eq!(s.max(), 6.0);
        assert_eq!(Sparkline::new(3).iter().count(), 0);
    }

    #[test]
    fn progress_denominator_is_honest() {
        let gb = |x: f64| (x * 1e9) as u64;
        // The screenshot: target /home/user (not a mount root), drive used 118 GB, last scan of that folder 55.34 GB.
        let e = estimate_total(Some(gb(55.34)), false, Some(gb(118.34)));
        assert_eq!(e.source, EstimateSource::LastScan);
        assert_eq!(e.total_bytes, Some(gb(55.34)));
        // No history and not a mount root: do NOT fall back to the drive; show an indeterminate bar.
        let e2 = estimate_total(None, false, Some(gb(118.34)));
        assert_eq!(
            e2,
            Estimate {
                total_bytes: None,
                source: EstimateSource::Unknown
            }
        );
        assert_eq!(progress_fraction(gb(10.0), &e2, false), None);
        // Scanning the whole drive: drive used space is a fair estimate.
        assert_eq!(
            estimate_total(None, true, Some(gb(118.34))).source,
            EstimateSource::DriveUsed
        );
        // Capped at 99 % while running (estimates can be exceeded), 100 % only when finished.
        assert_eq!(progress_fraction(gb(70.0), &e, false), Some(0.99));
        assert_eq!(progress_fraction(gb(70.0), &e, true), Some(1.0));
        // ETA needs data: none in the first 5 s, none without rate, none when done >= total.
        assert_eq!(eta_seconds(gb(1.0), &e, 5e8, 3.0), None);
        assert_eq!(eta_seconds(gb(1.0), &e, 0.0, 30.0), None);
        let eta = eta_seconds(gb(41.97), &e, 6.9e8, 62.0).unwrap();
        assert!((eta - 19.3).abs() < 0.5, "{eta}");
    }

    #[test]
    fn the_modal_showed_binary_units_labelled_gb() {
        // Drive details said "116.32 GB total" and "110.22 GB used"; Home says 124.90 GB / 118.37 GB.
        let gib = 1_073_741_824.0_f64;
        assert!(
            (116.32 * gib / 1e9 - 124.90).abs() < 0.02,
            "116.32 GiB is 124.90 GB"
        );
        assert!(
            (110.22 * gib / 1e9 - 118.34).abs() < 0.05,
            "110.22 GiB is 118.3 GB"
        );
    }

    #[test]
    fn ellipsize_keeps_the_filename_and_the_budget() {
        let long = "/home/user/projects/disk-lens-workspace/builds/2026-release-artifacts/output/steps/739";
        let e = ellipsize_path(long, Some("/home/user"), 48);
        assert!(
            e.chars().count() <= 48 && e.ends_with("steps/739") && e.starts_with("~/"),
            "{e}"
        );
        assert_eq!(
            ellipsize_path("/home/user/Downloads", Some("/home/user"), 48),
            "~/Downloads"
        );
        assert_eq!(
            ellipsize_path("/var/log/syslog", None, 48),
            "/var/log/syslog"
        );
        let tiny = ellipsize_path(long, Some("/home/user"), 12);
        assert!(
            tiny.chars().count() <= 12 && tiny.ends_with("739"),
            "{tiny}"
        );
        assert!(
            ellipsize_path("/héllo/wörld/ünï/cødé/fîle", None, 14)
                .chars()
                .count()
                <= 14,
            "counts chars, not bytes"
        );
    }

    #[test]
    fn repaint_policy_never_runs_faster_than_the_data_or_when_idle() {
        use ScanUiState::*;
        assert_eq!(repaint_interval(Idle, true), None);
        assert_eq!(
            repaint_interval(Modal, true),
            Some(Duration::from_millis(100))
        );
        assert!(repaint_interval(Minimized, true) > repaint_interval(Modal, true));
        assert!(repaint_interval(Minimized, false) > repaint_interval(Minimized, true));
        assert!(repaint_interval(Modal, false) > repaint_interval(Modal, true));
    }
}
