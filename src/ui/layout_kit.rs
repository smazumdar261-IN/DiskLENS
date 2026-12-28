//! Typography, centring, icon and layout-audit helpers for the About page (egui 0.30).
//! Sits next to `glass.rs`. Every text/icon on the page is placed through these helpers so
//! that (a) single-line text is vertically centred in its row/pill/button by measured galley
//! height, (b) nothing can silently overflow a card, and (c) a debug audit can PROVE it.

use crate::ui::glass::{with_alpha, GAP, ORANGE, PEACH};
use eframe::egui::{
    self,
    text::{LayoutJob, TextFormat},
    Color32, Context, FontData, FontFamily, FontId, Galley, Painter, Pos2, Rect, Stroke, Vec2,
};
use std::sync::Arc;

// ── Type scale (the ONLY text styles allowed on the page) ────────────────────
#[derive(Clone, Copy)]
pub struct TypeStyle {
    pub size: f32,
    pub bold: bool,
    pub tracking: f32,
    pub upper: bool,
    pub mono: bool,
}
const fn ts(size: f32, bold: bool, tracking: f32, upper: bool, mono: bool) -> TypeStyle {
    TypeStyle {
        size,
        bold,
        tracking,
        upper,
        mono,
    }
}
/// Tiny uppercase label above a card title ("MAINTAINER", "YOU CAN"). Same in EVERY card.
pub const EYEBROW: TypeStyle = ts(11.0, true, 0.9, true, false);
/// Hero product name.
pub const HERO_TITLE: TypeStyle = ts(28.0, true, 0.0, false, false);
/// Card / section header — must read as a header: larger AND heavier than body.
pub const TITLE: TypeStyle = ts(16.0, true, 0.0, false, false);
/// Row label / list item title.
pub const ITEM: TypeStyle = ts(14.0, true, 0.0, false, false);
pub const BODY: TypeStyle = ts(13.0, false, 0.0, false, false);
pub const CAPTION: TypeStyle = ts(12.0, false, 0.0, false, false);
pub const MONO: TypeStyle = ts(12.0, false, 0.0, false, true);
/// Big stat numbers ("0", "None", "473") — all three identical.
pub const NUMBER: TypeStyle = ts(30.0, true, 0.0, false, false);
pub const PILL: TypeStyle = ts(11.5, true, 0.0, false, false);
pub const BUTTON: TypeStyle = ts(13.0, true, 0.0, false, false);

/// Longest allowed body line (px). Paragraphs wrap here instead of stretching across the card.
pub const MAX_LINE_W: f32 = 720.0;
pub const PILL_H: f32 = 22.0;
pub const BUTTON_H: f32 = 34.0;
pub const BADGE_R: f32 = 11.0;

// ── Semibold font (egui's `strong()` only changes colour; it does NOT embolden) ──
pub fn semibold_family() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// Adds a SEMIBOLD weight of the app's existing UI font to `fonts` (ship the matching
/// .ttf/.otf from the same family, e.g. Noto Sans SemiBold, OFL). Call it where the app
/// already builds its `FontDefinitions`, BEFORE `ctx.set_fonts(fonts)`:
///
/// ```ignore
/// let mut fonts = egui::FontDefinitions::default();
/// /* ...existing custom fonts... */
/// layout_kit::add_semibold(&mut fonts, include_bytes!("../../assets/fonts/NotoSans-SemiBold.ttf"));
/// cc.egui_ctx.set_fonts(fonts);
/// ```
/// Existing fonts stay as glyph fallbacks (so ↗ ✓ etc. still resolve). Until this is called,
/// bold styles fall back to a 0.5 px overdraw so nothing panics.
pub fn add_semibold(fonts: &mut egui::FontDefinitions, ttf: &'static [u8]) {
    fonts
        .font_data
        .insert("semibold".to_owned(), Arc::new(FontData::from_static(ttf)));
    let mut stack = vec!["semibold".to_owned()];
    if let Some(base) = fonts.families.get(&FontFamily::Proportional) {
        stack.extend(base.iter().cloned());
    }
    fonts.families.insert(semibold_family(), stack);
}

fn has_semibold(ctx: &Context) -> bool {
    ctx.fonts(|f| f.families().contains(&semibold_family()))
}

/// Lays out `text` in `st`. `max_w = Some(w)` makes it single-line and truncates with "…".
pub fn layout(
    p: &Painter,
    text: &str,
    st: TypeStyle,
    color: Color32,
    max_w: Option<f32>,
) -> Arc<Galley> {
    let family = if st.mono {
        FontFamily::Monospace
    } else if st.bold && has_semibold(p.ctx()) {
        semibold_family()
    } else {
        FontFamily::Proportional
    };
    let s = if st.upper {
        text.to_uppercase()
    } else {
        text.to_owned()
    };
    let mut job = LayoutJob::single_section(
        s,
        TextFormat {
            font_id: FontId::new(st.size, family),
            color,
            extra_letter_spacing: st.tracking,
            ..Default::default()
        },
    );
    if let Some(w) = max_w {
        job.wrap.max_width = w.max(8.0);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
    }
    p.layout_job(job)
}

fn snap(p: &Painter, v: Pos2) -> Pos2 {
    let k = p.ctx().pixels_per_point();
    Pos2::new((v.x * k).round() / k, (v.y * k).round() / k)
}

/// Paints a galley; when a bold style was requested but no semibold font is installed it
/// fakes weight by overdrawing 0.5 px to the right (fallback only).
fn paint(p: &Painter, pos: Pos2, g: Arc<Galley>, color: Color32, st: TypeStyle) -> Rect {
    let pos = snap(p, pos);
    let rect = Rect::from_min_size(pos, g.size());
    if st.bold && !st.mono && !has_semibold(p.ctx()) {
        p.galley(pos + Vec2::new(0.5, 0.0), g.clone(), color);
    }
    p.galley(pos, g, color);
    rect
}

// ── Placement: centred by MEASURED height, snapped to whole pixels ───────────
/// Single line, left edge at `x_left`, **vertically centred in `row`**.
pub fn text_row_left(
    p: &Painter,
    name: &str,
    text: &str,
    st: TypeStyle,
    color: Color32,
    x_left: f32,
    row: Rect,
    max_w: Option<f32>,
) -> Rect {
    let g = layout(p, text, st, color, max_w);
    let pos = Pos2::new(x_left, row.center().y - g.size().y * 0.5);
    let r = paint(p, pos, g, color, st);
    audit::text(name, r, Some((row, false)), false);
    r
}

/// Single line, right edge at `x_right`, vertically centred in `row`.
pub fn text_row_right(
    p: &Painter,
    name: &str,
    text: &str,
    st: TypeStyle,
    color: Color32,
    x_right: f32,
    row: Rect,
) -> Rect {
    let g = layout(p, text, st, color, None);
    let pos = Pos2::new(x_right - g.size().x, row.center().y - g.size().y * 0.5);
    let r = paint(p, pos, g, color, st);
    audit::text(name, r, Some((row, false)), false);
    r
}

/// Single line centred on BOTH axes in `slot` (pills, buttons, tabs). Truncates to the slot.
pub fn text_centered(
    p: &Painter,
    name: &str,
    text: &str,
    st: TypeStyle,
    color: Color32,
    slot: Rect,
) -> Rect {
    let g = layout(p, text, st, color, Some(slot.width() - 8.0));
    let pos = slot.center() - g.size() * 0.5;
    let r = paint(p, pos, g, color, st);
    audit::text(name, r, Some((slot, true)), false);
    r
}

/// Wrapped paragraph anchored top-left; width is capped at [`MAX_LINE_W`]. Returns its rect
/// (use `.bottom()` to stack the next element: never hard-code the next y).
pub fn text_block(
    p: &Painter,
    name: &str,
    text: &str,
    st: TypeStyle,
    color: Color32,
    pos: Pos2,
    max_w: f32,
) -> Rect {
    let w = max_w.min(MAX_LINE_W);
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: FontId::new(
                st.size,
                if st.mono {
                    FontFamily::Monospace
                } else {
                    FontFamily::Proportional
                },
            ),
            color,
            ..Default::default()
        },
    );
    job.wrap.max_width = w;
    let g = p.layout_job(job);
    let r = paint(p, pos, g, color, st);
    audit::text(name, r, None, true);
    r
}

// ── Pills & buttons ──────────────────────────────────────────────────────────
#[derive(Clone, Copy)]
pub enum PillKind {
    Ok,
    Err,
    Warn,
    Orange,
    Neutral,
}
fn pill_colors(k: PillKind) -> (Color32, Color32, Color32) {
    match k {
        PillKind::Ok => (
            Color32::from_rgb(0x23, 0x48, 0x29),
            Color32::from_rgb(0x3C, 0x7A, 0x48),
            Color32::from_rgb(0x9B, 0xEA, 0xAE),
        ),
        PillKind::Err => (
            Color32::from_rgb(0x4C, 0x2A, 0x2A),
            Color32::from_rgb(0x8A, 0x4A, 0x4A),
            Color32::from_rgb(0xFF, 0xB0, 0xAC),
        ),
        PillKind::Warn => (
            Color32::from_rgb(0x4A, 0x44, 0x20),
            Color32::from_rgb(0x85, 0x79, 0x2F),
            Color32::from_rgb(0xEB, 0xDF, 0x92),
        ),
        PillKind::Orange => (with_alpha(ORANGE, 0.18), with_alpha(ORANGE, 0.5), PEACH),
        PillKind::Neutral => (
            with_alpha(Color32::WHITE, 0.06),
            with_alpha(Color32::WHITE, 0.14),
            Color32::from_rgb(0xE0, 0xE0, 0xE0),
        ),
    }
}

/// Right-aligned status pill, vertically centred in `row`; width = text + 20, height 22,
/// label centred inside. Returns the pill rect.
pub fn pill(p: &Painter, name: &str, row: Rect, x_right: f32, kind: PillKind, text: &str) -> Rect {
    let (fill, border, fg) = pill_colors(kind);
    let g = layout(p, text, PILL, fg, None);
    let w = g.size().x + 20.0;
    let r = Rect::from_min_size(
        Pos2::new(x_right - w, row.center().y - PILL_H * 0.5),
        Vec2::new(w, PILL_H),
    );
    let r = Rect::from_min_max(snap(p, r.min), snap(p, r.max));
    p.rect_filled(r, PILL_H * 0.5, fill);
    p.rect_stroke(r, PILL_H * 0.5, Stroke::new(1.0_f32, border));
    audit::child_rect(name, r);
    text_centered(p, name, text, PILL, fg, r);
    r
}

/// Centres `label` + optional trailing ↗ arrow as ONE group inside `rect` (buttons must not
/// stretch their text: size the button to its content, see [`button_width`]).
pub fn button_label(p: &Painter, name: &str, rect: Rect, label: &str, color: Color32, arrow: bool) {
    let g = layout(p, label, BUTTON, color, Some(rect.width() - 16.0));
    let arrow_w = if arrow { 6.0 + 10.0 } else { 0.0 };
    let group_w = g.size().x + arrow_w;
    let x0 = rect.center().x - group_w * 0.5;
    let text_rect = Rect::from_min_size(
        snap(p, Pos2::new(x0, rect.center().y - g.size().y * 0.5)),
        g.size(),
    );
    paint(p, text_rect.min, g, color, BUTTON);
    audit::text(
        name,
        text_rect,
        Some((
            Rect::from_center_size(rect.center(), Vec2::new(group_w, rect.height())),
            false,
        )),
        false,
    );
    if arrow {
        icon_arrow_ne(
            p,
            Pos2::new(text_rect.right() + 6.0 + 5.0, rect.center().y),
            10.0,
            color,
        );
    }
}

/// Width a button needs for `label` (+28 padding, +16 if it has an arrow).
pub fn button_width(p: &Painter, label: &str, arrow: bool) -> f32 {
    layout(p, label, BUTTON, Color32::WHITE, None).size().x + 28.0 + if arrow { 16.0 } else { 0.0 }
}

// ── Icons: vector glyphs, centred on the badge, never font glyphs ────────────
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Badge {
    Check,
    Info,
    Warn,
}

/// Polyline strokes (in absolute coordinates) that draw `kind`'s glyph centred on `c`.
pub fn badge_glyph(kind: Badge, c: Pos2) -> Vec<Vec<Pos2>> {
    let v = |x: f32, y: f32| c + Vec2::new(x, y);
    match kind {
        Badge::Check => vec![vec![v(-3.4, 0.4), v(-1.0, 2.9), v(3.6, -2.8)]],
        Badge::Info => vec![
            vec![v(0.0, -3.9), v(0.0, -3.8)],
            vec![v(0.0, -1.0), v(0.0, 4.0)],
        ],
        Badge::Warn => vec![
            vec![v(0.0, -4.2), v(0.0, 1.2)],
            vec![v(0.0, 4.0), v(0.0, 4.1)],
        ],
    }
}

/// 22 px round badge (radius [`BADGE_R`]) with a 1.7 px vector glyph. Centre it on the
/// *vertical middle of the text block it labels*, not on the first line.
pub fn icon_badge(p: &Painter, c: Pos2, kind: Badge, color: Color32) {
    let c = snap(p, c);
    p.circle_filled(c, BADGE_R, with_alpha(color, 0.16));
    p.circle_stroke(
        c,
        BADGE_R - 0.5,
        Stroke::new(1.0_f32, with_alpha(color, 0.45)),
    );
    for line in badge_glyph(kind, c) {
        p.add(egui::Shape::line(line, Stroke::new(1.7_f32, color)));
    }
}

/// ↗ arrow, `size` px square, centred on `c`.
pub fn icon_arrow_ne(p: &Painter, c: Pos2, size: f32, color: Color32) {
    let h = size * 0.5;
    let s = Stroke::new(1.5_f32, color);
    p.line_segment([c + Vec2::new(-h, h), c + Vec2::new(h, -h)], s);
    p.line_segment([c + Vec2::new(-h * 0.2, -h), c + Vec2::new(h, -h)], s);
    p.line_segment([c + Vec2::new(h, -h), c + Vec2::new(h, h * 0.2)], s);
}

// ── Layout audit: proves "no overlap, no overflow, centred, aligned" ────────
pub mod audit {
    use super::*;
    use std::cell::RefCell;

    struct Card {
        name: String,
        rect: Rect,
        pad: f32,
    }
    struct Item {
        name: String,
        rect: Rect,
        card: Option<usize>,
        centre_in: Option<(Rect, bool)>,
        body: bool,
        is_text: bool,
    }
    #[derive(Default)]
    struct State {
        active: bool,
        cards: Vec<Card>,
        items: Vec<Item>,
        stack: Vec<usize>,
        problems: Vec<String>,
    }
    thread_local! { static S: RefCell<State> = RefCell::new(State::default()); }

    /// Start recording (tests / debug builds). All helpers above record automatically.
    pub fn begin() {
        S.with(|s| {
            *s.borrow_mut() = State {
                active: true,
                ..Default::default()
            }
        });
    }

    /// Everything placed while the guard lives belongs to this card (so an element that is
    /// *positioned outside* its card is still attributed to it and reported).
    pub struct CardGuard(bool);
    impl Drop for CardGuard {
        fn drop(&mut self) {
            if self.0 {
                S.with(|s| {
                    s.borrow_mut().stack.pop();
                });
            }
        }
    }
    pub fn card(name: &str, rect: Rect, pad: f32) -> CardGuard {
        S.with(|s| {
            let mut s = s.borrow_mut();
            if !s.active {
                return CardGuard(false);
            }
            s.cards.push(Card {
                name: name.to_owned(),
                rect,
                pad,
            });
            let i = s.cards.len() - 1;
            s.stack.push(i);
            CardGuard(true)
        })
    }

    pub(super) fn text(name: &str, rect: Rect, centre_in: Option<(Rect, bool)>, body: bool) {
        push(name, rect, centre_in, body, true);
    }
    /// A non-text child (row fill, pill, button) that must stay inside the card's padded area.
    pub fn child_rect(name: &str, rect: Rect) {
        push(name, rect, None, false, false);
    }
    fn push(name: &str, rect: Rect, centre_in: Option<(Rect, bool)>, body: bool, is_text: bool) {
        S.with(|s| {
            let mut s = s.borrow_mut();
            if !s.active {
                return;
            }
            let card = s.stack.last().copied();
            s.items.push(Item {
                name: name.to_owned(),
                rect,
                card,
                centre_in,
                body,
                is_text,
            });
        });
    }

    /// Cards in one grid row must share top and bottom edges.
    pub fn grid_row(name: &str, rects: &[Rect]) {
        S.with(|s| {
            let mut s = s.borrow_mut();
            if !s.active || rects.is_empty() {
                return;
            }
            for r in rects {
                if (r.top() - rects[0].top()).abs() > 0.5
                    || (r.bottom() - rects[0].bottom()).abs() > 0.5
                {
                    s.problems.push(format!(
                        "grid row '{name}': tops/bottoms differ ({:.1}..{:.1} vs {:.1}..{:.1})",
                        rects[0].top(),
                        rects[0].bottom(),
                        r.top(),
                        r.bottom()
                    ));
                }
            }
        });
    }
    /// Spacing between two neighbouring cards must be exactly `GAP`.
    pub fn gap(name: &str, a: Rect, b: Rect, horizontal: bool) {
        S.with(|s| {
            let mut s = s.borrow_mut();
            if !s.active {
                return;
            }
            let g = if horizontal {
                b.left() - a.right()
            } else {
                b.top() - a.bottom()
            };
            if (g - GAP).abs() > 0.5 {
                s.problems
                    .push(format!("gap '{name}': {g:.1}px, must be {GAP}px"));
            }
        });
    }

    /// Ends recording and returns every violation (empty = clean).
    pub fn end() -> Vec<String> {
        S.with(|s| {
            let mut s = s.borrow_mut();
            s.active = false;
            let mut out = std::mem::take(&mut s.problems);
            for it in &s.items {
                if let Some(ci) = it.card {
                    let c = &s.cards[ci];
                    let allowed = c.rect.shrink(c.pad);
                    if !allowed.expand(0.5).contains_rect(it.rect) {
                        out.push(format!(
                            "overflow: '{}' {:?} leaves card '{}' padded area {:?}",
                            it.name, it.rect, c.name, allowed
                        ));
                    }
                }
                if it.is_text {
                    if let Some((slot, both)) = it.centre_in {
                        let dy = (it.rect.center().y - slot.center().y).abs();
                        if dy > 1.0 {
                            out.push(format!(
                                "not vertically centred: '{}' is {dy:.1}px off",
                                it.name
                            ));
                        }
                        if both {
                            let dx = (it.rect.center().x - slot.center().x).abs();
                            if dx > 1.0 {
                                out.push(format!(
                                    "not horizontally centred: '{}' is {dx:.1}px off",
                                    it.name
                                ));
                            }
                        }
                    }
                    if it.body && it.rect.width() > MAX_LINE_W + 0.5 {
                        out.push(format!(
                            "over-stretched line: '{}' is {:.0}px wide (max {MAX_LINE_W})",
                            it.name,
                            it.rect.width()
                        ));
                    }
                }
            }
            for (i, a) in s.items.iter().enumerate().filter(|(_, x)| x.is_text) {
                for b in s
                    .items
                    .iter()
                    .skip(i + 1)
                    .filter(|x| x.is_text && x.card == a.card && x.card.is_some())
                {
                    let ov = a.rect.shrink(1.0).intersect(b.rect.shrink(1.0));
                    if ov.width() > 0.0 && ov.height() > 0.0 {
                        out.push(format!("overlap: '{}' and '{}' intersect", a.name, b.name));
                    }
                }
            }
            *s = State::default();
            out
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, LayerId, RawInput};

    fn with_painter(f: impl FnMut(&Painter)) {
        let ctx = Context::default();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0)));
        let mut f = f;
        let _ = ctx.run(input, |c| f(&c.layer_painter(LayerId::background())));
    }
    fn card_rect() -> Rect {
        Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(360.0, 200.0))
    }

    #[test]
    fn well_formed_card_has_no_violations() {
        with_painter(|p| {
            audit::begin();
            let c = card_rect();
            let _g = audit::card("Locations", c, 16.0);
            let row = Rect::from_min_size(Pos2::new(36.0, 60.0), Vec2::new(328.0, 34.0));
            let pr = pill(p, "open", row, row.right(), PillKind::Orange, "Open");
            text_row_left(
                p,
                "label",
                "Settings",
                ITEM,
                Color32::WHITE,
                row.left(),
                row,
                None,
            );
            text_row_left(
                p,
                "path",
                "~/.config/disklens",
                MONO,
                Color32::GRAY,
                row.left() + 90.0,
                row,
                Some(pr.left() - row.left() - 100.0),
            );
            let blk = text_block(
                p,
                "para",
                &"Long body text that must wrap instead of stretching. ".repeat(3),
                BODY,
                Color32::GRAY,
                Pos2::new(36.0, 110.0),
                328.0,
            );
            assert!(blk.bottom() < c.bottom() - 16.0);
            drop(_g);
            let v = audit::end();
            assert!(v.is_empty(), "unexpected: {v:?}");
        });
    }

    #[test]
    fn detects_the_privacy_card_overflow() {
        with_painter(|p| {
            audit::begin();
            let c = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(360.0, 100.0));
            let g = audit::card("Privacy", c, 16.0);
            for (i, t) in ["Network requests", "Telemetry", "Deletions"]
                .iter()
                .enumerate()
            {
                let row = Rect::from_min_size(
                    Pos2::new(36.0, 52.0 + i as f32 * 36.0),
                    Vec2::new(328.0, 30.0),
                );
                text_row_left(p, t, t, ITEM, Color32::WHITE, row.left(), row, None);
            }
            drop(g);
            let v = audit::end();
            assert!(
                v.iter()
                    .any(|m| m.contains("overflow") && m.contains("Deletions")),
                "{v:?}"
            );
        });
    }

    #[test]
    fn detects_overlap_off_centre_long_lines_and_grid_errors() {
        with_painter(|p| {
            audit::begin();
            let g = audit::card("Security", card_rect(), 16.0);
            text_block(
                p,
                "title",
                "Security policy",
                TITLE,
                Color32::WHITE,
                Pos2::new(40.0, 50.0),
                300.0,
            );
            text_block(
                p,
                "subtitle",
                "Report vulnerabilities privately",
                CAPTION,
                Color32::GRAY,
                Pos2::new(40.0, 54.0),
                300.0,
            ); // 4px below: overlaps
            let slot = Rect::from_min_size(Pos2::new(40.0, 120.0), Vec2::new(100.0, 30.0));
            let galley = layout(p, "Open", BUTTON, Color32::WHITE, None);
            let off = Rect::from_min_size(slot.min + Vec2::new(10.0, 12.0), galley.size()); // 12px too low, left-shifted
            audit::text("btn", off, Some((slot, true)), false);
            audit::text(
                "forced-long",
                Rect::from_min_size(Pos2::new(40.0, 160.0), Vec2::new(1200.0, 14.0)),
                None,
                true,
            );
            drop(g);
            audit::grid_row(
                "support-row",
                &[
                    Rect::from_min_size(Pos2::ZERO, Vec2::new(10.0, 100.0)),
                    Rect::from_min_size(Pos2::new(24.0, 0.0), Vec2::new(10.0, 80.0)),
                ],
            );
            audit::gap(
                "a-b",
                Rect::from_min_size(Pos2::ZERO, Vec2::new(10.0, 10.0)),
                Rect::from_min_size(Pos2::new(20.0, 0.0), Vec2::new(10.0, 10.0)),
                true,
            );
            let v = audit::end();
            assert!(
                v.iter()
                    .any(|m| m.starts_with("overlap: 'title' and 'subtitle'")),
                "{v:?}"
            );
            assert!(
                v.iter()
                    .any(|m| m.contains("not vertically centred: 'btn'")),
                "{v:?}"
            );
            assert!(
                v.iter()
                    .any(|m| m.contains("not horizontally centred: 'btn'")),
                "{v:?}"
            );
            assert!(
                v.iter()
                    .any(|m| m.contains("over-stretched line: 'forced-long'")),
                "{v:?}"
            );
            assert!(
                v.iter().any(|m| m.contains("grid row 'support-row'")),
                "{v:?}"
            );
            assert!(v.iter().any(|m| m.contains("gap 'a-b': 10.0px")), "{v:?}");
        });
    }

    #[test]
    fn a_paragraph_is_capped_at_max_line_width_instead_of_stretching() {
        with_painter(|p| {
            audit::begin();
            let big = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(880.0, 600.0));
            let g = audit::card("Legal banner", big, 16.0);
            // The card is 880px wide but the text asks for 5000px: it must wrap at 720.
            let r = text_block(
                p,
                "banner",
                &"word ".repeat(120),
                BODY,
                Color32::GRAY,
                Pos2::new(30.0, 30.0),
                5000.0,
            );
            drop(g);
            assert!(r.width() <= MAX_LINE_W + 0.5, "width {}", r.width());
            let v = audit::end();
            assert!(v.is_empty(), "{v:?}");
        });
    }

    #[test]
    fn helpers_centre_text_by_measured_height() {
        with_painter(|p| {
            audit::begin();
            let page = Rect::from_min_size(Pos2::new(5.0, 5.0), Vec2::new(880.0, 640.0));
            let g = audit::card("page", page, 0.0);
            for (i, st) in [
                EYEBROW, TITLE, ITEM, BODY, CAPTION, MONO, NUMBER, HERO_TITLE,
            ]
            .into_iter()
            .enumerate()
            {
                let row = Rect::from_min_size(
                    Pos2::new(30.0, 30.0 + i as f32 * 56.0),
                    Vec2::new(300.0, 44.0),
                );
                let r = text_row_left(p, "t", "Hxg", st, Color32::WHITE, 30.0, row, None);
                assert!(
                    (r.center().y - row.center().y).abs() <= 0.5,
                    "style {i}: centre {} != {}",
                    r.center().y,
                    row.center().y
                );
            }
            let btn = Rect::from_min_size(Pos2::new(400.0, 100.0), Vec2::new(160.0, BUTTON_H));
            button_label(p, "btn", btn, "Open issue form", Color32::WHITE, true);
            let pr = pill(
                p,
                "pill",
                Rect::from_min_size(Pos2::new(400.0, 200.0), Vec2::new(300.0, 30.0)),
                700.0,
                PillKind::Ok,
                "Not installed",
            );
            assert!(
                (pr.center().y - 215.0).abs() <= 0.6,
                "pill centred in its row"
            );
            assert_eq!(pr.height(), PILL_H);
            drop(g);
            let v = audit::end();
            assert!(v.is_empty(), "{v:?}");
        });
    }

    #[test]
    fn button_width_hugs_content_and_bold_falls_back_without_font() {
        with_painter(|p| {
            let w = button_width(p, "Open issue form", true);
            assert!(w > 90.0 && w < 220.0, "content-width, not full-bleed: {w}");
            let _ = layout(p, "Title", TITLE, Color32::WHITE, None); // must not panic when "semibold" is not installed
        });
    }

    #[test]
    fn badge_glyphs_stay_inside_the_badge_with_room_to_spare() {
        let c = Pos2::new(100.0, 100.0);
        for k in [Badge::Check, Badge::Info, Badge::Warn] {
            for line in badge_glyph(k, c) {
                for pt in line {
                    assert!(
                        (pt - c).length() <= BADGE_R - 4.0,
                        "{k:?} glyph point {pt:?} too close to the ring"
                    );
                }
            }
            let ys: Vec<f32> = badge_glyph(k, c).iter().flatten().map(|p| p.y).collect();
            let mid = (ys.iter().cloned().fold(f32::MAX, f32::min)
                + ys.iter().cloned().fold(f32::MIN, f32::max))
                * 0.5;
            assert!(
                (mid - c.y).abs() <= 0.7,
                "{k:?} glyph must be optically centred, off by {}",
                mid - c.y
            );
        }
    }
}
