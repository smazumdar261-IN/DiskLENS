//! sidebar.rs: DiskLENS sidebar v2 (egui).
//!
//! Replaces `Shell::sidebar` / `Shell::nav_row` in shell.rs. Everything is laid out from fixed
//! sizes in one `plan()` pass, every text is truncated to its box, and all icons are drawn as
//! vector shapes (no font glyphs), so nothing overlaps or renders differently per machine.
//!
//! Depends only on: `Tone::{accent, usage}`, `fmt_bytes`, `layout::{grey, fit, text_w}`,
//! `ui_kit::mixc`, and `shell::{Nav, Badge, DriveSummary}`.

use crate::ui::kpi_card::{fmt_bytes, Tone};
use crate::ui::layout::{fit, grey, text_w};
use crate::ui::shell::{Badge, DriveSummary, Nav};
use crate::ui::ui_kit::mixc;
use egui::{
    pos2, vec2, Color32, FontId, Id, Painter, Pos2, Rect, Response, Sense, Shape, Stroke,
    TextureId, Ui,
};
use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
};

// ═════════════════════════ tokens ═════════════════════════
// Conforms directly to Main.dc.html artboard tokens:
// Base: #0F0F0F, Orange: #F86102, Orange Hi: #FF7A2A, Peach: #FBC7A6, Dark: #2B2B2B

pub const W_WIDE: f32 = 216.0; // expanded width
pub const W_RAIL: f32 = 64.0; // icon-rail width

const HEAD_H: f32 = 44.0;
const CTA_H: f32 = 34.0;
const PAD: f32 = 14.0; // side padding of every row (14px on all sides)
const TILE: f32 = 28.0; // icon tile
const ROW_GAP: f32 = 3.0;
const WHITE: Color32 = Color32::WHITE;

/// Orange brand colors matching Main.dc.html
const BRAND_A: Color32 = Color32::from_rgb(248, 97, 2); // #F86102 --o
const BRAND_B: Color32 = Color32::from_rgb(255, 122, 42); // #FF7A2A --o hover / gradient top
const BRAND_LIGHT: Color32 = Color32::from_rgb(251, 199, 166); // #FBC7A6 --pe
const SURFACE_DARK: Color32 = Color32::from_rgb(43, 43, 43); // #2B2B2B --s2

const TXT: Color32 = Color32::from_rgb(184, 184, 184); // #B8B8B8: idle labels
const TXT_HOVER: Color32 = Color32::WHITE; // white: hovered labels
const TXT_DIM: Color32 = Color32::from_rgb(160, 160, 160); // #A0A0A0: section labels, captions
const INK: Color32 = Color32::from_rgb(17, 23, 38);

pub fn cleanup_badge_bytes_for(cleanable: u64, duplicates: u64) -> u64 {
    crate::ui::storage_view::compute_reclaimable_breakdown(cleanable, duplicates).total()
}

pub fn cleanup_badge_bytes() -> u64 {
    cleanup_badge_bytes_for(1_540_000_000, 2_260_000_000)
}

// ═════════════════════════ public API ═════════════════════════

pub struct Props<'a> {
    pub nav: Nav,
    pub badges: &'a HashMap<Nav, Badge>,
    pub drive: Option<&'a DriveSummary>,
    pub logo: Option<TextureId>,
    /// 0.0 = icon rail, 1.0 = expanded. The shell animates it; the layout switches at 0.6.
    pub t: f32,
    /// Skip hover / active transitions (respect the OS "reduce motion" setting).
    pub reduce_motion: bool,
}

pub enum SideEvent {
    Navigate(Nav),
    /// The "New scan" button. Typically: go to Home and focus the scan path field.
    NewScan,
    ToggleCollapse,
}

// ═════════════════════════ structure ═════════════════════════

const GROUPS: [(&str, [Nav; 4]); 2] = [
    (
        "EXPLORE",
        [Nav::Home, Nav::Overview, Nav::Duplicates, Nav::Cleanup],
    ),
    (
        "SYSTEM",
        [Nav::History, Nav::Volumes, Nav::DriveHealth, Nav::Logs],
    ),
];
/// Pinned to the bottom: Settings and About (stacked vertically matching Main.dc.html).
const PINNED: [Nav; 2] = [Nav::Settings, Nav::About];

/// Vertical density. The first tier that fits the window height is used,
/// so on a short window every page stays reachable and nothing is cut off.
struct Tier {
    row: f32,
    label: f32, // height of a section label (0 = replaced by a thin rule)
    card: bool, // drive card
    cta: bool,  // "New scan" button
}
const TIERS: [Tier; 5] = [
    Tier {
        row: 36.0,
        label: 26.0,
        card: true,
        cta: true,
    },
    Tier {
        row: 34.0,
        label: 24.0,
        card: true,
        cta: true,
    },
    Tier {
        row: 32.0,
        label: 22.0,
        card: false,
        cta: true,
    },
    Tier {
        row: 30.0,
        label: 18.0,
        card: false,
        cta: false,
    },
    Tier {
        row: 28.0,
        label: 0.0,
        card: false,
        cta: false,
    },
];

struct Plan {
    cta: Option<Rect>,
    labels: Vec<(f32, &'static str)>, // (top y, title)
    rules: Vec<f32>,
    rows: Vec<(Rect, Nav)>,
    card: Option<Rect>,
    pinned: Vec<(Rect, Nav)>,
    toggle: Option<Rect>, // expand button, rail mode only
    fits: bool,
}

fn plan(rect: Rect, wide: bool, has_drive: bool, t: &Tier) -> Plan {
    let (l, w) = (rect.left() + PAD, rect.width() - 2.0 * PAD);
    let mut pl = Plan {
        cta: None,
        labels: vec![],
        rules: vec![],
        rows: vec![],
        card: None,
        pinned: vec![],
        toggle: None,
        fits: true,
    };

    // bottom stack, built upwards: Settings & About (stacked full-width), drive card
    let mut b = rect.bottom() - PAD;
    let h = 36.0;
    if wide {
        b -= h;
        pl.pinned
            .push((Rect::from_min_size(pos2(l, b), vec2(w, h)), PINNED[1])); // About
        b -= ROW_GAP + h;
        pl.pinned
            .push((Rect::from_min_size(pos2(l, b), vec2(w, h)), PINNED[0])); // Settings
    } else {
        b -= h;
        pl.toggle = Some(Rect::from_min_size(pos2(l, b), vec2(w, h)));
        b -= ROW_GAP + h;
        pl.pinned
            .push((Rect::from_min_size(pos2(l, b), vec2(w, h)), PINNED[1]));
        b -= ROW_GAP + h;
        pl.pinned
            .push((Rect::from_min_size(pos2(l, b), vec2(w, h)), PINNED[0]));
    }
    b -= 8.0;
    let mut bottom_top = b;
    if t.card && has_drive {
        let ch = if wide { 60.0 } else { 48.0 };
        b -= ch;
        pl.card = Some(Rect::from_min_size(pos2(l, b), vec2(w, ch)));
        bottom_top = b - 8.0;
    }

    // top flow: header (44px), 12px gap, CTA (34px), groups
    let mut y = rect.top() + PAD + HEAD_H + 12.0;
    if t.cta {
        pl.cta = Some(if wide {
            Rect::from_min_size(pos2(l, y), vec2(w, CTA_H))
        } else {
            Rect::from_center_size(pos2(rect.center().x, y + CTA_H / 2.0), vec2(CTA_H, CTA_H))
        });
        y += CTA_H + 14.0;
    }
    for (gi, (title, items)) in GROUPS.iter().enumerate() {
        if wide {
            if t.label > 0.0 {
                pl.labels.push((y, *title));
                y += t.label;
            } else if gi > 0 {
                pl.rules.push(y + 4.0);
                y += 10.0;
            }
        } else if gi > 0 {
            pl.rules.push(y + 6.0);
            y += 14.0;
        }
        for &n in items.iter() {
            pl.rows
                .push((Rect::from_min_size(pos2(l, y), vec2(w, t.row)), n));
            y += t.row + ROW_GAP;
        }
        if wide {
            y += 6.0;
        }
    }
    pl.fits = y <= bottom_top + 0.5;
    pl.rows.retain(|(r, _)| r.bottom() <= bottom_top);
    pl.labels.retain(|(ly, _)| ly + 20.0 <= bottom_top);
    pl
}

// ═════════════════════════ the sidebar ═════════════════════════

/// Draw the whole sidebar into the SidePanel's `ui` (the panel frame must have zero inner margin).
pub fn show(ui: &mut Ui, pr: &Props) -> Option<SideEvent> {
    let rect = ui.max_rect();
    let p = ui.painter().clone();
    let wide = pr.t > 0.6;
    let rm = pr.reduce_motion;
    let mut ev: Option<SideEvent> = None;

    // Floating liquid glass card container matching Main.dc.html
    crate::ui::glass::glass_card(&p, rect, 18.0, false, 0.0);

    let mut chosen = None;
    for (i, t) in TIERS.iter().enumerate() {
        let pl = plan(rect, wide, pr.drive.is_some(), t);
        if pl.fits || i == TIERS.len() - 1 {
            chosen = Some((pl, t));
            break;
        }
    }
    let (pl, tier) = chosen.expect("TIERS is not empty");

    // ── header: logo, name, collapse button
    let cy = rect.top() + PAD + HEAD_H / 2.0;
    let lc = if wide {
        pos2(rect.left() + PAD + 17.0, cy)
    } else {
        pos2(rect.center().x, cy)
    };
    logo(&p, pr.logo, lc);
    if wide {
        let tx = lc.x + 24.0;
        let btn = Rect::from_center_size(pos2(rect.right() - PAD - 14.0, cy), vec2(28.0, 28.0));
        let mw = btn.left() - 6.0 - tx;
        put(
            &p,
            tx,
            cy - 8.0,
            "DiskLENS",
            FontId::proportional(15.0),
            WHITE,
            mw,
        );
        put(
            &p,
            tx,
            cy + 9.0,
            "Disk Space Analyzer",
            FontId::proportional(11.0),
            TXT_DIM,
            mw,
        );
        if icon_button(
            ui,
            &p,
            btn,
            "side_collapse",
            Icon::Collapse,
            "Collapse sidebar  (Ctrl+B)",
        ) {
            ev = Some(SideEvent::ToggleCollapse);
        }
    }

    // ── primary action
    if let Some(r) = pl.cta {
        if cta(ui, &p, r, wide, rm) {
            ev = Some(SideEvent::NewScan);
        }
    }

    // ── section labels (uppercase, matching Main.dc.html)
    for (ly, title) in &pl.labels {
        let lbl_r = Rect::from_min_size(
            pos2(rect.left() + PAD + 6.0, *ly),
            vec2(rect.width() - 2.0 * PAD - 12.0, tier.label),
        );
        let g = crate::ui::layout_kit::layout(
            &p,
            title,
            crate::ui::layout_kit::EYEBROW,
            TXT_DIM,
            Some(lbl_r.width()),
        );
        let y = (lbl_r.center().y - g.size().y * 0.5).round();
        p.galley(pos2(lbl_r.left(), y), g, TXT_DIM);
    }
    for y in &pl.rules {
        p.hline(
            (rect.left() + PAD + 6.0)..=(rect.right() - PAD - 6.0),
            *y,
            Stroke::new(
                1.0_f32,
                crate::ui::glass::with_alpha(Color32::WHITE, 10.0 / 255.0),
            ),
        );
    }

    // ── navigation rows
    for (r, nav) in &pl.rows {
        if nav_item(
            ui,
            &p,
            *r,
            *nav,
            pr.nav == *nav,
            wide,
            Look::Full,
            pr.badges.get(nav),
            rm,
        ) {
            ev = Some(SideEvent::Navigate(*nav));
        }
    }

    // ── bottom: drive card, Settings / About, expand button
    if let (Some(r), Some(d)) = (pl.card, pr.drive) {
        if drive_card(ui, &p, r, d, wide) {
            ev = Some(SideEvent::Navigate(Nav::Volumes));
        }
    }
    for (r, nav) in &pl.pinned {
        if nav_item(
            ui,
            &p,
            *r,
            *nav,
            pr.nav == *nav,
            wide,
            Look::Full,
            pr.badges.get(nav),
            rm,
        ) {
            ev = Some(SideEvent::Navigate(*nav));
        }
    }
    if let Some(r) = pl.toggle {
        if icon_button(
            ui,
            &p,
            r,
            "side_expand",
            Icon::Expand,
            "Expand sidebar  (Ctrl+B)",
        ) {
            ev = Some(SideEvent::ToggleCollapse);
        }
    }
    ev
}

/// Paint a page icon anywhere (e.g. the toolbar's title tile), so toolbar and sidebar share one icon set.
pub fn paint_nav_icon(p: &Painter, nav: Nav, centre: Pos2, size: f32, col: Color32) {
    draw_icon(p, icon_of(nav), centre, size, col);
}

// ═════════════════════════ nav item ═════════════════════════

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    /// Icon + label (+ badge, + shortcut on hover). Rail mode: icon only.
    Full,
}

fn attention(t: Tone) -> bool {
    matches!(t, Tone::Amber | Tone::Orange | Tone::Red)
}

fn nav_item(
    ui: &mut Ui,
    p: &Painter,
    r: Rect,
    nav: Nav,
    active: bool,
    wide: bool,
    look: Look,
    badge: Option<&Badge>,
    rm: bool,
) -> bool {
    let ctx = ui.ctx().clone();
    let id = Id::new(("side_nav", nav));
    let resp = ui
        .interact(r, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let dur = |s: f32| if rm { 0.0 } else { s };
    let focus = resp.has_focus();
    let th = ctx.animate_bool_with_time(id.with("h"), resp.hovered() || focus, dur(0.12));
    let ta = ctx.animate_bool_with_time(id.with("a"), active, dur(0.18));
    let down = resp.is_pointer_button_down_on();
    let cy = r.center().y;

    // ── background: liquid glass hover lift, press, active pill glow (matching Main.dc.html)
    if ta > 0.01 {
        // Active item ("About"): rounded fill with_alpha(ORANGE, 0.22), 1 px ring with_alpha(ORANGE, 0.45), plus a left->right fade gradient_h(ORANGE@0.18 -> 0)
        p.rect_filled(
            r,
            12.0,
            crate::ui::glass::with_alpha(crate::ui::glass::ORANGE, 0.22 * ta),
        );
        crate::ui::glass::gradient_h(
            p,
            r,
            crate::ui::glass::with_alpha(crate::ui::glass::ORANGE, 0.18 * ta),
            crate::ui::glass::with_alpha(crate::ui::glass::ORANGE, 0.0),
        );
        p.rect_stroke(
            r,
            12.0,
            Stroke::new(
                1.0_f32,
                crate::ui::glass::with_alpha(crate::ui::glass::ORANGE, 0.45 * ta),
            ),
        );
        p.hline(
            (r.left() + 8.0)..=(r.right() - 8.0),
            r.top() + 1.0,
            Stroke::new(
                1.0_f32,
                crate::ui::glass::with_alpha(Color32::WHITE, 0.22 * ta),
            ),
        );
    } else if th > 0.01 {
        p.rect_filled(
            r,
            12.0,
            crate::ui::glass::with_alpha(Color32::WHITE, 0.05 * th),
        );
    } else if down {
        p.rect_filled(r, 12.0, crate::ui::glass::with_alpha(Color32::WHITE, 0.08));
    }

    // ── icon and label
    let (ic_c, label_x) = if wide {
        (pos2(r.left() + 14.0, cy), r.left() + 32.0)
    } else {
        (r.center(), r.left())
    };
    let ink = if active {
        WHITE
    } else {
        mixc(TXT, TXT_HOVER, th)
    };
    draw_icon(p, icon_of(nav), ic_c, 16.0, ink);
    if !wide {
        if let Some(b) = badge {
            rail_badge(p, Rect::from_center_size(ic_c, vec2(TILE, TILE)), b);
        }
    }

    // ── label, badge, shortcut
    let label = nav.label();
    let lfont = FontId::proportional(13.5);
    let mut truncated = false;
    if wide {
        let mut right = r.right() - 10.0;
        if look == Look::Full {
            let label_w = text_w(p, label, lfont.clone());
            let bw = badge.map_or(0.0, |b| badge_w(p, b));
            let room = right - label_x - label_w - 10.0 - if bw > 0.0 { bw + 6.0 } else { 0.0 };
            if (resp.hovered() || focus) && room >= 28.0 {
                // shortcut chip appears on hover / focus only, so the idle sidebar stays calm
                let chip = Rect::from_min_size(pos2(right - 22.0, cy - 9.0), vec2(22.0, 18.0));
                p.rect_filled(chip, 5.0, grey(if active { 24 } else { 16 }));
                p.text(
                    chip.center(),
                    egui::Align2::CENTER_CENTER,
                    nav.key().1,
                    FontId::monospace(10.5),
                    TXT,
                );
                right -= 28.0;
            }
            if let Some(b) = badge {
                right -= draw_badge(p, right, cy, b) + 8.0;
            }
        } else {
            right = r.right() - 8.0;
        }
        let avail = (right - label_x).max(20.0);
        truncated = text_w(p, label, lfont.clone()) > avail;
        let col = mixc(mixc(TXT, TXT_HOVER, th), WHITE, ta);
        put(p, label_x, cy, label, lfont, col, avail);
    }

    // ── keyboard focus ring (2 px, 17.9:1) and screen-reader label
    if focus {
        p.add(Shape::closed_line(
            rr_pts(r.expand(2.0), 12.0),
            Stroke::new(2.0, WHITE),
        ));
    }
    let note = match badge {
        Some(Badge::Text(s, _)) => Some(s.clone()),
        Some(Badge::Dot(t)) if attention(*t) => Some("needs attention".to_owned()),
        _ => None,
    };
    a11y(
        &resp,
        &match &note {
            Some(n) => format!("{label}, {n}"),
            None => label.to_owned(),
        },
        active,
    );

    let clicked = resp.clicked();
    if clicked && ctx.input(|i| i.pointer.any_released()) {
        resp.surrender_focus(); // a mouse click must not leave the keyboard ring behind
    }
    if !wide || truncated {
        let tip = match &note {
            Some(n) => format!("{label}  ({})  ·  {n}", nav.key().1),
            None => format!("{label}  ({})", nav.key().1),
        };
        resp.on_hover_text(tip);
    }
    clicked
}

// ═════════════════════════ badges ═════════════════════════

fn pill_text(p: &Painter, s: &str) -> String {
    fit(p, s, FontId::proportional(10.0), 90.0)
}

fn badge_w(p: &Painter, b: &Badge) -> f32 {
    match b {
        Badge::Dot(t) => {
            if attention(*t) {
                15.0
            } else {
                10.0
            }
        }
        Badge::Text(s, _) => text_w(p, &pill_text(p, s), FontId::proportional(10.0)) + 14.0,
    }
}

/// Draws a badge ending at `right`; returns its width.
/// Colour is never the only cue: attention dots carry a "!", text pills carry words.
fn draw_badge(p: &Painter, right: f32, cy: f32, b: &Badge) -> f32 {
    let w = badge_w(p, b);
    match b {
        Badge::Dot(t) if attention(*t) => {
            let c = pos2(right - w / 2.0, cy);
            p.circle_filled(c, 7.5, t.accent());
            p.text(
                c + vec2(0.0, 0.5),
                egui::Align2::CENTER_CENTER,
                "!",
                FontId::proportional(10.5),
                INK,
            );
        }
        Badge::Dot(t) => {
            let c = pos2(right - w / 2.0, cy);
            p.circle_filled(c, 6.0, t.accent().gamma_multiply(0.22));
            p.circle_filled(c, 3.5, t.accent());
        }
        Badge::Text(s, _) => {
            let r = Rect::from_min_size(pos2(right - w, cy - 9.0), vec2(w, 18.0));
            p.rect_filled(
                r,
                9.0,
                crate::ui::glass::with_alpha(crate::ui::glass::ORANGE, 46.0 / 255.0),
            );
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                pill_text(p, s),
                FontId::proportional(11.0),
                BRAND_LIGHT,
            );
        }
    }
    w
}

/// Rail mode: badge on the icon's top-right corner. Attention = bigger circle with "!", otherwise a small dot.
/// (The wide sidebar shows the same information as a pill; the tooltip spells it out.)
fn rail_badge(p: &Painter, tile: Rect, b: &Badge) {
    let (t, attn) = match b {
        Badge::Dot(t) => (*t, attention(*t)),
        Badge::Text(_, t) => (*t, false),
    };
    let c = pos2(tile.right() - 1.0, tile.top() + 1.0);
    let (outer, inner) = if attn { (7.5, 6.0) } else { (5.5, 3.8) };
    p.circle_filled(c, outer, INK); // cut-out ring in the sidebar colour
    p.circle_filled(c, inner, t.accent());
    if attn {
        p.text(
            c + vec2(0.0, 0.5),
            egui::Align2::CENTER_CENTER,
            "!",
            FontId::proportional(9.0),
            INK,
        );
    }
}

// ═════════════════════════ primary action ═════════════════════════

fn cta(ui: &mut Ui, p: &Painter, r: Rect, wide: bool, rm: bool) -> bool {
    let ctx = ui.ctx().clone();
    let id = Id::new("side_cta");
    let resp = ui
        .interact(r, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let th = ctx.animate_bool_with_time(
        id.with("h"),
        resp.hovered() || resp.has_focus(),
        if rm { 0.0 } else { 0.12 },
    );
    let down = resp.is_pointer_button_down_on();

    crate::ui::glass::solid_orange_button(p, r, 14.0, if down { th - 0.2 } else { th });

    // Pulse waveform icon (#p) + bold white text matching Main.dc.html
    if wide {
        draw_icon(
            p,
            Icon::Health,
            pos2(r.left() + 20.0, r.center().y),
            16.0,
            crate::ui::glass::ORANGE_LABEL,
        );
        put(
            p,
            r.left() + 38.0,
            r.center().y,
            "New scan",
            FontId::proportional(14.0),
            crate::ui::glass::ORANGE_LABEL,
            r.width() - 48.0,
        );
    } else {
        draw_icon(
            p,
            Icon::Health,
            r.center(),
            16.0,
            crate::ui::glass::ORANGE_LABEL,
        );
    }
    if resp.has_focus() {
        p.add(Shape::closed_line(
            rr_pts(r.expand(2.0), 14.0),
            Stroke::new(2.0_f32, WHITE),
        ));
    }
    a11y(&resp, "New scan", false);
    let clicked = resp.clicked();
    if clicked && ctx.input(|i| i.pointer.any_released()) {
        resp.surrender_focus();
    }
    resp.on_hover_text("Start a new scan");
    clicked
}

// ═════════════════════════ drive card ═════════════════════════

fn drive_card(ui: &mut Ui, p: &Painter, r: Rect, d: &DriveSummary, wide: bool) -> bool {
    let ctx = ui.ctx().clone();
    let id = Id::new("side_drive");
    let resp = ui
        .interact(r, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let frac = ctx.animate_value_with_time(id.with("f"), d.used_frac.clamp(0.0, 1.0), 0.4);
    let used = d.used_frac.clamp(0.0, 1.0);
    let state = if used >= 0.85 {
        "Almost full"
    } else if used >= 0.70 {
        "Getting full"
    } else {
        "Plenty of space"
    };

    // Card surface matching Main.dc.html .dk: background rgba(248,97,2,.1), border 1px solid rgba(248,97,2,.3), radius 14px
    p.rect_filled(
        r,
        14.0,
        crate::ui::glass::with_alpha(crate::ui::glass::ORANGE, 26.0 / 255.0),
    );
    p.add(Shape::closed_line(
        rr_pts(r, 14.0),
        Stroke::new(
            1.0_f32,
            crate::ui::glass::with_alpha(crate::ui::glass::ORANGE, 76.0 / 255.0),
        ),
    ));
    p.hline(
        (r.left() + 10.0)..=(r.right() - 10.0),
        r.top() + 1.0,
        Stroke::new(
            1.0_f32,
            crate::ui::glass::with_alpha(Color32::WHITE, 35.0 / 255.0),
        ),
    );

    // Disk card mini ring gauge matching Brief §1B: fx::volume_ring(r 16, no label)
    let c = if wide {
        pos2(r.left() + 12.0 + 16.0, r.center().y)
    } else {
        r.center()
    };
    crate::ui::fx::volume_ring(p, c, 16.0, frac, crate::ui::fx::tone_for(frac), None);

    if wide {
        let x = c.x + 16.0 + 12.0;
        let w = r.right() - 8.0 - x;
        let free_str = format!("/ {} free", fmt_bytes(d.free));
        put(
            p,
            x,
            r.top() + 19.0,
            &free_str,
            FontId::proportional(12.0),
            Color32::from_rgb(244, 244, 244),
            w,
        );
        put(
            p,
            x,
            r.top() + 37.0,
            state,
            FontId::proportional(12.0),
            Color32::from_rgb(255, 180, 138),
            w,
        );
    }
    if resp.has_focus() {
        p.add(Shape::closed_line(
            rr_pts(r.expand(2.0), 14.0),
            Stroke::new(2.0_f32, WHITE),
        ));
    }
    a11y(&resp, "Main drive", false);
    let clicked = resp.clicked();
    if clicked && ctx.input(|i| i.pointer.any_released()) {
        resp.surrender_focus();
    }
    resp.on_hover_text(format!(
        "{}  ·  {:.0}% used  ·  {} free  ·  {state}\nOpen Volumes",
        d.name,
        used * 100.0,
        fmt_bytes(d.free)
    ));
    clicked
}

// ═════════════════════════ small controls ═════════════════════════

fn icon_button(ui: &mut Ui, p: &Painter, r: Rect, id: &str, ic: Icon, tip: &str) -> bool {
    let ctx = ui.ctx().clone();
    let resp = ui
        .interact(r, Id::new(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let hov = resp.hovered() || resp.has_focus();
    if hov {
        p.rect_filled(
            r,
            8.0,
            grey(if resp.is_pointer_button_down_on() {
                26
            } else {
                14
            }),
        );
    }
    draw_icon(
        p,
        ic,
        r.center(),
        16.0,
        if hov { TXT_HOVER } else { TXT_DIM },
    );
    if resp.has_focus() {
        p.add(Shape::closed_line(
            rr_pts(r.expand(2.0), 10.0),
            Stroke::new(2.0, WHITE),
        ));
    }
    a11y(&resp, tip, false);
    let clicked = resp.clicked();
    if clicked && ctx.input(|i| i.pointer.any_released()) {
        resp.surrender_focus();
    }
    resp.on_hover_text(tip);
    clicked
}

/// Screen-reader name and "selected" state (AccessKit), so the active page is announced.
fn a11y(resp: &Response, label: &str, selected: bool) {
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, label)
    });
}

fn logo(p: &Painter, _tex: Option<TextureId>, c: Pos2) {
    // 34px diameter circle (radius 17.0) with 5px solid orange #F86102 border
    // glowing halo: box-shadow 0 0 18px rgba(248,97,2,.5)
    // center dot: 7px diameter white (radius 3.5)
    p.circle_filled(
        c,
        21.0,
        crate::ui::glass::with_alpha(crate::ui::glass::ORANGE, 50.0 / 255.0),
    );
    p.circle_filled(
        c,
        18.0,
        crate::ui::glass::with_alpha(crate::ui::glass::ORANGE, 90.0 / 255.0),
    );
    p.circle_stroke(c, 14.5, Stroke::new(5.0_f32, BRAND_A));
    p.circle_filled(c, 3.5, WHITE);
}

// ═════════════════════════ drawing helpers ═════════════════════════

/// Left-aligned text vertically centred on `cy`, shortened with "…" to `max_w`. Returns the drawn width.
fn put(p: &Painter, x: f32, cy: f32, s: &str, font: FontId, col: Color32, max_w: f32) -> f32 {
    let t = fit(p, s, font.clone(), max_w);
    if t.is_empty() {
        return 0.0;
    }
    let g = p.layout_no_wrap(t, font, col);
    let w = g.size().x;
    p.galley(pos2(x, cy - g.size().y / 2.0), g, col);
    w
}

/// Rounded-rectangle outline points (clockwise).
fn rr_pts(r: Rect, rad: f32) -> Vec<Pos2> {
    let rad = rad.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    let corners = [
        (pos2(r.right() - rad, r.top() + rad), -PI / 2.0),
        (pos2(r.right() - rad, r.bottom() - rad), 0.0),
        (pos2(r.left() + rad, r.bottom() - rad), PI / 2.0),
        (pos2(r.left() + rad, r.top() + rad), PI),
    ];
    let mut v = Vec::with_capacity(4 * 9);
    for (c, a0) in corners {
        for i in 0..=8 {
            let a = a0 + (PI / 2.0) * i as f32 / 8.0;
            v.push(c + rad * vec2(a.cos(), a.sin()));
        }
    }
    v
}

fn arc_pts(c: Pos2, r: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let n = (((a1 - a0).abs() * r / 2.0).ceil() as usize).max(6);
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            c + r * vec2(a.cos(), a.sin())
        })
        .collect()
}

/// Rounded rectangle filled with a left-to-right gradient (triangle fan from the centre).
fn gradient_rr(p: &Painter, r: Rect, rad: f32, a: Color32, b: Color32) {
    let pts = rr_pts(r, rad);
    let col = |x: f32| mixc(a, b, ((x - r.left()) / r.width().max(1.0)).clamp(0.0, 1.0));
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.center(), col(r.center().x));
    for q in &pts {
        m.colored_vertex(*q, col(q.x));
    }
    let n = pts.len() as u32;
    for i in 0..n {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(Shape::mesh(m));
}

/// Soft vertical fade from `col` (top) to transparent (bottom).
fn glow(p: &Painter, r: Rect, col: Color32) {
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), col);
    m.colored_vertex(r.right_top(), col);
    m.colored_vertex(r.right_bottom(), Color32::TRANSPARENT);
    m.colored_vertex(r.left_bottom(), Color32::TRANSPARENT);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

// ═════════════════════════ icons (vector, 16 x 16 grid) ═════════════════════════

#[derive(Clone, Copy)]
enum Icon {
    Home,
    Overview,
    Duplicates,
    Cleanup,
    History,
    Volumes,
    Health,
    Logs,
    Settings,
    About,
    Plus,
    Collapse,
    Expand,
}

fn icon_of(n: Nav) -> Icon {
    match n {
        Nav::Home => Icon::Home,
        Nav::Overview => Icon::Overview,
        Nav::Duplicates => Icon::Duplicates,
        Nav::Cleanup => Icon::Cleanup,
        Nav::History => Icon::History,
        Nav::Volumes => Icon::Volumes,
        Nav::DriveHealth => Icon::Health,
        Nav::Logs => Icon::Logs,
        Nav::Settings => Icon::Settings,
        Nav::About => Icon::About,
    }
}

/// One consistent style: 1.5 px strokes, rounded shapes, 16 px grid, drawn in `col`.
/// Swap for `egui_phosphor` constants any time; nothing else in this file depends on these.
fn draw_icon(p: &Painter, ic: Icon, c: Pos2, size: f32, col: Color32) {
    let s = size / 16.0;
    let q = |x: f32, y: f32| c + vec2(x - 8.0, y - 8.0) * s;
    let st = Stroke::new((1.5 * s).max(1.2), col);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| q(x, y)).collect(), st));
    };
    let boxr = |x0: f32, y0: f32, x1: f32, y1: f32, rad: f32| {
        p.add(Shape::closed_line(
            rr_pts(Rect::from_min_max(q(x0, y0), q(x1, y1)), rad * s),
            st,
        ));
    };
    let dot = |x: f32, y: f32, r: f32| {
        p.circle_filled(q(x, y), r * s, col);
    };
    let bar = |x: f32, y0: f32, y1: f32| {
        p.line_segment([q(x, y0), q(x, y1)], Stroke::new(2.6 * s, col));
        p.circle_filled(q(x, y0), 1.3 * s, col);
        p.circle_filled(q(x, y1), 1.3 * s, col);
    };
    match ic {
        Icon::Home => {
            line(&[(2.0, 8.0), (8.0, 2.8), (14.0, 8.0)]);
            line(&[(3.6, 7.0), (3.6, 13.2), (12.4, 13.2), (12.4, 7.0)]);
            line(&[(6.6, 13.2), (6.6, 9.6), (9.4, 9.6), (9.4, 13.2)]);
        }
        Icon::Overview => {
            bar(3.8, 8.0, 13.0);
            bar(8.0, 3.5, 13.0);
            bar(12.2, 10.0, 13.0);
        }
        Icon::Duplicates => {
            boxr(2.5, 5.5, 10.5, 13.5, 2.0);
            line(&[
                (5.5, 3.2),
                (5.5, 2.8),
                (11.5, 2.8),
                (13.5, 4.8),
                (13.5, 10.5),
            ]);
            line(&[(5.5, 2.8), (13.2, 2.8)]);
        }
        Icon::Cleanup => {
            line(&[(2.5, 4.6), (13.5, 4.6)]);
            line(&[(6.0, 4.6), (6.0, 2.8), (10.0, 2.8), (10.0, 4.6)]);
            line(&[(3.9, 4.6), (4.7, 13.4), (11.3, 13.4), (12.1, 4.6)]);
            line(&[(6.7, 7.2), (6.9, 11.2)]);
            line(&[(9.3, 7.2), (9.1, 11.2)]);
        }
        Icon::History => {
            p.circle_stroke(q(8.0, 8.0), 5.6 * s, st);
            line(&[(8.0, 5.0), (8.0, 8.0), (10.2, 9.5)]);
        }
        Icon::Volumes => {
            boxr(2.5, 3.0, 13.5, 7.2, 1.8);
            boxr(2.5, 8.8, 13.5, 13.0, 1.8);
            dot(11.0, 5.1, 0.95);
            dot(11.0, 10.9, 0.95);
        }
        Icon::Health => {
            line(&[
                (1.5, 8.6),
                (4.8, 8.6),
                (6.4, 4.6),
                (9.0, 12.2),
                (10.6, 8.6),
                (14.5, 8.6),
            ]);
        }
        Icon::Logs => {
            line(&[(6.0, 4.5), (14.0, 4.5)]);
            line(&[(6.0, 8.0), (14.0, 8.0)]);
            line(&[(6.0, 11.5), (10.8, 11.5)]);
            dot(2.9, 4.5, 1.0);
            dot(2.9, 8.0, 1.0);
            dot(2.9, 11.5, 1.0);
        }
        Icon::Settings => {
            for k in 0..8 {
                let a = k as f32 * TAU / 8.0;
                let (ca, sa) = (a.cos(), a.sin());
                p.line_segment(
                    [
                        q(8.0 + 4.6 * ca, 8.0 + 4.6 * sa),
                        q(8.0 + 6.6 * ca, 8.0 + 6.6 * sa),
                    ],
                    Stroke::new(2.2 * s, col),
                );
            }
            p.circle_stroke(q(8.0, 8.0), 4.3 * s, st);
            dot(8.0, 8.0, 1.5);
        }
        Icon::About => {
            p.circle_stroke(q(8.0, 8.0), 6.0 * s, st);
            dot(8.0, 5.3, 0.95);
            line(&[(8.0, 7.4), (8.0, 11.0)]);
        }
        Icon::Plus => {
            line(&[(8.0, 3.0), (8.0, 13.0)]);
            line(&[(3.0, 8.0), (13.0, 8.0)]);
        }
        Icon::Collapse => {
            line(&[(8.5, 4.0), (4.5, 8.0), (8.5, 12.0)]);
            line(&[(12.5, 4.0), (8.5, 8.0), (12.5, 12.0)]);
        }
        Icon::Expand => {
            line(&[(3.5, 4.0), (7.5, 8.0), (3.5, 12.0)]);
            line(&[(7.5, 4.0), (11.5, 8.0), (7.5, 12.0)]);
        }
    }
}
