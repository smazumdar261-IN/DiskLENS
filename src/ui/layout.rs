//! layout.rs: spacing tokens measured from Drive Health specifications, plus layout helpers.
//!
//! Spacing measured at 1920x1080: content starts 14 px right of the sidebar and about 12 px below the toolbar;
//! cards in one row are 8 px apart; blocks stack with 10 px (related) or 20 px (new section).

use eframe::egui::{self, pos2, vec2, Color32, FontId, Painter, Rect, Sense, Ui};

/// White with alpha `a` (0..255), identical on every egui version.
/// `Color32::from_white_alpha` changed in egui 0.31 (it now gives ~8x brighter faint overlays), so use this instead.
pub fn grey(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(a, a, a, a)
}

pub const PAGE_X: f32 = 14.0; // left and right page margin
pub const PAGE_TOP: f32 = 12.0;
pub const PAGE_BOTTOM: f32 = 16.0;
pub const GRID_GAP: f32 = 8.0; // between cards in the same row (and between wrapped rows)
pub const STACK_GAP: f32 = 10.0; // between related blocks
pub const SECTION_GAP: f32 = 20.0; // between sections
pub const CARD_PAD: f32 = 14.0; // inner padding of a card
/// Below this the page keeps its width and the window clips it, instead of squeezing widgets into each other.
pub const MIN_PAGE_W: f32 = 560.0;

/// Wrap a page's content in the standard margin. Call it INSIDE the page's ScrollArea.
/// Enforces the global layout standard ~24px right margin matching Volumes, Home, History & Trash.
pub fn page<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let scrollbar_margin = ui.spacing().scroll.bar_width + 17.0_f32;
    let content_w = (ui.available_width() - scrollbar_margin).max(MIN_PAGE_W);
    ui.add_space(PAGE_TOP);
    let r = ui
        .vertical(|ui| {
            ui.set_width(content_w);
            ui.set_max_width(content_w);
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            add(ui)
        })
        .inner;
    ui.add_space(PAGE_BOTTOM);
    r
}

/// Reserve a full-width block of height `h` and return its rect.
pub fn alloc(ui: &mut Ui, h: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover())
        .0
}

/// How many equal columns fit (each at least `min_w` wide) and how wide each one is.
pub fn cols(w: f32, min_w: f32, max_cols: usize, gap: f32) -> (usize, f32) {
    let n = (((w + gap) / (min_w + gap)).floor() as usize).clamp(1, max_cols.max(1));
    (n, (w - gap * (n as f32 - 1.0)) / n as f32)
}

/// Cell `(col, row)` of a grid that starts at `area.min`, with cells `cw` x `ch` and `gap` between them.
pub fn cell(area: Rect, col: usize, row: usize, cw: f32, ch: f32, gap: f32) -> Rect {
    Rect::from_min_size(
        pos2(
            area.left() + col as f32 * (cw + gap),
            area.top() + row as f32 * (ch + gap),
        ),
        vec2(cw, ch),
    )
}

/// Height of `rows` rows of height `ch` separated by `gap`.
pub fn grid_h(rows: usize, ch: f32, gap: f32) -> f32 {
    if rows == 0 {
        0.0
    } else {
        rows as f32 * ch + (rows as f32 - 1.0) * gap
    }
}

/// Shorten `s` with "…" so it is at most `max_w` wide. Returns "" if nothing fits.
pub fn fit(p: &Painter, s: &str, font: FontId, max_w: f32) -> String {
    let w = |t: &str| {
        p.layout_no_wrap(t.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    if w(s) <= max_w {
        return s.to_owned();
    }
    let chars: Vec<char> = s.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let t: String = chars[..mid].iter().collect::<String>() + "…";
        if w(&t) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        String::new()
    } else {
        chars[..lo].iter().collect::<String>() + "…"
    }
}

/// Width of `s` in `font`.
pub fn text_w(p: &Painter, s: &str, font: FontId) -> f32 {
    p.layout_no_wrap(s.to_owned(), font, Color32::WHITE)
        .size()
        .x
}

/// Avoid a lonely last card: 4 cards in 3 columns become 2 + 2, 6 cards in 4 columns become 3 + 3.
pub fn balance(len: usize, n: usize) -> usize {
    if len <= 1 || n <= 2 || len > 6 || len % n == 0 {
        return n;
    }
    (2..=n).rev().find(|k| len % k == 0).unwrap_or(n)
}

/// Like `ui.put(rect, widget)` but it never moves the parent's layout cursor.
/// (`ui.put` and `ui.allocate_new_ui` inside a card pull the cursor back up, so the NEXT card
/// starts too early and overlaps this one. Use this for every widget placed at an absolute rect.)
pub fn put_at(ui: &mut Ui, r: Rect, enabled: bool, w: impl egui::Widget) -> egui::Response {
    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(
        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
    ));
    c.add_enabled(enabled, w)
}

/// Like `page`, but the content column is at most `max_w` wide and centred (for reading-style pages such as About).
pub fn page_max<R>(ui: &mut Ui, max_w: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    page(ui, |ui| {
        let avail = ui.available_width();
        let w = avail.min(max_w);
        let side = ((avail - w) / 2.0).max(0.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.add_space(side);
            ui.vertical(|ui| {
                ui.set_width(w);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                add(ui)
            })
            .inner
        })
        .inner
    })
}
