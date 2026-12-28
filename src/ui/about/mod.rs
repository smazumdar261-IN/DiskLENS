//! about/mod.rs: DiskLENS Orange Liquid-Glass About page.
//! 5 tabs: Overview, What's new, System, Support, Legal.
//!
//! Conforms to DiskLENS_About_Orange_Glass_Implementation.md:
//! - Charcoal/orange liquid-glass aesthetic with ambient glow backdrops.
//! - Bento grid layout (measure-then-paint, row_height and column_fill for aligned bottoms).
//! - Exactly ONE lit card on Overview (Network requests: 0 with glow_dot and halo).
//! - Inline markdown formatting for What's new (strips ** and ` markers into formatted galleys).
//! - Zero idle repaints when settled. Full keyboard accessibility (1-5, Arrows, Esc).

#![allow(dead_code)]

use crate::ui::glass::{
    assert_content_fits, card_height, column_fill, flat_row, glass_card, glow_dot, split_cols,
    with_alpha, CARD_PAD_X, CARD_PAD_Y, GAP, ORANGE, ORANGE_LABEL, PEACH,
};
use crate::ui::layout::{fit, grey, text_w};
use crate::ui::layout_kit;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Id, Key, Modifiers, Painter, Rect, RichText, Sense,
    Stroke, TextureId, Ui,
};
use std::cell::RefCell;
use std::collections::HashSet;
use std::time::Instant;

// ═════════════════════════ Data definitions ═════════════════════════

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Ok,
    Warn,
    Bad,
    Info,
}

pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub channel: String,
    pub tagline: String,
    pub commit: String,
    pub build_date: String,
    pub rustc: String,
    pub target: String,
    pub license_spdx: String,
    pub copyright: String,
    pub maintainer: String,
    pub maintainer_role: String,
    pub urls: Urls,
    pub logo: Option<TextureId>,
}

pub struct Urls {
    pub repo: String,
    pub releases: String,
    pub issues_new: String,
    pub discussions: String,
    pub docs: String,
    pub security: String,
    pub maintainer: String,
}

pub struct SysItem {
    pub group: &'static str,
    pub label: String,
    pub value: String,
    pub level: Option<Level>,
    pub status: String,
    pub path: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Added,
    Changed,
    Fixed,
    Removed,
    Security,
}

pub struct Release {
    pub version: String,
    pub date: String,
    pub notes: Vec<(Change, String)>,
}

pub struct Dep {
    pub name: String,
    pub version: String,
    pub license: String,
}

pub struct AboutData {
    pub info: AppInfo,
    pub system: Vec<SysItem>,
    pub releases: Vec<Release>,
    pub deps: Vec<Dep>,
    pub license_text: &'static str,
    pub data_handling: Vec<(Level, String, String)>,
}

pub enum AboutEvent {
    OpenUrl(String),
    CopyText(String),
    OpenPath(String),
    ExportLogs,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    Overview,
    WhatsNew,
    System,
    Support,
    Legal,
}

pub type AboutTab = Tab;

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::Overview,
        Tab::WhatsNew,
        Tab::System,
        Tab::Support,
        Tab::Legal,
    ];

    #[allow(non_upper_case_globals)]
    pub const Product: Tab = Tab::Overview;
    #[allow(non_upper_case_globals)]
    pub const Engineering: Tab = Tab::System;
    #[allow(non_upper_case_globals)]
    pub const Ecosystem: Tab = Tab::Support;
    #[allow(non_upper_case_globals)]
    pub const License: Tab = Tab::Legal;

    pub fn label(self) -> &'static str {
        match self {
            Tab::Overview => "Overview",
            Tab::WhatsNew => "What's new",
            Tab::System => "System",
            Tab::Support => "Support",
            Tab::Legal => "Legal",
        }
    }
}

// ═════════════════════════ Status Pills & Interactive Controls ═════════════════════════

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PillKind {
    Success, // #234829, #3C7A48, #9BEAAE
    Error,   // #4C2A2A, #8A4A4A, #FFB0AC
    Warning, // #4A4420, #85792F, #EBDF92
    Orange,  // #F86102 @ 18%, #F86102 @ 50%, #FBC7A6
}

pub fn draw_pill(p: &Painter, r: Rect, text: &str, kind: PillKind) {
    let (fill, stroke_col, text_col) = match kind {
        PillKind::Success => (
            Color32::from_rgb(0x23, 0x48, 0x29),
            Color32::from_rgb(0x3C, 0x7A, 0x48),
            Color32::from_rgb(0x9B, 0xEA, 0xAE),
        ),
        PillKind::Error => (
            Color32::from_rgb(0x4C, 0x2A, 0x2A),
            Color32::from_rgb(0x8A, 0x4A, 0x4A),
            Color32::from_rgb(0xFF, 0xB0, 0xAC),
        ),
        PillKind::Warning => (
            Color32::from_rgb(0x4A, 0x44, 0x20),
            Color32::from_rgb(0x85, 0x79, 0x2F),
            Color32::from_rgb(0xEB, 0xDF, 0x92),
        ),
        PillKind::Orange => (with_alpha(ORANGE, 0.18), with_alpha(ORANGE, 0.50), PEACH),
    };
    let rad = (r.height() * 0.5).min(r.width() * 0.5);
    p.rect(r, rad, fill, Stroke::new(1.0_f32, stroke_col));
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(11.0),
        text_col,
    );
}

pub fn solid_orange_button(
    ui: &mut Ui,
    p: &Painter,
    r: Rect,
    text: &str,
    id: Id,
) -> egui::Response {
    let resp = ui
        .interact(r, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let hover = resp.hovered();
    let th = ui
        .ctx()
        .animate_bool_with_time(id.with("h"), hover || resp.has_focus(), 0.12);
    crate::ui::glass::solid_orange_button(p, r, 11.0, th);
    if resp.has_focus() {
        p.rect_stroke(r.expand(2.0), 13.0, Stroke::new(2.0_f32, PEACH));
    }
    let arrow = text.contains('↗');
    let label = text.trim_end_matches(" ↗").trim_end_matches('↗').trim();
    layout_kit::button_label(p, label, r, label, ORANGE_LABEL, arrow);
    resp
}

pub fn glass_button(ui: &mut Ui, p: &Painter, r: Rect, text: &str, id: Id) -> egui::Response {
    let resp = ui
        .interact(r, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let hover = resp.hovered();
    let fill = if hover {
        with_alpha(Color32::WHITE, 0.12)
    } else {
        with_alpha(Color32::WHITE, 0.06)
    };
    let border = if hover {
        with_alpha(Color32::WHITE, 0.24)
    } else {
        with_alpha(Color32::WHITE, 0.10)
    };
    p.rect(r, 11.0, fill, Stroke::new(1.0_f32, border));
    if resp.has_focus() {
        p.rect_stroke(r.expand(2.0), 13.0, Stroke::new(2.0_f32, PEACH));
    }
    let arrow = text.contains('↗');
    let label = text.trim_end_matches(" ↗").trim_end_matches('↗').trim();
    layout_kit::button_label(p, label, r, label, Color32::WHITE, arrow);
    resp
}

pub fn open_pill_button(ui: &mut Ui, p: &Painter, r: Rect, id: Id) -> egui::Response {
    let resp = ui
        .interact(r, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let hover = resp.hovered();
    let fill = if hover {
        with_alpha(ORANGE, 0.28)
    } else {
        with_alpha(ORANGE, 0.16)
    };
    let border = if hover {
        with_alpha(ORANGE, 0.70)
    } else {
        with_alpha(ORANGE, 0.45)
    };
    let rad = r.height() * 0.5;
    p.rect(r, rad, fill, Stroke::new(1.0_f32, border));
    if resp.has_focus() {
        p.rect_stroke(r.expand(2.0), rad + 2.0, Stroke::new(2.0_f32, PEACH));
    }
    layout_kit::button_label(p, "Open", r, "Open", PEACH, true);
    resp
}

fn render_support_action_card(
    ui: &mut Ui,
    p: &Painter,
    c: Rect,
    card_name: &str,
    eyebrow: &str,
    title: &str,
    desc: &str,
    btn_label: &str,
    solid_orange: bool,
    id: Id,
) -> egui::Response {
    let _g = layout_kit::audit::card(card_name, c, CARD_PAD_Y);
    glass_card(p, c, 18.0, false, 0.0);

    let eb_r = Rect::from_min_size(
        pos2(c.left() + CARD_PAD_X, c.top() + CARD_PAD_Y),
        vec2(c.width() - 2.0 * CARD_PAD_X, 12.0),
    );
    layout_kit::text_row_left(
        p,
        &format!("{card_name}_eb"),
        eyebrow,
        layout_kit::EYEBROW,
        grey(150),
        c.left() + CARD_PAD_X,
        eb_r,
        None,
    );

    let title_r = Rect::from_min_size(
        pos2(c.left() + CARD_PAD_X, eb_r.bottom() + 6.0),
        vec2(c.width() - 2.0 * CARD_PAD_X, 22.0),
    );
    layout_kit::text_row_left(
        p,
        &format!("{card_name}_title"),
        title,
        layout_kit::TITLE,
        Color32::WHITE,
        c.left() + CARD_PAD_X,
        title_r,
        None,
    );

    let desc_w = c.width() - 2.0 * CARD_PAD_X;
    layout_kit::text_block(
        p,
        &format!("{card_name}_desc"),
        desc,
        layout_kit::BODY,
        grey(160),
        pos2(c.left() + CARD_PAD_X, title_r.bottom() + 8.0),
        desc_w,
    );

    let has_arrow = btn_label.contains('↗');
    let btn_w = layout_kit::button_width(p, btn_label, has_arrow);
    let btn_y = c.bottom() - CARD_PAD_Y - layout_kit::BUTTON_H;
    let btn_r = Rect::from_min_size(
        pos2(c.left() + CARD_PAD_X, btn_y),
        vec2(btn_w, layout_kit::BUTTON_H),
    );

    let resp = if solid_orange {
        solid_orange_button(ui, p, btn_r, btn_label, id)
    } else {
        glass_button(ui, p, btn_r, btn_label, id)
    };

    assert_content_fits(btn_r.bottom(), c);
    resp
}

fn render_support_checklist_card(
    p: &Painter,
    c: Rect,
    card_name: &str,
    eyebrow: &str,
    title: &str,
    items: &[&str],
) {
    let _g = layout_kit::audit::card(card_name, c, CARD_PAD_Y);
    glass_card(p, c, 18.0, false, 0.0);

    let eb_r = Rect::from_min_size(
        pos2(c.left() + CARD_PAD_X, c.top() + CARD_PAD_Y),
        vec2(c.width() - 2.0 * CARD_PAD_X, 12.0),
    );
    layout_kit::text_row_left(
        p,
        &format!("{card_name}_eb"),
        eyebrow,
        layout_kit::EYEBROW,
        grey(150),
        c.left() + CARD_PAD_X,
        eb_r,
        None,
    );

    let title_r = Rect::from_min_size(
        pos2(c.left() + CARD_PAD_X, eb_r.bottom() + 6.0),
        vec2(c.width() - 2.0 * CARD_PAD_X, 22.0),
    );
    layout_kit::text_row_left(
        p,
        &format!("{card_name}_title"),
        title,
        layout_kit::TITLE,
        Color32::WHITE,
        c.left() + CARD_PAD_X,
        title_r,
        None,
    );

    let content_top = title_r.bottom() + 12.0;
    let content_bottom = c.bottom() - CARD_PAD_Y;
    let avail_h = (content_bottom - content_top).max(20.0);
    let n = items.len().max(1);
    let slot_h = avail_h / n as f32;

    let mut cur_y = content_top;
    let mut last_bottom = title_r.bottom();

    for (idx, item) in items.iter().enumerate() {
        let slot_r = Rect::from_min_size(
            pos2(c.left() + CARD_PAD_X, cur_y),
            vec2(c.width() - 2.0 * CARD_PAD_X, slot_h),
        );
        layout_kit::audit::child_rect(&format!("{card_name}_slot_{idx}"), slot_r);

        let badge_c = pos2(slot_r.left() + layout_kit::BADGE_R, slot_r.center().y);
        layout_kit::icon_badge(p, badge_c, layout_kit::Badge::Info, PEACH);

        let text_x = badge_c.x + layout_kit::BADGE_R + 12.0;
        let text_w = slot_r.right() - text_x;
        layout_kit::text_row_left(
            p,
            &format!("{card_name}_item_{idx}"),
            item,
            layout_kit::BODY,
            grey(170),
            text_x,
            slot_r,
            Some(text_w),
        );

        last_bottom = slot_r.bottom();
        cur_y += slot_h;
    }

    assert_content_fits(last_bottom, c);
}

// ═════════════════════════ Inline Markdown Parser ═════════════════════════

/// Parses markdown text containing `**bold**` and `` `code` `` into an egui LayoutJob,
/// completely stripping raw markup syntax markers.
pub fn rich_markdown_job(text: &str, default_color: Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let len = chars.len();
    let mut buf = String::new();

    let flush = |job: &mut egui::text::LayoutJob, buf: &mut String, bold: bool, code: bool| {
        if buf.is_empty() {
            return;
        }
        let (font_id, color) = if code {
            (FontId::monospace(12.0), PEACH)
        } else if bold {
            (FontId::proportional(13.0), Color32::WHITE)
        } else {
            (FontId::proportional(13.0), default_color)
        };
        job.append(
            buf,
            0.0,
            egui::TextFormat {
                font_id,
                color,
                ..Default::default()
            },
        );
        buf.clear();
    };

    while i < len {
        if i + 1 < len && chars[i] == '*' && chars[i + 1] == '*' {
            flush(&mut job, &mut buf, false, false);
            i += 2;
            let start = i;
            while i + 1 < len && !(chars[i] == '*' && chars[i + 1] == '*') {
                i += 1;
            }
            let bold_text: String = chars[start..i].iter().collect();
            job.append(
                &bold_text,
                0.0,
                egui::TextFormat {
                    font_id: FontId::proportional(13.0),
                    color: Color32::WHITE,
                    ..Default::default()
                },
            );
            if i + 1 < len {
                i += 2;
            }
        } else if chars[i] == '`' {
            flush(&mut job, &mut buf, false, false);
            i += 1;
            let start = i;
            while i < len && chars[i] != '`' {
                i += 1;
            }
            let code_text: String = chars[start..i].iter().collect();
            job.append(
                &code_text,
                0.0,
                egui::TextFormat {
                    font_id: FontId::monospace(12.0),
                    color: PEACH,
                    ..Default::default()
                },
            );
            if i < len {
                i += 1;
            }
        } else {
            buf.push(chars[i]);
            i += 1;
        }
    }
    flush(&mut job, &mut buf, false, false);
    job
}

// ═════════════════════════ AboutPage Component ═════════════════════════

pub struct AboutPage {
    pub tab: Tab,
    pub show_old: bool,
    pub open_rel: HashSet<usize>,
    pub dep_search: String,
    pub include_diag: bool,
    pub tab_switch_time: Option<Instant>,
    pub toast: Option<(String, Instant)>,
}

impl Default for AboutPage {
    fn default() -> Self {
        Self::new()
    }
}

impl AboutPage {
    pub fn new() -> Self {
        let mut open_rel = HashSet::new();
        open_rel.insert(0);
        Self {
            tab: Tab::Overview,
            show_old: false,
            open_rel,
            dep_search: String::new(),
            include_diag: true,
            tab_switch_time: Some(Instant::now()),
            toast: None,
        }
    }

    pub fn set_tab(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            self.tab_switch_time = Some(Instant::now());
        }
    }

    pub fn active_tab(&self) -> Tab {
        self.tab
    }

    pub fn ui(&mut self, ui: &mut Ui, d: &AboutData) -> Option<AboutEvent> {
        let ev = RefCell::new(None);

        // Keyboard navigation: 1-5 direct jump, Arrows cycle tabs, Esc closes
        if !ui.ctx().wants_keyboard_input() {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Num1)) {
                self.set_tab(Tab::Overview);
            } else if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Num2)) {
                self.set_tab(Tab::WhatsNew);
            } else if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Num3)) {
                self.set_tab(Tab::System);
            } else if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Num4)) {
                self.set_tab(Tab::Support);
            } else if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Num5)) {
                self.set_tab(Tab::Legal);
            } else if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) {
                let idx = Tab::ALL.iter().position(|&t| t == self.tab).unwrap_or(0);
                let next = if idx == 0 {
                    Tab::ALL.len() - 1
                } else {
                    idx - 1
                };
                self.set_tab(Tab::ALL[next]);
            } else if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) {
                let idx = Tab::ALL.iter().position(|&t| t == self.tab).unwrap_or(0);
                let next = (idx + 1) % Tab::ALL.len();
                self.set_tab(Tab::ALL[next]);
            }
        }

        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            let page_rect = ui.available_rect_before_wrap();
            let p = ui.painter().clone();

            // 1. Hero Header Card
            self.hero(ui, d, &ev);
            ui.add_space(14.0);

            // 3. Tab Capsule
            self.tab_capsule(ui);
            ui.add_space(14.0);

            // 4. Tab Content Body
            match self.tab {
                Tab::Overview => self.overview(ui, d, &ev),
                Tab::WhatsNew => self.whats_new(ui, d),
                Tab::System => self.system(ui, d, &ev),
                Tab::Support => self.support(ui, d, &ev),
                Tab::Legal => self.legal(ui, d, &ev),
            }

            ui.add_space(18.0);

            // 5. Centered Footer Line matching Main.dc.html verbatim
            let i = &d.info;
            let spdx_short = i.license_spdx.trim_end_matches("-or-later");
            let footer_text = format!(
                "{} {} · Made with ♥ by {} · {}",
                i.name, i.version, i.maintainer, spdx_short
            );
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(footer_text).size(12.0).color(grey(160)));
            });
            ui.add_space(14.0);

            // Toast overlay feedback
            if let Some((msg, time)) = &self.toast {
                if time.elapsed().as_secs_f32() < 2.0 {
                    let toast_rect = Rect::from_center_size(
                        pos2(page_rect.center().x, page_rect.bottom() - 40.0),
                        vec2(160.0, 32.0),
                    );
                    p.rect_filled(toast_rect, 16.0, Color32::from_rgb(0x1F, 0x1F, 0x1F));
                    p.rect_stroke(
                        toast_rect,
                        16.0,
                        Stroke::new(1.0_f32, with_alpha(PEACH, 0.6)),
                    );
                    p.text(
                        toast_rect.center(),
                        Align2::CENTER_CENTER,
                        msg,
                        FontId::proportional(12.5),
                        PEACH,
                    );
                } else {
                    self.toast = None;
                }
            }
        });

        ev.into_inner()
    }

    // ───────────── Hero Header Card ─────────────
    fn hero(&mut self, ui: &mut Ui, d: &AboutData, ev: &RefCell<Option<AboutEvent>>) {
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(w, 160.0), Sense::hover());
        let p = ui.painter().clone();
        let i = &d.info;

        let _guard = layout_kit::audit::card("Hero", rect, CARD_PAD_Y);

        glass_card(&p, rect, 18.0, false, 0.0);
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new("fx_focus"), rect));

        // Logo tile: 78px squircle, radius 22, orange gradient wash + 44px illuminated ring with 9px white centre dot
        let lt = Rect::from_min_size(
            pos2(rect.left() + CARD_PAD_X, rect.top() + CARD_PAD_Y),
            vec2(78.0, 78.0),
        );
        p.rect_filled(lt, 22.0, with_alpha(ORANGE, 45.0 / 255.0));
        p.rect_stroke(
            lt,
            22.0,
            Stroke::new(1.0_f32, with_alpha(ORANGE, 90.0 / 255.0)),
        );
        p.hline(
            (lt.left() + 10.0)..=(lt.right() - 10.0),
            lt.top() + 1.0,
            Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 76.0 / 255.0)),
        );
        p.circle_filled(lt.center(), 26.0, with_alpha(ORANGE, 70.0 / 255.0));
        p.circle_stroke(lt.center(), 18.0, Stroke::new(8.0_f32, ORANGE));
        p.circle_filled(lt.center(), 4.5, Color32::WHITE);

        let tx = lt.right() + 18.0;

        // Title and pills in ONE row: centred on the same row.center().y (T1, H2)
        let title_row = Rect::from_min_size(
            pos2(tx, rect.top() + CARD_PAD_Y),
            vec2(rect.right() - CARD_PAD_X - tx, 34.0),
        );
        let title_rect = layout_kit::text_row_left(
            &p,
            "hero_title",
            &i.name,
            layout_kit::HERO_TITLE,
            Color32::WHITE,
            tx,
            title_row,
            None,
        );

        let v_text = format!("v{}", i.version);
        let p1_w = layout_kit::layout(&p, &v_text, layout_kit::PILL, Color32::WHITE, None)
            .size()
            .x
            + 20.0;
        let p1_r = Rect::from_min_size(
            pos2(
                title_rect.right() + 12.0,
                title_row.center().y - layout_kit::PILL_H * 0.5,
            ),
            vec2(p1_w, layout_kit::PILL_H),
        );
        layout_kit::audit::child_rect("hero_pill_ver", p1_r);
        p.rect_filled(p1_r, layout_kit::PILL_H * 0.5, with_alpha(ORANGE, 0.18));
        p.rect_stroke(
            p1_r,
            layout_kit::PILL_H * 0.5,
            Stroke::new(1.0_f32, with_alpha(ORANGE, 0.50)),
        );
        layout_kit::text_centered(
            &p,
            "hero_pill_ver_txt",
            &v_text,
            layout_kit::PILL,
            PEACH,
            p1_r,
        );

        let p2_w = layout_kit::layout(&p, &i.channel, layout_kit::PILL, Color32::WHITE, None)
            .size()
            .x
            + 20.0;
        let p2_r = Rect::from_min_size(
            pos2(
                p1_r.right() + 8.0,
                title_row.center().y - layout_kit::PILL_H * 0.5,
            ),
            vec2(p2_w, layout_kit::PILL_H),
        );
        layout_kit::audit::child_rect("hero_pill_chan", p2_r);
        p.rect_filled(
            p2_r,
            layout_kit::PILL_H * 0.5,
            Color32::from_rgb(0x23, 0x48, 0x29),
        );
        p.rect_stroke(
            p2_r,
            layout_kit::PILL_H * 0.5,
            Stroke::new(1.0_f32, Color32::from_rgb(0x3C, 0x7A, 0x48)),
        );
        layout_kit::text_centered(
            &p,
            "hero_pill_chan_txt",
            &i.channel,
            layout_kit::PILL,
            Color32::from_rgb(0x9B, 0xEA, 0xAE),
            p2_r,
        );

        // Tagline
        let tagline_row = Rect::from_min_size(
            pos2(tx, title_row.bottom() + 2.0),
            vec2(rect.right() - CARD_PAD_X - tx, 20.0),
        );
        layout_kit::text_row_left(
            &p,
            "hero_tagline",
            &i.tagline,
            layout_kit::BODY,
            grey(210),
            tx,
            tagline_row,
            Some(rect.right() - CARD_PAD_X - tx),
        );

        // Mono metadata line
        let meta_line = format!(
            "commit {} · built {} · {} · {} · {}",
            i.commit, i.build_date, i.rustc, i.target, i.license_spdx
        );
        let meta_row = Rect::from_min_size(
            pos2(tx, tagline_row.bottom() + 1.0),
            vec2(rect.right() - CARD_PAD_X - tx, 18.0),
        );
        layout_kit::text_row_left(
            &p,
            "hero_meta",
            &meta_line,
            layout_kit::MONO,
            grey(160),
            tx,
            meta_row,
            Some(rect.right() - CARD_PAD_X - tx),
        );

        // Action Buttons Row (content-width, 34px high, bottom aligned)
        let by = rect.bottom() - CARD_PAD_Y - layout_kit::BUTTON_H;
        let mut bx = tx;

        let b1_w = layout_kit::button_width(&p, "Copy version info", false);
        let b1 = Rect::from_min_size(pos2(bx, by), vec2(b1_w, layout_kit::BUTTON_H));
        if glass_button(ui, &p, b1, "Copy version info", Id::new("hero_copy_ver")).clicked() {
            let ver_text = version_line(i);
            *ev.borrow_mut() = Some(AboutEvent::CopyText(ver_text));
            self.toast = Some(("Version info copied ✓".into(), Instant::now()));
        }
        bx += b1_w + 10.0;

        let b2_w = layout_kit::button_width(&p, "Check for updates", true);
        let b2 = Rect::from_min_size(pos2(bx, by), vec2(b2_w, layout_kit::BUTTON_H));
        if solid_orange_button(
            ui,
            &p,
            b2,
            "Check for updates ↗",
            Id::new("hero_chk_updates"),
        )
        .clicked()
        {
            *ev.borrow_mut() = Some(AboutEvent::OpenUrl(i.urls.releases.clone()));
        }
        bx += b2_w + 10.0;

        let b3_w = layout_kit::button_width(&p, "Release notes", true);
        let b3 = Rect::from_min_size(pos2(bx, by), vec2(b3_w, layout_kit::BUTTON_H));
        if glass_button(ui, &p, b3, "Release notes ↗", Id::new("hero_rel_notes")).clicked() {
            self.set_tab(Tab::WhatsNew);
        }

        assert_content_fits(by + layout_kit::BUTTON_H, rect);
    }

    // ───────────── Tab Capsule ─────────────
    fn tab_capsule(&mut self, ui: &mut Ui) {
        let p = ui.painter().clone();
        let pad = 5.0;
        let gap = 4.0;
        let tab_h = 28.0;
        let capsule_h = tab_h + 2.0 * pad;

        let widths: Vec<f32> = Tab::ALL
            .iter()
            .map(|t| {
                let g = layout_kit::layout(&p, t.label(), layout_kit::BUTTON, Color32::WHITE, None);
                g.size().x + 32.0 // label width + 2 * 16 padding (L11)
            })
            .collect();
        let total_w = widths.iter().sum::<f32>() + gap * (Tab::ALL.len() as f32 - 1.0) + 2.0 * pad;
        let capsule_w = total_w.min(ui.available_width());
        let (rect, _) = ui.allocate_exact_size(vec2(capsule_w, capsule_h), Sense::hover());
        let p = ui.painter().clone();

        let _guard = layout_kit::audit::card("Tab Capsule", rect, pad);

        // Capsule backdrop
        glass_card(&p, rect, 16.0, false, 0.0);

        let mut cur_x = rect.left() + pad;
        for (idx, &t) in Tab::ALL.iter().enumerate() {
            let tw = widths[idx];
            let r = Rect::from_min_size(pos2(cur_x, rect.top() + pad), vec2(tw, tab_h));
            cur_x += tw + gap;

            let active = self.tab == t;
            let resp = ui
                .interact(r, Id::new(("tab_capsule", idx)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);

            if active {
                layout_kit::audit::child_rect("tab_active_bg", r);
                crate::ui::glass::gradient_v_pill(
                    &p,
                    r,
                    with_alpha(ORANGE, 0.42),
                    with_alpha(ORANGE, 0.16),
                );
                p.rect_stroke(
                    r,
                    tab_h * 0.5,
                    Stroke::new(1.0_f32, with_alpha(ORANGE, 0.50)),
                );
                p.hline(
                    (r.left() + 6.0)..=(r.right() - 6.0),
                    r.top() + 1.0,
                    Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.28)),
                );
            } else if resp.hovered() {
                p.rect_filled(r, tab_h * 0.5, with_alpha(Color32::WHITE, 0.05));
            }

            if resp.has_focus() {
                p.rect_stroke(
                    r.expand(2.0),
                    tab_h * 0.5 + 2.0,
                    Stroke::new(2.0_f32, PEACH),
                );
            }

            if resp.clicked() {
                self.set_tab(t);
            }

            let text_col = if active { Color32::WHITE } else { grey(160) };
            layout_kit::text_centered(&p, t.label(), t.label(), layout_kit::BUTTON, text_col, r);
        }
    }

    // ───────────── Tab 1: Overview (2 : 1 Bento Grid) ─────────────
    fn overview(&mut self, ui: &mut Ui, d: &AboutData, ev: &RefCell<Option<AboutEvent>>) {
        let w = ui.available_width();
        let i = &d.info;

        // If viewport is wide enough (>= 860px), use 2:1 column bento grid
        if w >= 860.0 {
            let left_w = ((w - GAP) * (2.0 / 3.0)).round();
            let right_w = w - GAP - left_w;

            // Natural height measurements based on content
            let stat_h = 108.0_f32;
            let reads_h = card_height(22.0 + 12.0 + d.data_handling.len() as f32 * 48.0);
            let res_natural_h = card_height(22.0 + 10.0 + 28.0 + 6.0 + 4.0 * 42.0);
            let left_natural = stat_h + GAP + reads_h + GAP + res_natural_h;

            let maint_h = 136.0_f32;
            let ver_h = 218.0_f32;
            let sec_h = 82.0_f32;
            let disk_h = 130.0_f32;
            let priv_natural_h = 164.0_f32;
            let right_natural =
                maint_h + GAP + ver_h + GAP + sec_h + GAP + disk_h + GAP + priv_natural_h;

            let (fill_left, fill_right) = column_fill(left_natural, right_natural);
            let total_h = left_natural.max(right_natural);

            let (area, _) = ui.allocate_exact_size(vec2(w, total_h), Sense::hover());
            let p = ui.painter().clone();

            let lx = area.left();
            let mut ly = area.top();

            // ── Left Column: 1. Stat row (3 equal cards)
            let stat_rect = Rect::from_min_size(pos2(lx, ly), vec2(left_w, stat_h));
            let s_cols = split_cols(stat_rect, 3, GAP);
            layout_kit::audit::grid_row("overview stat cards", &s_cols);

            // Card 1: Network requests (THE LIT CARD)
            {
                let c1 = s_cols[0];
                let _g = layout_kit::audit::card("Network requests", c1, CARD_PAD_Y);
                glass_card(&p, c1, 18.0, true, 0.0);
                let lbl_r = Rect::from_min_size(
                    pos2(c1.left() + CARD_PAD_X, c1.top() + CARD_PAD_Y),
                    vec2(c1.width() - 2.0 * CARD_PAD_X, 16.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "stat_net_lbl",
                    "Network requests",
                    layout_kit::CAPTION,
                    grey(160),
                    c1.left() + CARD_PAD_X,
                    lbl_r,
                    None,
                );

                let num_r = Rect::from_min_size(
                    pos2(c1.left() + CARD_PAD_X, lbl_r.bottom() + 4.0),
                    vec2(40.0, 36.0),
                );
                let n_rect = layout_kit::text_row_left(
                    &p,
                    "stat_net_num",
                    "0",
                    layout_kit::NUMBER,
                    Color32::WHITE,
                    c1.left() + CARD_PAD_X,
                    num_r,
                    None,
                );
                glow_dot(&p, pos2(n_rect.right() + 14.0, n_rect.center().y), 4.0);

                let sub_r = Rect::from_min_size(
                    pos2(c1.left() + CARD_PAD_X, c1.bottom() - CARD_PAD_Y - 14.0),
                    vec2(c1.width() - 2.0 * CARD_PAD_X, 14.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "stat_net_sub",
                    "Links open only when you click",
                    layout_kit::CAPTION,
                    grey(140),
                    c1.left() + CARD_PAD_X,
                    sub_r,
                    Some(c1.width() - 2.0 * CARD_PAD_X),
                );
                assert_content_fits(sub_r.bottom(), c1);
            }

            // Card 2: Telemetry
            {
                let c2 = s_cols[1];
                let _g = layout_kit::audit::card("Telemetry", c2, CARD_PAD_Y);
                glass_card(&p, c2, 18.0, false, 0.0);
                let lbl_r = Rect::from_min_size(
                    pos2(c2.left() + CARD_PAD_X, c2.top() + CARD_PAD_Y),
                    vec2(c2.width() - 2.0 * CARD_PAD_X, 16.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "stat_tel_lbl",
                    "Telemetry",
                    layout_kit::CAPTION,
                    grey(160),
                    c2.left() + CARD_PAD_X,
                    lbl_r,
                    None,
                );

                let num_r = Rect::from_min_size(
                    pos2(c2.left() + CARD_PAD_X, lbl_r.bottom() + 4.0),
                    vec2(c2.width() - 2.0 * CARD_PAD_X, 36.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "stat_tel_num",
                    "None",
                    layout_kit::NUMBER,
                    Color32::WHITE,
                    c2.left() + CARD_PAD_X,
                    num_r,
                    None,
                );

                let sub_r = Rect::from_min_size(
                    pos2(c2.left() + CARD_PAD_X, c2.bottom() - CARD_PAD_Y - 14.0),
                    vec2(c2.width() - 2.0 * CARD_PAD_X, 14.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "stat_tel_sub",
                    "No usage data or crash reports",
                    layout_kit::CAPTION,
                    grey(140),
                    c2.left() + CARD_PAD_X,
                    sub_r,
                    Some(c2.width() - 2.0 * CARD_PAD_X),
                );
                assert_content_fits(sub_r.bottom(), c2);
            }

            // Card 3: Third-party components
            {
                let c3 = s_cols[2];
                let _g = layout_kit::audit::card("Third-party components", c3, CARD_PAD_Y);
                glass_card(&p, c3, 18.0, false, 0.0);
                let lbl_r = Rect::from_min_size(
                    pos2(c3.left() + CARD_PAD_X, c3.top() + CARD_PAD_Y),
                    vec2(c3.width() - 2.0 * CARD_PAD_X, 16.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "stat_deps_lbl",
                    "Third-party components",
                    layout_kit::CAPTION,
                    grey(160),
                    c3.left() + CARD_PAD_X,
                    lbl_r,
                    None,
                );

                let num_r = Rect::from_min_size(
                    pos2(c3.left() + CARD_PAD_X, lbl_r.bottom() + 4.0),
                    vec2(c3.width() - 2.0 * CARD_PAD_X, 36.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "stat_deps_num",
                    &d.deps.len().to_string(),
                    layout_kit::NUMBER,
                    Color32::WHITE,
                    c3.left() + CARD_PAD_X,
                    num_r,
                    None,
                );

                let sub_r = Rect::from_min_size(
                    pos2(c3.left() + CARD_PAD_X, c3.bottom() - CARD_PAD_Y - 14.0),
                    vec2(c3.width() - 2.0 * CARD_PAD_X, 14.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "stat_deps_sub",
                    "Each under its own license",
                    layout_kit::CAPTION,
                    grey(140),
                    c3.left() + CARD_PAD_X,
                    sub_r,
                    Some(c3.width() - 2.0 * CARD_PAD_X),
                );
                assert_content_fits(sub_r.bottom(), c3);
            }

            ly += stat_h + GAP;

            // ── Left Column: 2. What DiskLENS reads, writes and sends
            let data_rect = Rect::from_min_size(pos2(lx, ly), vec2(left_w, reads_h));
            {
                let _g = layout_kit::audit::card("Data Handling", data_rect, CARD_PAD_Y);
                glass_card(&p, data_rect, 18.0, false, 0.0);

                let title_r = Rect::from_min_size(
                    pos2(data_rect.left() + CARD_PAD_X, data_rect.top() + CARD_PAD_Y),
                    vec2(data_rect.width() - 2.0 * CARD_PAD_X, 22.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "dh_title",
                    "What DiskLENS reads, writes and sends",
                    layout_kit::TITLE,
                    Color32::WHITE,
                    data_rect.left() + CARD_PAD_X,
                    title_r,
                    None,
                );

                let mut ry = title_r.bottom() + 12.0;
                let mut last_bottom = title_r.bottom();
                for (idx, (lv, head, text)) in d.data_handling.iter().enumerate() {
                    let item_row = Rect::from_min_size(
                        pos2(data_rect.left() + CARD_PAD_X, ry),
                        vec2(data_rect.width() - 2.0 * CARD_PAD_X, 42.0),
                    );
                    let badge_c = pos2(item_row.left() + layout_kit::BADGE_R, item_row.center().y);

                    let (b_kind, b_col) = match *lv {
                        Level::Warn => {
                            (layout_kit::Badge::Warn, Color32::from_rgb(0xFF, 0xC6, 0x6B))
                        }
                        Level::Ok => (
                            layout_kit::Badge::Check,
                            Color32::from_rgb(0x6F, 0xD9, 0x8A),
                        ),
                        _ => (layout_kit::Badge::Info, PEACH),
                    };
                    layout_kit::icon_badge(&p, badge_c, b_kind, b_col);

                    let text_left = item_row.left() + 2.0 * layout_kit::BADGE_R + 12.0;
                    let text_w = item_row.right() - text_left;

                    let h_row =
                        Rect::from_min_size(pos2(text_left, item_row.top()), vec2(text_w, 18.0));
                    layout_kit::text_row_left(
                        &p,
                        &format!("dh_head_{idx}"),
                        head,
                        layout_kit::ITEM,
                        Color32::WHITE,
                        text_left,
                        h_row,
                        None,
                    );

                    let t_row = Rect::from_min_size(
                        pos2(text_left, h_row.bottom() + 2.0),
                        vec2(text_w, 16.0),
                    );
                    layout_kit::text_row_left(
                        &p,
                        &format!("dh_text_{idx}"),
                        text,
                        layout_kit::BODY,
                        grey(160),
                        text_left,
                        t_row,
                        Some(text_w),
                    );

                    last_bottom = t_row.bottom();
                    ry += 48.0;
                }
                assert_content_fits(last_bottom, data_rect);
            }

            ly += reads_h + GAP;

            // ── Left Column: 3. Resources flat table (absorbs fill_left)
            let res_rect =
                Rect::from_min_size(pos2(lx, ly), vec2(left_w, res_natural_h + fill_left));
            {
                let _g = layout_kit::audit::card("Resources", res_rect, CARD_PAD_Y);
                glass_card(&p, res_rect, 18.0, false, 0.0);

                let title_r = Rect::from_min_size(
                    pos2(res_rect.left() + CARD_PAD_X, res_rect.top() + CARD_PAD_Y),
                    vec2(res_rect.width() - 2.0 * CARD_PAD_X, 22.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "res_title",
                    "Resources",
                    layout_kit::TITLE,
                    Color32::WHITE,
                    res_rect.left() + CARD_PAD_X,
                    title_r,
                    None,
                );

                let hd_rect = Rect::from_min_size(
                    pos2(res_rect.left() + CARD_PAD_X, title_r.bottom() + 10.0),
                    vec2(res_rect.width() - 2.0 * CARD_PAD_X, 28.0),
                );
                layout_kit::audit::child_rect("res_hd_bg", hd_rect);
                flat_row(&p, hd_rect, true, 0.0);
                layout_kit::text_row_left(
                    &p,
                    "res_hd_name",
                    "Name",
                    layout_kit::CAPTION,
                    grey(160),
                    hd_rect.left() + 12.0,
                    hd_rect,
                    None,
                );
                layout_kit::text_row_left(
                    &p,
                    "res_hd_addr",
                    "Address",
                    layout_kit::CAPTION,
                    grey(160),
                    hd_rect.left() + 160.0,
                    hd_rect,
                    None,
                );

                let items = [
                    (
                        "Documentation",
                        "github.com/smazumdar261-IN/DiskLENS#readme",
                        &i.urls.docs,
                    ),
                    (
                        "Source code",
                        "github.com/smazumdar261-IN/DiskLENS",
                        &i.urls.repo,
                    ),
                    (
                        "Discussions",
                        "github.com/smazumdar261-IN/DiskLENS/discussions",
                        &i.urls.discussions,
                    ),
                    (
                        "Report a problem",
                        "github.com/smazumdar261-IN/DiskLENS/issues/new",
                        &i.urls.issues_new,
                    ),
                ];
                let mut ty = hd_rect.bottom() + 6.0;
                let mut last_bottom = hd_rect.bottom();
                for (idx, (label, addr_display, url)) in items.iter().enumerate() {
                    let row_r = Rect::from_min_size(
                        pos2(res_rect.left() + CARD_PAD_X, ty),
                        vec2(res_rect.width() - 2.0 * CARD_PAD_X, 36.0),
                    );
                    layout_kit::audit::child_rect(&format!("res_row_bg_{idx}"), row_r);
                    flat_row(&p, row_r, false, 0.0);

                    layout_kit::text_row_left(
                        &p,
                        &format!("res_name_{idx}"),
                        *label,
                        layout_kit::ITEM,
                        Color32::WHITE,
                        row_r.left() + 12.0,
                        row_r,
                        None,
                    );

                    let btn_w = 68.0;
                    let btn_r = Rect::from_min_size(
                        pos2(row_r.right() - btn_w - 6.0, row_r.center().y - 12.0),
                        vec2(btn_w, 24.0),
                    );
                    let addr_max_w = (btn_r.left() - (row_r.left() + 160.0) - 12.0).max(60.0);
                    layout_kit::text_row_left(
                        &p,
                        &format!("res_addr_{idx}"),
                        addr_display,
                        layout_kit::MONO,
                        grey(150),
                        row_r.left() + 160.0,
                        row_r,
                        Some(addr_max_w),
                    );

                    if open_pill_button(ui, &p, btn_r, Id::new(("res_open", idx))).clicked() {
                        *ev.borrow_mut() = Some(AboutEvent::OpenUrl((*url).clone()));
                    }
                    last_bottom = row_r.bottom();
                    ty += 42.0;
                }
                assert_content_fits(last_bottom, res_rect);
            }

            // ── Right Column
            let rx = lx + left_w + GAP;
            let mut r_cur_y = area.top();

            // 1. Maintainer card (brighter glass .me, circular avatar)
            let maint_rect = Rect::from_min_size(pos2(rx, r_cur_y), vec2(right_w, maint_h));
            {
                let _g = layout_kit::audit::card("Maintainer", maint_rect, CARD_PAD_Y);
                glass_card(&p, maint_rect, 18.0, false, 0.0);

                let eb_r = Rect::from_min_size(
                    pos2(
                        maint_rect.left() + CARD_PAD_X,
                        maint_rect.top() + CARD_PAD_Y,
                    ),
                    vec2(maint_rect.width() - 2.0 * CARD_PAD_X, 14.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "maint_eyebrow",
                    "MAINTAINER",
                    layout_kit::EYEBROW,
                    grey(150),
                    maint_rect.left() + CARD_PAD_X,
                    eb_r,
                    None,
                );

                let av_c = pos2(
                    maint_rect.left() + CARD_PAD_X + 22.0,
                    eb_r.bottom() + 10.0 + 22.0,
                );
                p.circle_filled(av_c, 22.0, with_alpha(ORANGE, 0.25));
                p.circle_stroke(av_c, 22.0, Stroke::new(1.0_f32, with_alpha(PEACH, 0.6)));
                layout_kit::text_centered(
                    &p,
                    "maint_av_txt",
                    "S",
                    layout_kit::TITLE,
                    Color32::WHITE,
                    Rect::from_center_size(av_c, vec2(30.0, 30.0)),
                );

                let text_x = av_c.x + 22.0 + 14.0;
                let text_w = maint_rect.right() - CARD_PAD_X - text_x;
                let name_r = Rect::from_min_size(pos2(text_x, av_c.y - 18.0), vec2(text_w, 20.0));
                layout_kit::text_row_left(
                    &p,
                    "maint_name",
                    &i.maintainer,
                    layout_kit::TITLE,
                    Color32::WHITE,
                    text_x,
                    name_r,
                    None,
                );

                let role_r = Rect::from_min_size(pos2(text_x, av_c.y + 2.0), vec2(text_w, 16.0));
                layout_kit::text_row_left(
                    &p,
                    "maint_role",
                    &i.maintainer_role,
                    layout_kit::CAPTION,
                    grey(160),
                    text_x,
                    role_r,
                    None,
                );

                let prof_btn_w = layout_kit::button_width(&p, "GitHub profile", true);
                let prof_btn = Rect::from_min_size(
                    pos2(
                        maint_rect.left() + CARD_PAD_X,
                        maint_rect.bottom() - CARD_PAD_Y - 28.0,
                    ),
                    vec2(prof_btn_w, 28.0),
                );
                if glass_button(ui, &p, prof_btn, "GitHub profile ↗", Id::new("maint_prof"))
                    .clicked()
                {
                    *ev.borrow_mut() = Some(AboutEvent::OpenUrl(i.urls.maintainer.clone()));
                }

                let user_r = Rect::from_min_size(
                    pos2(prof_btn.right() + 10.0, prof_btn.top()),
                    vec2(
                        maint_rect.right() - CARD_PAD_X - prof_btn.right() - 10.0,
                        28.0,
                    ),
                );
                layout_kit::text_row_right(
                    &p,
                    "maint_user",
                    "smazumdar261-IN",
                    layout_kit::MONO,
                    grey(160),
                    maint_rect.right() - CARD_PAD_X,
                    user_r,
                );
                assert_content_fits(prof_btn.bottom(), maint_rect);
            }

            r_cur_y += maint_h + GAP;

            // 2. Version card
            let ver_rect = Rect::from_min_size(pos2(rx, r_cur_y), vec2(right_w, ver_h));
            {
                let _g = layout_kit::audit::card("Version", ver_rect, CARD_PAD_Y);
                glass_card(&p, ver_rect, 18.0, false, 0.0);

                let eb_r = Rect::from_min_size(
                    pos2(ver_rect.left() + CARD_PAD_X, ver_rect.top() + CARD_PAD_Y),
                    vec2(ver_rect.width() - 2.0 * CARD_PAD_X, 14.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "ver_eb",
                    "VERSION",
                    layout_kit::EYEBROW,
                    grey(150),
                    ver_rect.left() + CARD_PAD_X,
                    eb_r,
                    None,
                );

                let ver_title_r = Rect::from_min_size(
                    pos2(ver_rect.left() + CARD_PAD_X, eb_r.bottom() + 2.0),
                    vec2(ver_rect.width() - 2.0 * CARD_PAD_X, 26.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "ver_num",
                    &i.version,
                    layout_kit::TITLE,
                    Color32::WHITE,
                    ver_rect.left() + CARD_PAD_X,
                    ver_title_r,
                    None,
                );

                let meta_r = Rect::from_min_size(
                    pos2(ver_rect.left() + CARD_PAD_X, ver_title_r.bottom() + 1.0),
                    vec2(ver_rect.width() - 2.0 * CARD_PAD_X, 16.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "ver_meta",
                    &format!("build {} · {}", i.commit, i.build_date),
                    layout_kit::CAPTION,
                    grey(150),
                    ver_rect.left() + CARD_PAD_X,
                    meta_r,
                    None,
                );

                let ver_items: [(&'static str, &str); 4] = [
                    ("Toolchain", i.rustc.as_str()),
                    ("Target", i.target.as_str()),
                    ("Engine", "Rust / egui"),
                    ("License", i.license_spdx.as_str()),
                ];
                let mut vy = meta_r.bottom() + 10.0;
                let mut last_bottom = meta_r.bottom();
                for (idx, (k, v)) in ver_items.iter().enumerate() {
                    let slot_r = Rect::from_min_size(
                        pos2(ver_rect.left() + CARD_PAD_X, vy),
                        vec2(ver_rect.width() - 2.0 * CARD_PAD_X, 28.0),
                    );
                    layout_kit::audit::child_rect(&format!("ver_slot_{idx}"), slot_r);
                    let row_r = Rect::from_min_size(
                        pos2(slot_r.left(), slot_r.center().y - 10.0),
                        vec2(slot_r.width(), 20.0),
                    );

                    layout_kit::text_row_left(
                        &p,
                        &format!("ver_k_{idx}"),
                        k,
                        layout_kit::CAPTION,
                        grey(150),
                        row_r.left(),
                        row_r,
                        None,
                    );
                    let fit_v = fit(&p, v, FontId::monospace(11.5), right_w - 130.0);
                    layout_kit::text_row_left(
                        &p,
                        &format!("ver_v_{idx}"),
                        &fit_v,
                        layout_kit::MONO,
                        Color32::WHITE,
                        row_r.left() + 90.0,
                        row_r,
                        Some(right_w - 130.0),
                    );
                    last_bottom = slot_r.bottom();
                    vy += 28.0;
                }
                assert_content_fits(last_bottom, ver_rect);
            }

            r_cur_y += ver_h + GAP;

            // 3. Security row card (vertically centred 3-line block)
            let sec_rect = Rect::from_min_size(pos2(rx, r_cur_y), vec2(right_w, sec_h));
            {
                let _g = layout_kit::audit::card("Security", sec_rect, CARD_PAD_Y);
                glass_card(&p, sec_rect, 14.0, false, 0.0);

                let sec_block_y = sec_rect.center().y - 25.0;
                let eb_r = Rect::from_min_size(
                    pos2(sec_rect.left() + CARD_PAD_X, sec_block_y),
                    vec2(sec_rect.width() - 2.0 * CARD_PAD_X - 30.0, 12.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "sec_eb",
                    "SECURITY",
                    layout_kit::EYEBROW,
                    grey(150),
                    sec_rect.left() + CARD_PAD_X,
                    eb_r,
                    None,
                );

                let title_r = Rect::from_min_size(
                    pos2(sec_rect.left() + CARD_PAD_X, eb_r.bottom() + 4.0),
                    vec2(sec_rect.width() - 2.0 * CARD_PAD_X - 30.0, 18.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "sec_title",
                    "Security policy",
                    layout_kit::ITEM,
                    Color32::WHITE,
                    sec_rect.left() + CARD_PAD_X,
                    title_r,
                    None,
                );

                let sub_r = Rect::from_min_size(
                    pos2(sec_rect.left() + CARD_PAD_X, title_r.bottom() + 2.0),
                    vec2(sec_rect.width() - 2.0 * CARD_PAD_X - 30.0, 14.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "sec_sub",
                    "Report vulnerabilities privately",
                    layout_kit::CAPTION,
                    grey(150),
                    sec_rect.left() + CARD_PAD_X,
                    sub_r,
                    None,
                );

                layout_kit::icon_arrow_ne(
                    &p,
                    pos2(sec_rect.right() - CARD_PAD_X - 5.0, sec_rect.center().y),
                    10.0,
                    grey(150),
                );

                let s_btn = ui
                    .interact(sec_rect, Id::new("sec_row_click"), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if s_btn.clicked() {
                    *ev.borrow_mut() = Some(AboutEvent::OpenUrl(i.urls.security.clone()));
                }
                assert_content_fits(sub_r.bottom(), sec_rect);
            }

            r_cur_y += sec_h + GAP;

            // 4. Stored on your disk
            let disk_rect = Rect::from_min_size(pos2(rx, r_cur_y), vec2(right_w, disk_h));
            {
                let _g = layout_kit::audit::card("Stored on your disk", disk_rect, CARD_PAD_Y);
                glass_card(&p, disk_rect, 18.0, false, 0.0);

                let eb_r = Rect::from_min_size(
                    pos2(disk_rect.left() + CARD_PAD_X, disk_rect.top() + CARD_PAD_Y),
                    vec2(disk_rect.width() - 2.0 * CARD_PAD_X, 14.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "disk_eb",
                    "STORED ON YOUR DISK",
                    layout_kit::EYEBROW,
                    grey(150),
                    disk_rect.left() + CARD_PAD_X,
                    eb_r,
                    None,
                );

                let home = std::env::var("HOME").unwrap_or_else(|_| "/home/user".into());
                let settings_path = format!("{home}/.config/disklens/settings.json");
                let logs_path = format!("{home}/.local/share/disklens");
                let locs = [
                    ("Settings", "~/.config/disklens", settings_path.as_str()),
                    ("Logs", "~/.local/share/disklens", logs_path.as_str()),
                ];
                let mut dy = eb_r.bottom() + 8.0;
                let mut last_bottom = eb_r.bottom();
                for (idx, (l_name, l_disp, l_path)) in locs.iter().enumerate() {
                    let row_r = Rect::from_min_size(
                        pos2(disk_rect.left() + CARD_PAD_X, dy),
                        vec2(disk_rect.width() - 2.0 * CARD_PAD_X, 32.0),
                    );
                    layout_kit::audit::child_rect(&format!("disk_row_bg_{idx}"), row_r);
                    flat_row(&p, row_r, false, 0.0);

                    layout_kit::text_row_left(
                        &p,
                        &format!("disk_name_{idx}"),
                        *l_name,
                        layout_kit::ITEM,
                        grey(160),
                        row_r.left() + 10.0,
                        row_r,
                        None,
                    );

                    let op_w = 64.0;
                    let op = Rect::from_min_size(
                        pos2(row_r.right() - op_w - 6.0, row_r.center().y - 11.0),
                        vec2(op_w, 22.0),
                    );
                    let path_max_w = (op.left() - (row_r.left() + 80.0) - 8.0).max(40.0);
                    layout_kit::text_row_left(
                        &p,
                        &format!("disk_path_{idx}"),
                        l_disp,
                        layout_kit::MONO,
                        Color32::WHITE,
                        row_r.left() + 80.0,
                        row_r,
                        Some(path_max_w),
                    );

                    if open_pill_button(ui, &p, op, Id::new(("disk_open", idx))).clicked() {
                        *ev.borrow_mut() = Some(AboutEvent::OpenPath((*l_path).to_string()));
                    }
                    last_bottom = row_r.bottom();
                    dy += 38.0;
                }
                assert_content_fits(last_bottom, disk_rect);
            }

            r_cur_y += disk_h + GAP;

            // 5. Privacy at a glance (absorbs fill_right to end at exact same bottom Y!)
            let priv_rect = Rect::from_min_size(
                pos2(rx, r_cur_y),
                vec2(right_w, priv_natural_h + fill_right),
            );
            {
                let _g = layout_kit::audit::card("Privacy at a glance", priv_rect, CARD_PAD_Y);
                glass_card(&p, priv_rect, 18.0, false, 0.0);

                let eb_r = Rect::from_min_size(
                    pos2(priv_rect.left() + CARD_PAD_X, priv_rect.top() + CARD_PAD_Y),
                    vec2(priv_rect.width() - 2.0 * CARD_PAD_X, 14.0),
                );
                layout_kit::text_row_left(
                    &p,
                    "priv_eb",
                    "PRIVACY AT A GLANCE",
                    layout_kit::EYEBROW,
                    grey(150),
                    priv_rect.left() + CARD_PAD_X,
                    eb_r,
                    None,
                );

                let priv_items = [
                    ("Network requests", "None", layout_kit::PillKind::Ok),
                    ("Telemetry", "None", layout_kit::PillKind::Ok),
                    ("Deletions", "Confirm first", layout_kit::PillKind::Orange),
                ];
                let mut py = eb_r.bottom() + 8.0;
                let mut last_bottom = eb_r.bottom();
                for (idx, (p_label, p_val, p_kind)) in priv_items.iter().enumerate() {
                    let row_r = Rect::from_min_size(
                        pos2(priv_rect.left() + CARD_PAD_X, py),
                        vec2(priv_rect.width() - 2.0 * CARD_PAD_X, 30.0),
                    );
                    layout_kit::audit::child_rect(&format!("priv_row_bg_{idx}"), row_r);
                    flat_row(&p, row_r, false, 0.0);

                    layout_kit::text_row_left(
                        &p,
                        &format!("priv_lbl_{idx}"),
                        p_label,
                        layout_kit::ITEM,
                        grey(170),
                        row_r.left() + 10.0,
                        row_r,
                        None,
                    );
                    layout_kit::pill(
                        &p,
                        &format!("priv_pill_{idx}"),
                        row_r,
                        row_r.right() - 8.0,
                        *p_kind,
                        p_val,
                    );
                    last_bottom = row_r.bottom();
                    py += 36.0;
                }
                assert_content_fits(last_bottom, priv_rect);
            }
        } else {
            // Narrow viewport: single-column vertical stack
            ui.vertical(|ui| {
                ui.label(RichText::new("Overview").size(18.0).color(Color32::WHITE));
                for (lv, head, text) in &d.data_handling {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            let dot = if *lv == Level::Warn { "⚠" } else { "✓" };
                            ui.label(RichText::new(dot).color(if *lv == Level::Warn {
                                Color32::from_rgb(0xFF, 0xC6, 0x6B)
                            } else {
                                Color32::from_rgb(0x6F, 0xD9, 0x8A)
                            }));
                            ui.label(RichText::new(head).strong().color(Color32::WHITE));
                        });
                        ui.label(RichText::new(text).size(12.0).color(grey(170)));
                    });
                }
            });
        }
    }

    // ───────────── Tab 2: What's new ─────────────
    fn whats_new(&mut self, ui: &mut Ui, d: &AboutData) {
        let w = ui.available_width();
        let p = ui.painter().clone();

        if d.releases.is_empty() {
            let card_h = card_height(20.0);
            let (r, _) = ui.allocate_exact_size(vec2(w, card_h), Sense::hover());
            let _g = layout_kit::audit::card("Empty releases", r, CARD_PAD_Y);
            glass_card(&p, r, 18.0, false, 0.0);
            layout_kit::text_centered(
                &p,
                "no_rel",
                "No release notes bundled with this build",
                layout_kit::BODY,
                grey(150),
                r,
            );
            assert_content_fits(r.center().y + 10.0, r);
            return;
        }

        let shown = if self.show_old {
            d.releases.len()
        } else {
            d.releases.len().min(4)
        };
        let shown_releases: Vec<&Release> = d.releases.iter().take(shown).collect();

        // Precompute heights for all shown release cards
        let pill_w = 76.0_f32;
        let text_indent = CARD_PAD_X + pill_w + 12.0;
        let text_max_w = (w - text_indent - CARD_PAD_X)
            .min(layout_kit::MAX_LINE_W)
            .max(100.0);

        let mut card_heights = Vec::with_capacity(shown_releases.len());
        for rel in &shown_releases {
            let mut entries_h = 0.0_f32;
            for (_, text) in &rel.notes {
                let mut job = rich_markdown_job(text, grey(200));
                job.wrap.max_width = text_max_w;
                let g = p.layout_job(job);
                let entry_h = g.size().y.max(22.0);
                entries_h += entry_h.max(22.0) + 8.0;
            }
            let content_h = if rel.notes.is_empty() {
                24.0
            } else {
                24.0 + 14.0 + entries_h - 8.0
            };
            card_heights.push(card_height(content_h));
        }

        let total_h: f32 = card_heights.iter().sum::<f32>()
            + (shown_releases.len().saturating_sub(1)) as f32 * GAP;
        let (area, _) = ui.allocate_exact_size(vec2(w, total_h), Sense::hover());

        let mut cur_y = area.top();
        let mut prev_rect: Option<Rect> = None;

        for (idx, rel) in shown_releases.iter().enumerate() {
            let ch = card_heights[idx];
            let r = Rect::from_min_size(pos2(area.left(), cur_y), vec2(w, ch));

            if let Some(prev) = prev_rect {
                layout_kit::audit::gap(&format!("rel_gap_{idx}"), prev, r, false);
            }
            prev_rect = Some(r);

            let card_name = format!("Release v{}", rel.version);
            let _g = layout_kit::audit::card(&card_name, r, CARD_PAD_Y);
            glass_card(&p, r, 18.0, false, 0.0);

            // Header row: version TITLE, [LATEST] pill (if latest), date - 8px apart on same line
            let head_r = Rect::from_min_size(
                pos2(r.left() + CARD_PAD_X, r.top() + CARD_PAD_Y),
                vec2(r.width() - 2.0 * CARD_PAD_X, 24.0),
            );

            let ver_label = format!("v{}", rel.version);
            let v_rect = layout_kit::text_row_left(
                &p,
                &format!("ver_{idx}"),
                &ver_label,
                layout_kit::TITLE,
                Color32::WHITE,
                head_r.left(),
                head_r,
                None,
            );

            let is_latest = idx == 0;
            let next_x = if is_latest {
                let pw = layout_kit::layout(&p, "LATEST", layout_kit::PILL, Color32::WHITE, None)
                    .size()
                    .x
                    + 20.0;
                let lp = layout_kit::pill(
                    &p,
                    &format!("latest_{idx}"),
                    head_r,
                    v_rect.right() + 8.0 + pw,
                    layout_kit::PillKind::Ok,
                    "LATEST",
                );
                lp.right() + 8.0
            } else {
                v_rect.right() + 8.0
            };

            layout_kit::text_row_left(
                &p,
                &format!("date_{idx}"),
                &rel.date,
                layout_kit::CAPTION,
                grey(150),
                next_x,
                head_r,
                None,
            );

            // Notes list
            let mut ny = head_r.bottom() + 14.0;
            let mut last_bottom = head_r.bottom();

            for (n_idx, (kind, note_text)) in rel.notes.iter().enumerate() {
                let mut job = rich_markdown_job(note_text, grey(200));
                job.wrap.max_width = text_max_w;
                let g = p.layout_job(job);
                let entry_h = g.size().y.max(22.0);

                let (pill_label, pill_kind) = match kind {
                    Change::Added => ("ADDED", layout_kit::PillKind::Ok),
                    Change::Fixed => ("FIXED", layout_kit::PillKind::Warn),
                    Change::Security => ("SECURITY", layout_kit::PillKind::Orange),
                    _ => ("CHANGED", layout_kit::PillKind::Orange),
                };
                let pw = layout_kit::layout(&p, pill_label, layout_kit::PILL, Color32::WHITE, None)
                    .size()
                    .x
                    + 20.0;

                let first_line_slot =
                    Rect::from_min_size(pos2(r.left() + CARD_PAD_X, ny), vec2(pill_w, 22.0));
                layout_kit::pill(
                    &p,
                    &format!("note_pill_{idx}_{n_idx}"),
                    first_line_slot,
                    r.left() + CARD_PAD_X + pw,
                    pill_kind,
                    pill_label,
                );

                p.galley(pos2(r.left() + text_indent, ny), g, grey(200));

                last_bottom = ny + entry_h;
                ny += entry_h.max(22.0) + 8.0;
            }

            assert_content_fits(last_bottom, r);
            cur_y += ch + GAP;
        }
    }

    // ───────────── Tab 3: System (Action Row + 2 × 2 Grid) ─────────────
    fn system(&mut self, ui: &mut Ui, d: &AboutData, ev: &RefCell<Option<AboutEvent>>) {
        let w = ui.available_width();

        // 2 × 2 Grid items
        let app_items: Vec<&SysItem> = d
            .system
            .iter()
            .filter(|x| x.group == "Application")
            .collect();
        let rt_items: Vec<&SysItem> = d.system.iter().filter(|x| x.group == "Runtime").collect();
        let tool_items: Vec<&SysItem> = d.system.iter().filter(|x| x.group == "Tools").collect();
        let loc_items: Vec<&SysItem> = d.system.iter().filter(|x| x.group == "Locations").collect();

        let header_h = 22.0 + 12.0; // TITLE height + space to first row
        let r1_items_n = app_items.len().max(rt_items.len());
        let r1_h = card_height(header_h + r1_items_n as f32 * 32.0).max(200.0);

        let r2_items_n = tool_items.len().max(loc_items.len());
        let r2_h = card_height(header_h + r2_items_n as f32 * 36.0).max(170.0);

        let action_h = 32.0;
        let total_h = action_h + GAP + r1_h + GAP + r2_h;

        let (area, _) = ui.allocate_exact_size(vec2(w, total_h), Sense::hover());
        let p = ui.painter().clone();

        // Action row: Copy diagnostic report (solid orange) + right hint
        let action_r = Rect::from_min_size(area.left_top(), vec2(w, action_h));
        let btn_w = layout_kit::button_width(&p, "Copy diagnostic report", false);
        let btn_r = Rect::from_min_size(
            pos2(action_r.left(), action_r.center().y - 16.0),
            vec2(btn_w, 32.0),
        );
        if solid_orange_button(
            ui,
            &p,
            btn_r,
            "Copy diagnostic report",
            Id::new("sys_copy_diag"),
        )
        .clicked()
        {
            let report = diagnostics(d);
            *ev.borrow_mut() = Some(AboutEvent::CopyText(report));
            self.toast = Some(("Diagnostic report copied ✓".into(), Instant::now()));
        }
        layout_kit::text_row_right(
            &p,
            "sys_hint",
            "Click any value to copy it.",
            layout_kit::CAPTION,
            grey(140),
            action_r.right(),
            action_r,
        );

        // Row 1: Application | Runtime
        let r1_top = action_r.bottom() + GAP;
        let r1_rect = Rect::from_min_size(pos2(area.left(), r1_top), vec2(w, r1_h));
        let r1_cols = split_cols(r1_rect, 2, GAP);
        let app_rect = r1_cols[0];
        let rt_rect = r1_cols[1];
        layout_kit::audit::grid_row("system row 1", &[app_rect, rt_rect]);

        self.render_sys_list(ui, &p, app_rect, "Application", &app_items, ev, "sys_app");
        self.render_sys_list(ui, &p, rt_rect, "Runtime", &rt_items, ev, "sys_rt");

        // Row 2: Tools | Locations
        let r2_top = r1_rect.bottom() + GAP;
        let r2_rect = Rect::from_min_size(pos2(area.left(), r2_top), vec2(w, r2_h));
        let r2_cols = split_cols(r2_rect, 2, GAP);
        let tools_rect = r2_cols[0];
        let locs_rect = r2_cols[1];
        layout_kit::audit::grid_row("system row 2", &[tools_rect, locs_rect]);
        layout_kit::audit::gap("system rows", app_rect, tools_rect, false);

        self.render_sys_list(ui, &p, tools_rect, "Tools", &tool_items, ev, "sys_tools");
        self.render_sys_list(ui, &p, locs_rect, "Locations", &loc_items, ev, "sys_locs");
    }

    fn render_sys_list(
        &mut self,
        ui: &mut Ui,
        p: &Painter,
        rect: Rect,
        title: &str,
        items: &[&SysItem],
        ev: &RefCell<Option<AboutEvent>>,
        prefix: &str,
    ) {
        let _g = layout_kit::audit::card(title, rect, CARD_PAD_Y);
        glass_card(p, rect, 18.0, false, 0.0);

        let title_r = Rect::from_min_size(
            pos2(rect.left() + CARD_PAD_X, rect.top() + CARD_PAD_Y),
            vec2(rect.width() - 2.0 * CARD_PAD_X, 22.0),
        );
        layout_kit::text_row_left(
            p,
            &format!("{prefix}_title"),
            title,
            layout_kit::TITLE,
            Color32::WHITE,
            rect.left() + CARD_PAD_X,
            title_r,
            None,
        );

        let content_top = title_r.bottom() + 12.0;
        let content_bottom = rect.bottom() - CARD_PAD_Y;
        let avail_h = (content_bottom - content_top).max(20.0);
        let n = items.len().max(1);
        let slot_h = avail_h / n as f32;

        let mut cur_y = content_top;
        let mut last_bottom = title_r.bottom();

        for (idx, item) in items.iter().enumerate() {
            let slot_r = Rect::from_min_size(
                pos2(rect.left() + CARD_PAD_X, cur_y),
                vec2(rect.width() - 2.0 * CARD_PAD_X, slot_h),
            );
            layout_kit::audit::child_rect(&format!("{prefix}_slot_{idx}"), slot_r);

            let row_h = slot_h.min(26.0);
            let row_r = Rect::from_min_size(
                pos2(slot_r.left(), slot_r.center().y - row_h * 0.5),
                vec2(slot_r.width(), row_h),
            );

            let resp = ui
                .interact(slot_r, Id::new((prefix, idx)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                *ev.borrow_mut() = Some(AboutEvent::CopyText(item.value.clone()));
                self.toast = Some((format!("Copied {}", item.label), Instant::now()));
            }

            let lbl_w = 130.0;
            layout_kit::text_row_left(
                p,
                &format!("{prefix}_lbl_{idx}"),
                &item.label,
                layout_kit::CAPTION,
                grey(160),
                row_r.left(),
                row_r,
                Some(lbl_w),
            );

            let val_x = row_r.left() + 130.0;
            let right_bound = if let Some(lv) = item.level {
                let kind = match lv {
                    Level::Ok => layout_kit::PillKind::Ok,
                    Level::Bad => layout_kit::PillKind::Err,
                    Level::Warn => layout_kit::PillKind::Warn,
                    Level::Info => layout_kit::PillKind::Orange,
                };
                let pr = layout_kit::pill(
                    p,
                    &format!("{prefix}_pill_{idx}"),
                    row_r,
                    row_r.right(),
                    kind,
                    &item.status,
                );
                pr.left() - 8.0
            } else if item.path {
                let op_w = 64.0;
                let op = Rect::from_min_size(
                    pos2(row_r.right() - op_w, row_r.center().y - 11.0),
                    vec2(op_w, 22.0),
                );
                if open_pill_button(ui, p, op, Id::new((prefix, "open", idx))).clicked() {
                    *ev.borrow_mut() = Some(AboutEvent::OpenPath(item.value.clone()));
                }
                op.left() - 8.0
            } else {
                row_r.right()
            };

            let val_w = (right_bound - val_x - 6.0).max(40.0);
            let fit_val = fit(p, &item.value, FontId::monospace(11.5), val_w);
            layout_kit::text_row_left(
                p,
                &format!("{prefix}_val_{idx}"),
                &fit_val,
                layout_kit::MONO,
                Color32::WHITE,
                val_x,
                row_r,
                Some(val_w),
            );

            last_bottom = slot_r.bottom();
            cur_y += slot_h;
        }

        assert_content_fits(last_bottom, rect);
    }

    // ───────────── Tab 4: Support (3 × 2 Grid with Pinned Bottoms) ─────────────
    fn support(&mut self, ui: &mut Ui, d: &AboutData, ev: &RefCell<Option<AboutEvent>>) {
        let w = ui.available_width();
        let i = &d.info;
        let p = ui.painter().clone();

        let cols_n = if w >= 700.0 { 3 } else { 1 };
        let card_h = 184.0_f32;

        if cols_n == 3 {
            let total_h = card_h + GAP + card_h;
            let (area, _) = ui.allocate_exact_size(vec2(w, total_h), Sense::hover());

            let r1_rect = Rect::from_min_size(area.left_top(), vec2(w, card_h));
            let r1_cols = split_cols(r1_rect, 3, GAP);
            layout_kit::audit::grid_row("support row 1", &r1_cols);

            let r2_top = r1_rect.bottom() + GAP;
            let r2_rect = Rect::from_min_size(pos2(area.left(), r2_top), vec2(w, card_h));
            let r2_cols = split_cols(r2_rect, 3, GAP);
            layout_kit::audit::grid_row("support row 2", &r2_cols);
            layout_kit::audit::gap("support rows", r1_cols[0], r2_cols[0], false);

            // Row 1: Problems | Ideas | Learn
            if render_support_action_card(
                ui,
                &p,
                r1_cols[0],
                "Report a problem",
                "PROBLEMS",
                "Report a problem",
                "Opens an issue template on GitHub pre-filled with diagnostic info.",
                "Open issue form ↗",
                true,
                Id::new("sup_issue"),
            )
            .clicked()
            {
                let body = format!("**What happened?**\n\n\n**Steps to reproduce**\n1. \n\n<details><summary>System info</summary>\n\n```\n{}\n```\n</details>\n", diagnostics(d));
                let url = format!(
                    "{}?title=[Bug]%20&body={}",
                    i.urls.issues_new,
                    url_encode(&body)
                );
                *ev.borrow_mut() = Some(AboutEvent::OpenUrl(url));
            }

            if render_support_action_card(
                ui,
                &p,
                r1_cols[1],
                "Request a feature",
                "IDEAS",
                "Request a feature",
                "Discussions is the right place for ideas, feedback, and questions.",
                "Open Discussions ↗",
                false,
                Id::new("sup_disc"),
            )
            .clicked()
            {
                *ev.borrow_mut() = Some(AboutEvent::OpenUrl(i.urls.discussions.clone()));
            }

            if render_support_action_card(
                ui,
                &p,
                r1_cols[2],
                "Documentation",
                "LEARN",
                "Documentation",
                "Guides, architecture notes, and local storage safety guarantees.",
                "Open documentation ↗",
                false,
                Id::new("sup_docs"),
            )
            .clicked()
            {
                *ev.borrow_mut() = Some(AboutEvent::OpenUrl(i.urls.docs.clone()));
            }

            // Row 2: Security | Diagnostics | Checklist
            if render_support_action_card(
                ui,
                &p,
                r2_cols[0],
                "Report privately",
                "SECURITY",
                "Report privately",
                "Please report security concerns privately per our disclosure policy.",
                "Read security policy ↗",
                false,
                Id::new("sup_sec"),
            )
            .clicked()
            {
                *ev.borrow_mut() = Some(AboutEvent::OpenUrl(i.urls.security.clone()));
            }

            if render_support_action_card(
                ui,
                &p,
                r2_cols[1],
                "Export diagnostic log",
                "DIAGNOSTICS",
                "Export diagnostic log",
                "Save a sanitized system report file to attach to GitHub issues.",
                "Export logs…",
                false,
                Id::new("sup_export"),
            )
            .clicked()
            {
                *ev.borrow_mut() = Some(AboutEvent::ExportLogs);
            }

            let check_items = [
                "Update to latest release v0.1.0",
                "Search existing issues on GitHub",
                "Verify steps to reproduce",
            ];
            render_support_checklist_card(
                &p,
                r2_cols[2],
                "Before you report",
                "CHECKLIST",
                "Before you report",
                &check_items,
            );
        } else {
            // Narrow viewport: 1 column
            let total_h = 6.0 * card_h + 5.0 * GAP;
            let (area, _) = ui.allocate_exact_size(vec2(w, total_h), Sense::hover());
            let mut cy = area.top();

            let cards: [Rect; 6] = [
                Rect::from_min_size(pos2(area.left(), cy), vec2(w, card_h)),
                Rect::from_min_size(pos2(area.left(), cy + card_h + GAP), vec2(w, card_h)),
                Rect::from_min_size(
                    pos2(area.left(), cy + 2.0 * (card_h + GAP)),
                    vec2(w, card_h),
                ),
                Rect::from_min_size(
                    pos2(area.left(), cy + 3.0 * (card_h + GAP)),
                    vec2(w, card_h),
                ),
                Rect::from_min_size(
                    pos2(area.left(), cy + 4.0 * (card_h + GAP)),
                    vec2(w, card_h),
                ),
                Rect::from_min_size(
                    pos2(area.left(), cy + 5.0 * (card_h + GAP)),
                    vec2(w, card_h),
                ),
            ];

            if render_support_action_card(
                ui,
                &p,
                cards[0],
                "Report a problem",
                "PROBLEMS",
                "Report a problem",
                "Opens an issue template on GitHub pre-filled with diagnostic info.",
                "Open issue form ↗",
                true,
                Id::new("sup_issue_nar"),
            )
            .clicked()
            {
                let body = format!("**What happened?**\n\n\n**Steps to reproduce**\n1. \n\n<details><summary>System info</summary>\n\n```\n{}\n```\n</details>\n", diagnostics(d));
                let url = format!(
                    "{}?title=[Bug]%20&body={}",
                    i.urls.issues_new,
                    url_encode(&body)
                );
                *ev.borrow_mut() = Some(AboutEvent::OpenUrl(url));
            }

            if render_support_action_card(
                ui,
                &p,
                cards[1],
                "Request a feature",
                "IDEAS",
                "Request a feature",
                "Discussions is the right place for ideas, feedback, and questions.",
                "Open Discussions ↗",
                false,
                Id::new("sup_disc_nar"),
            )
            .clicked()
            {
                *ev.borrow_mut() = Some(AboutEvent::OpenUrl(i.urls.discussions.clone()));
            }

            if render_support_action_card(
                ui,
                &p,
                cards[2],
                "Documentation",
                "LEARN",
                "Documentation",
                "Guides, architecture notes, and local storage safety guarantees.",
                "Open documentation ↗",
                false,
                Id::new("sup_docs_nar"),
            )
            .clicked()
            {
                *ev.borrow_mut() = Some(AboutEvent::OpenUrl(i.urls.docs.clone()));
            }

            if render_support_action_card(
                ui,
                &p,
                cards[3],
                "Report privately",
                "SECURITY",
                "Report privately",
                "Please report security concerns privately per our disclosure policy.",
                "Read security policy ↗",
                false,
                Id::new("sup_sec_nar"),
            )
            .clicked()
            {
                *ev.borrow_mut() = Some(AboutEvent::OpenUrl(i.urls.security.clone()));
            }

            if render_support_action_card(
                ui,
                &p,
                cards[4],
                "Export diagnostic log",
                "DIAGNOSTICS",
                "Export diagnostic log",
                "Save a sanitized system report file to attach to GitHub issues.",
                "Export logs…",
                false,
                Id::new("sup_export_nar"),
            )
            .clicked()
            {
                *ev.borrow_mut() = Some(AboutEvent::ExportLogs);
            }

            let check_items = [
                "Update to latest release v0.1.0",
                "Search existing issues on GitHub",
                "Verify steps to reproduce",
            ];
            render_support_checklist_card(
                &p,
                cards[5],
                "Before you report",
                "CHECKLIST",
                "Before you report",
                &check_items,
            );
        }
    }

    // ───────────── Tab 5: Legal ─────────────
    fn legal(&mut self, ui: &mut Ui, d: &AboutData, ev: &RefCell<Option<AboutEvent>>) {
        let w = ui.available_width();
        let p = ui.painter().clone();

        // 1. Full-width GPL-3.0 Banner (.span)
        let desc_text = "DiskLENS is free software. You may use, study, share and modify it. If you distribute it, you must do so under the same license and provide the source code. There is no warranty.";
        let desc_max_w = (w - 2.0 * CARD_PAD_X).min(layout_kit::MAX_LINE_W);
        let mut job = egui::text::LayoutJob::single_section(
            desc_text.to_owned(),
            egui::TextFormat {
                font_id: FontId::new(layout_kit::BODY.size, egui::FontFamily::Proportional),
                color: grey(160),
                extra_letter_spacing: layout_kit::BODY.tracking,
                ..Default::default()
            },
        );
        job.wrap.max_width = desc_max_w;
        job.wrap.break_anywhere = false;
        let desc_g = p.layout_job(job);
        let desc_h = desc_g.size().y;
        let banner_content_h = 14.0 + 6.0 + 22.0 + 8.0 + desc_h;
        let banner_h = card_height(banner_content_h);

        // 2. Capability cards height
        let cap_h = 160.0_f32;

        // 3. Full license text well height
        let lic_h = 240.0_f32;

        // 4. Third-party components card height
        let dep_h = 280.0_f32;

        let total_h = banner_h + GAP + cap_h + GAP + lic_h + GAP + dep_h;
        let (area, _) = ui.allocate_exact_size(vec2(w, total_h), Sense::hover());

        let mut cur_y = area.top();

        // 1. Full-width GPL-3.0 Banner (.span)
        let banner_r = Rect::from_min_size(pos2(area.left(), cur_y), vec2(w, banner_h));
        {
            let _g = layout_kit::audit::card("Legal banner", banner_r, CARD_PAD_Y);
            glass_card(&p, banner_r, 18.0, false, 0.0);

            let eb_r = Rect::from_min_size(
                pos2(banner_r.left() + CARD_PAD_X, banner_r.top() + CARD_PAD_Y),
                vec2(banner_r.width() - 2.0 * CARD_PAD_X, 14.0),
            );
            layout_kit::text_row_left(
                &p,
                "banner_eb",
                "LICENSE",
                layout_kit::EYEBROW,
                grey(150),
                banner_r.left() + CARD_PAD_X,
                eb_r,
                None,
            );

            let title_r = Rect::from_min_size(
                pos2(banner_r.left() + CARD_PAD_X, eb_r.bottom() + 6.0),
                vec2(banner_r.width() - 2.0 * CARD_PAD_X, 22.0),
            );
            layout_kit::text_row_left(
                &p,
                "banner_title",
                "GPL-3.0-or-later: GNU General Public License v3 or later",
                layout_kit::TITLE,
                Color32::WHITE,
                banner_r.left() + CARD_PAD_X,
                title_r,
                None,
            );

            let desc_r = layout_kit::text_block(
                &p,
                "banner_desc",
                desc_text,
                layout_kit::BODY,
                grey(160),
                pos2(banner_r.left() + CARD_PAD_X, title_r.bottom() + 8.0),
                desc_max_w,
            );

            assert_content_fits(desc_r.bottom(), banner_r);
        }

        cur_y += banner_h + GAP;

        // 2. Three equal-height capability cards: YOU CAN, YOU MUST, LIMITATIONS
        let cap_row = Rect::from_min_size(pos2(area.left(), cur_y), vec2(w, cap_h));
        layout_kit::audit::gap("banner_to_capabilities", banner_r, cap_row, false);
        let cols = split_cols(cap_row, 3, GAP);
        layout_kit::audit::grid_row("legal_capabilities", &cols);
        layout_kit::audit::gap("cap_0_1", cols[0], cols[1], true);
        layout_kit::audit::gap("cap_1_2", cols[1], cols[2], true);

        struct CapCard<'a> {
            name: &'a str,
            eyebrow: &'a str,
            badge: layout_kit::Badge,
            badge_color: Color32,
            items: [(&'a str, &'a str); 2],
        }

        let cap_cards = [
            CapCard {
                name: "YOU CAN",
                eyebrow: "YOU CAN",
                badge: layout_kit::Badge::Check,
                badge_color: Color32::from_rgb(0x6F, 0xD9, 0x8A),
                items: [
                    (
                        "Use it for any purpose",
                        "Personal, educational or commercial.",
                    ),
                    ("Study and modify", "The complete source code is available."),
                ],
            },
            CapCard {
                name: "YOU MUST",
                eyebrow: "YOU MUST",
                badge: layout_kit::Badge::Info,
                badge_color: PEACH,
                items: [
                    (
                        "Keep the same license",
                        "Derivatives are also GPL-3.0-or-later.",
                    ),
                    ("Provide the source", "With any binary you distribute."),
                ],
            },
            CapCard {
                name: "LIMITATIONS",
                eyebrow: "LIMITATIONS",
                badge: layout_kit::Badge::Warn,
                badge_color: Color32::from_rgb(0xFF, 0xC6, 0x6B),
                items: [
                    ("No warranty", "Provided as is."),
                    (
                        "Your own responsibility for deletions",
                        "Always review what you delete.",
                    ),
                ],
            },
        ];

        for (c_idx, (c, card_def)) in cols.iter().zip(cap_cards.iter()).enumerate() {
            let _g = layout_kit::audit::card(card_def.name, *c, CARD_PAD_Y);
            glass_card(&p, *c, 18.0, false, 0.0);

            let eb_r = Rect::from_min_size(
                pos2(c.left() + CARD_PAD_X, c.top() + CARD_PAD_Y),
                vec2(c.width() - 2.0 * CARD_PAD_X, 12.0),
            );
            layout_kit::text_row_left(
                &p,
                &format!("cap_eb_{c_idx}"),
                card_def.eyebrow,
                layout_kit::EYEBROW,
                grey(150),
                c.left() + CARD_PAD_X,
                eb_r,
                None,
            );

            let content_top = eb_r.bottom() + 10.0;
            let content_bottom = c.bottom() - CARD_PAD_Y;
            let avail_h = (content_bottom - content_top).max(20.0);
            let slot_h = avail_h / 2.0;

            let mut slot_y = content_top;
            let mut last_bottom = eb_r.bottom();

            for (idx, (title, desc)) in card_def.items.iter().enumerate() {
                let slot_r = Rect::from_min_size(
                    pos2(c.left() + CARD_PAD_X, slot_y),
                    vec2(c.width() - 2.0 * CARD_PAD_X, slot_h),
                );
                layout_kit::audit::child_rect(&format!("cap_{c_idx}_slot_{idx}"), slot_r);

                let badge_c = pos2(slot_r.left() + layout_kit::BADGE_R + 1.0, slot_r.center().y);
                layout_kit::icon_badge(&p, badge_c, card_def.badge, card_def.badge_color);

                let text_x = badge_c.x + layout_kit::BADGE_R + 10.0;
                let text_w = slot_r.right() - text_x;

                let title_r =
                    Rect::from_min_size(pos2(text_x, slot_r.center().y - 18.0), vec2(text_w, 18.0));
                layout_kit::text_row_left(
                    &p,
                    &format!("cap_{c_idx}_t_{idx}"),
                    title,
                    layout_kit::ITEM,
                    Color32::WHITE,
                    text_x,
                    title_r,
                    Some(text_w),
                );

                let desc_r =
                    Rect::from_min_size(pos2(text_x, slot_r.center().y + 1.0), vec2(text_w, 17.0));
                layout_kit::text_row_left(
                    &p,
                    &format!("cap_{c_idx}_d_{idx}"),
                    desc,
                    layout_kit::CAPTION,
                    grey(160),
                    text_x,
                    desc_r,
                    Some(text_w),
                );

                if idx < 1 {
                    p.hline(
                        (c.left() + CARD_PAD_X)..=(c.right() - CARD_PAD_X),
                        slot_r.bottom(),
                        Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 15.0 / 255.0)),
                    );
                }

                last_bottom = slot_r.bottom();
                slot_y += slot_h;
            }

            assert_content_fits(last_bottom, *c);
        }

        cur_y += cap_h + GAP;

        // 3. Full License Text inset well (.span)
        let lic_r = Rect::from_min_size(pos2(area.left(), cur_y), vec2(w, lic_h));
        layout_kit::audit::gap("capabilities_to_license", cap_row, lic_r, false);
        {
            let _g = layout_kit::audit::card("Full license text", lic_r, CARD_PAD_Y);
            glass_card(&p, lic_r, 18.0, false, 0.0);

            let title_r = Rect::from_min_size(
                pos2(lic_r.left() + CARD_PAD_X, lic_r.top() + CARD_PAD_Y),
                vec2(lic_r.width() - 2.0 * CARD_PAD_X, 28.0),
            );
            layout_kit::text_row_left(
                &p,
                "lic_title",
                "Full license text",
                layout_kit::TITLE,
                Color32::WHITE,
                lic_r.left() + CARD_PAD_X,
                title_r,
                None,
            );

            let btn_w = layout_kit::button_width(&p, "Copy license text", false);
            let btn_r = Rect::from_min_size(
                pos2(
                    lic_r.right() - CARD_PAD_X - btn_w,
                    title_r.center().y - 13.0,
                ),
                vec2(btn_w, 26.0),
            );
            layout_kit::audit::child_rect("lic_copy_btn", btn_r);
            if glass_button(ui, &p, btn_r, "Copy license text", Id::new("lic_copy")).clicked() {
                *ev.borrow_mut() = Some(AboutEvent::CopyText(d.license_text.into()));
                self.toast = Some(("License copied ✓".into(), Instant::now()));
            }

            let well_top = title_r.bottom() + 10.0;
            let well_bottom = lic_r.bottom() - CARD_PAD_Y;
            let well_r = Rect::from_min_max(
                pos2(lic_r.left() + CARD_PAD_X, well_top),
                pos2(lic_r.right() - CARD_PAD_X, well_bottom),
            );
            layout_kit::audit::child_rect("lic_well_bg", well_r);
            p.rect_filled(well_r, 10.0, with_alpha(Color32::BLACK, 0.35));
            p.rect_stroke(
                well_r,
                10.0,
                Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.06)),
            );

            let mut c_ui = ui.new_child(egui::UiBuilder::new().max_rect(well_r.shrink(8.0)));
            egui::ScrollArea::vertical()
                .id_salt("lic_text_scroll")
                .auto_shrink([false, false])
                .show(&mut c_ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.add(
                        egui::Label::new(
                            RichText::new(d.license_text)
                                .monospace()
                                .size(layout_kit::MONO.size)
                                .color(grey(190)),
                        )
                        .wrap(),
                    );
                });

            assert_content_fits(well_r.bottom(), lic_r);
        }

        cur_y += lic_h + GAP;

        // 4. Third-party components (473 crates)
        let dep_r = Rect::from_min_size(pos2(area.left(), cur_y), vec2(w, dep_h));
        layout_kit::audit::gap("license_to_deps", lic_r, dep_r, false);
        {
            let q = self.dep_search.trim().to_lowercase();
            let rows: Vec<&Dep> = d
                .deps
                .iter()
                .filter(|x| {
                    q.is_empty()
                        || x.name.to_lowercase().contains(&q)
                        || x.license.to_lowercase().contains(&q)
                })
                .collect();

            let _g = layout_kit::audit::card("Third-party components", dep_r, CARD_PAD_Y);
            glass_card(&p, dep_r, 18.0, false, 0.0);

            let title_r = Rect::from_min_size(
                pos2(dep_r.left() + CARD_PAD_X, dep_r.top() + CARD_PAD_Y),
                vec2(dep_r.width() - 2.0 * CARD_PAD_X, 28.0),
            );
            layout_kit::text_row_left(
                &p,
                "dep_title",
                &format!("Third-party components ({})", d.deps.len()),
                layout_kit::TITLE,
                Color32::WHITE,
                dep_r.left() + CARD_PAD_X,
                title_r,
                None,
            );

            let copy_btn_w = layout_kit::button_width(&p, "Copy list", false);
            let copy_btn_r = Rect::from_min_size(
                pos2(
                    dep_r.right() - CARD_PAD_X - copy_btn_w,
                    title_r.center().y - 13.0,
                ),
                vec2(copy_btn_w, 26.0),
            );
            layout_kit::audit::child_rect("dep_copy_btn", copy_btn_r);
            if glass_button(ui, &p, copy_btn_r, "Copy list", Id::new("dep_copy_list")).clicked() {
                let full_list: String = d
                    .deps
                    .iter()
                    .map(|x| format!("{} {} - {}\n", x.name, x.version, x.license))
                    .collect();
                *ev.borrow_mut() = Some(AboutEvent::CopyText(full_list));
                self.toast = Some(("Dependencies list copied ✓".into(), Instant::now()));
            }

            let search_w = 230.0_f32
                .min(dep_r.width() - CARD_PAD_X * 2.0 - copy_btn_w - 240.0)
                .max(140.0);
            let search_h = 28.0;
            let search_r = Rect::from_min_size(
                pos2(
                    copy_btn_r.left() - 12.0 - search_w,
                    title_r.center().y - search_h * 0.5,
                ),
                vec2(search_w, search_h),
            );
            layout_kit::audit::child_rect("dep_search_box", search_r);
            let mut s_child = ui.new_child(egui::UiBuilder::new().max_rect(search_r));
            egui::Frame::none()
                .fill(with_alpha(Color32::WHITE, 0.04))
                .stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 0.10)))
                .rounding(8.0)
                .inner_margin(egui::Margin::symmetric(8.0, 3.0))
                .show(&mut s_child, |ui| {
                    ui.set_height(search_h);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(
                            RichText::new("🔍")
                                .font(FontId::proportional(11.0))
                                .color(Color32::from_rgb(0x80, 0x80, 0x80)),
                        );
                        let edit_w = if self.dep_search.is_empty() {
                            search_w - 44.0
                        } else {
                            search_w - 64.0
                        };
                        let edit = egui::TextEdit::singleline(&mut self.dep_search)
                            .hint_text(
                                RichText::new("Filter by name or license…")
                                    .font(FontId::proportional(12.0))
                                    .color(Color32::from_rgb(0x75, 0x75, 0x75)),
                            )
                            .text_color(Color32::WHITE)
                            .vertical_align(egui::Align::Center)
                            .frame(false);
                        let s_resp = ui.add_sized(vec2(edit_w.max(20.0), search_h - 6.0), edit);
                        if s_resp.has_focus() {
                            p.rect_stroke(search_r.expand(2.0), 8.0, Stroke::new(1.5_f32, PEACH));
                        }
                        if !self.dep_search.is_empty() {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("✕")
                                            .font(FontId::proportional(10.0))
                                            .color(Color32::from_rgb(0x90, 0x90, 0x90)),
                                    )
                                    .frame(false),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.dep_search.clear();
                            }
                        }
                    });
                });

            let well_top = title_r.bottom() + 10.0;
            let well_bottom = dep_r.bottom() - CARD_PAD_Y;
            let dep_well = Rect::from_min_max(
                pos2(dep_r.left() + CARD_PAD_X, well_top),
                pos2(dep_r.right() - CARD_PAD_X, well_bottom),
            );
            layout_kit::audit::child_rect("dep_well_bg", dep_well);
            p.rect_filled(dep_well, 10.0, with_alpha(Color32::BLACK, 0.35));
            p.rect_stroke(
                dep_well,
                10.0,
                Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.06)),
            );

            // Table Header Row (30px)
            let hd_rect = Rect::from_min_size(
                pos2(dep_well.left() + 6.0, dep_well.top() + 6.0),
                vec2(dep_well.width() - 12.0, 30.0),
            );
            layout_kit::audit::child_rect("dep_hd_bg", hd_rect);
            flat_row(&p, hd_rect, true, 0.0);

            let rw = hd_rect.width();
            let nw = (rw * 0.40).max(120.0);
            let vw = 90.0;

            layout_kit::text_row_left(
                &p,
                "dep_hd_name",
                "Name",
                layout_kit::CAPTION,
                grey(160),
                hd_rect.left() + 12.0,
                hd_rect,
                None,
            );
            layout_kit::text_row_left(
                &p,
                "dep_hd_ver",
                "Version",
                layout_kit::CAPTION,
                grey(160),
                hd_rect.left() + nw,
                hd_rect,
                None,
            );
            layout_kit::text_row_left(
                &p,
                "dep_hd_lic",
                "License",
                layout_kit::CAPTION,
                grey(160),
                hd_rect.left() + nw + vw,
                hd_rect,
                None,
            );

            // Table Scroll Area with 36px rows
            let scroll_top = hd_rect.bottom() + 4.0;
            let scroll_bottom = dep_well.bottom() - 6.0;
            let scroll_rect = Rect::from_min_max(
                pos2(dep_well.left() + 6.0, scroll_top),
                pos2(dep_well.right() - 6.0, scroll_bottom),
            );

            let mut dep_child = ui.new_child(egui::UiBuilder::new().max_rect(scroll_rect));
            egui::ScrollArea::vertical()
                .id_salt("deps_table_scroll")
                .auto_shrink([false, false])
                .show_rows(&mut dep_child, 36.0, rows.len(), |ui, range| {
                    let avail_w = ui.available_width();
                    for k in range {
                        let x = rows[k];
                        let (row_rect, _) =
                            ui.allocate_exact_size(vec2(avail_w, 36.0), Sense::hover());
                        flat_row(ui.painter(), row_rect, false, 0.0);

                        let g_name = layout_kit::layout(
                            ui.painter(),
                            &x.name,
                            layout_kit::MONO,
                            Color32::WHITE,
                            Some(nw - 16.0),
                        );
                        let y_name = (row_rect.center().y - g_name.size().y * 0.5).round();
                        ui.painter().galley(
                            pos2(row_rect.left() + 12.0, y_name),
                            g_name,
                            Color32::WHITE,
                        );

                        let g_ver = layout_kit::layout(
                            ui.painter(),
                            &x.version,
                            layout_kit::MONO,
                            grey(140),
                            Some(vw - 8.0),
                        );
                        let y_ver = (row_rect.center().y - g_ver.size().y * 0.5).round();
                        ui.painter()
                            .galley(pos2(row_rect.left() + nw, y_ver), g_ver, grey(140));

                        let g_lic = layout_kit::layout(
                            ui.painter(),
                            &x.license,
                            layout_kit::BODY,
                            grey(180),
                            Some(avail_w - (nw + vw) - 12.0),
                        );
                        let y_lic = (row_rect.center().y - g_lic.size().y * 0.5).round();
                        ui.painter().galley(
                            pos2(row_rect.left() + nw + vw, y_lic),
                            g_lic,
                            grey(180),
                        );
                    }
                });

            assert_content_fits(dep_well.bottom(), dep_r);
        }
    }
}

// ═════════════════════════ Helpers that build AboutData ═════════════════════════

pub fn version_line(i: &AppInfo) -> String {
    format!(
        "{} {} ({}, built {}) · {} · {}",
        i.name, i.version, i.commit, i.build_date, i.rustc, i.target
    )
}

pub fn diagnostics(d: &AboutData) -> String {
    let mut s = format!(
        "{}\nLicense: {}\n",
        version_line(&d.info),
        d.info.license_spdx
    );
    let mut group = "";
    for it in &d.system {
        if it.group != group {
            s += &format!("\n[{}]\n", it.group);
            group = it.group;
        }
        s += &format!(
            "{}: {}{}\n",
            it.label,
            it.value,
            if it.status.is_empty() {
                String::new()
            } else {
                format!("  ({})", it.status)
            }
        );
    }
    s
}

fn url_encode(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                o.push(b as char)
            }
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}

impl AboutData {
    pub fn load(scan_threads: usize) -> Self {
        let commit = env!("DL_COMMIT");
        let build_date = env!("DL_BUILD_DATE");
        let rustc = env!("DL_RUSTC");
        let target = env!("DL_TARGET");
        let version = env!("CARGO_PKG_VERSION");

        let info = AppInfo {
            name: "DiskLENS".into(),
            version: version.into(),
            channel: "Stable".into(),
            tagline: "Find what is using your storage and reclaim space with confidence.".into(),
            commit: commit.into(),
            build_date: build_date.into(),
            rustc: rustc.into(),
            target: target.into(),
            license_spdx: "GPL-3.0-or-later".into(),
            copyright: "Copyright © 2026 Sayantan Mazumdar".into(),
            maintainer: "Sayantan Mazumdar".into(),
            maintainer_role: "Creator and lead maintainer".into(),
            urls: Urls {
                repo: "https://github.com/smazumdar261-IN/DiskLENS".into(),
                releases: "https://github.com/smazumdar261-IN/DiskLENS/releases".into(),
                issues_new: "https://github.com/smazumdar261-IN/DiskLENS/issues/new".into(),
                discussions: "https://github.com/smazumdar261-IN/DiskLENS/discussions".into(),
                docs: "https://github.com/smazumdar261-IN/DiskLENS#readme".into(),
                security: "https://github.com/smazumdar261-IN/DiskLENS/blob/main/SECURITY.md"
                    .into(),
                maintainer: "https://github.com/smazumdar261-IN".into(),
            },
            logo: None,
        };

        #[derive(serde::Deserialize)]
        struct J {
            name: String,
            version: String,
            license: Option<String>,
        }
        let deps: Vec<Dep> =
            serde_json::from_str::<Vec<J>>(include_str!("../../../third_party.json"))
                .unwrap_or_default()
                .into_iter()
                .map(|j| Dep {
                    name: j.name,
                    version: j.version,
                    license: j.license.unwrap_or_else(|| "unknown".into()),
                })
                .collect();

        let releases = parse_changelog(include_str!("../../../CHANGELOG.md"));
        let license_text = include_str!("../../../LICENSE");
        let system = probe_system(version, commit, build_date, rustc, target, scan_threads);

        AboutData {
            info,
            system,
            releases,
            deps,
            license_text,
            data_handling: default_data_handling(),
        }
    }
}

pub fn default_data_handling() -> Vec<(Level, String, String)> {
    vec![
        (
            Level::Ok,
            "Reads".into(),
            "File and folder names, sizes and dates, and drive health values. File contents are read only to compare files when you run the duplicate finder.".into(),
        ),
        (
            Level::Ok,
            "Writes".into(),
            "Its own settings and log files. Files are deleted only after you confirm in a dialog.".into(),
        ),
        (
            Level::Ok,
            "Network".into(),
            "None. DiskLENS makes no network requests.".into(),
        ),
        (
            Level::Ok,
            "Telemetry".into(),
            "None. No usage data and no crash reports are collected or sent.".into(),
        ),
        (
            Level::Warn,
            "Permissions".into(),
            "Reading some drive health data and cleaning system caches needs administrator rights. You are asked each time via pkexec.".into(),
        ),
    ]
}

pub fn parse_changelog(md: &str) -> Vec<Release> {
    let mut out: Vec<Release> = Vec::new();
    let mut kind = Change::Changed;
    for line in md.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("## ") {
            let rest = rest.trim();
            if rest.to_lowercase().starts_with("[unreleased")
                || rest.to_lowercase().starts_with("unreleased")
            {
                out.push(Release {
                    version: "Unreleased".into(),
                    date: String::new(),
                    notes: vec![],
                });
                continue;
            }
            let (ver, date) = match rest.split_once(" - ").or_else(|| rest.split_once(" – ")) {
                Some((v, d)) => (v, d),
                None => (rest, ""),
            };
            out.push(Release {
                version: ver
                    .trim()
                    .trim_matches(|c| c == '[' || c == ']')
                    .trim_start_matches('v')
                    .to_owned(),
                date: date.trim().to_owned(),
                notes: vec![],
            });
        } else if let Some(rest) = l.strip_prefix("### ") {
            kind = match rest.trim().to_lowercase().as_str() {
                "added" => Change::Added,
                "fixed" => Change::Fixed,
                "removed" | "deprecated" => Change::Removed,
                "security" => Change::Security,
                _ => Change::Changed,
            };
        } else if let Some(item) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            if let Some(r) = out.last_mut() {
                r.notes.push((kind, item.trim().to_owned()));
            }
        }
    }
    out.retain(|r| !(r.version == "Unreleased" && r.notes.is_empty()));
    out
}

pub fn probe_system(
    app_version: &str,
    commit: &str,
    build: &str,
    rustc: &str,
    target: &str,
    scan_threads: usize,
) -> Vec<SysItem> {
    use std::process::Command;
    let it =
        |g: &'static str, l: &str, v: String, lv: Option<Level>, st: &str, path: bool| SysItem {
            group: g,
            label: l.into(),
            value: v,
            level: lv,
            status: st.into(),
            path,
        };
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let field = |text: &str, key: &str| {
        text.lines().find_map(|l| l.strip_prefix(key)).map(|v| {
            v.trim_start_matches(|c: char| c == ':' || c == '=' || c.is_whitespace())
                .trim_matches('"')
                .trim()
                .to_owned()
        })
    };
    let os_rel = read("/etc/os-release");
    let os = field(&os_rel, "PRETTY_NAME").unwrap_or_else(|| "Linux".into());
    let kernel = read("/proc/sys/kernel/osrelease").trim().to_owned();
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown".into());
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let cpuinfo = read("/proc/cpuinfo");
    let cpu = field(&cpuinfo, "model name").unwrap_or_else(|| "unknown CPU".into());
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let mem = read("/proc/meminfo");
    let kb = |k: &str| {
        field(&mem, k)
            .and_then(|v| {
                v.split_whitespace()
                    .next()
                    .and_then(|n| n.parse::<f64>().ok())
            })
            .unwrap_or(0.0)
    };
    let gb = |kb: f64| kb / 1024.0 / 1024.0;
    let is_root = field(&read("/proc/self/status"), "Uid")
        .is_some_and(|u| u.split_whitespace().nth(1) == Some("0"));
    let tool = |name: &str, needs_root: bool| -> SysItem {
        match Command::new(name).arg("--version").output() {
            Ok(o) if o.status.success() || !o.stdout.is_empty() => {
                let first = String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_owned();
                let (lv, st) = if needs_root && !is_root {
                    (Level::Warn, "Needs root for most drives")
                } else {
                    (Level::Ok, "Available")
                };
                it("Tools", name, first, Some(lv), st, false)
            }
            _ => it(
                "Tools",
                name,
                "not found in PATH".into(),
                Some(Level::Bad),
                "Not installed",
                false,
            ),
        }
    };
    let home = std::env::var("HOME").unwrap_or_default();
    let xdg = |var: &str, fallback: &str| {
        std::env::var(var).unwrap_or_else(|_| format!("{home}/{fallback}"))
    };
    vec![
        it(
            "Application",
            "Version",
            format!("{app_version} ({commit})"),
            None,
            "",
            false,
        ),
        it(
            "Application",
            "Build date",
            build.to_owned(),
            None,
            "",
            false,
        ),
        it(
            "Application",
            "Toolchain",
            format!("{rustc} · {target}"),
            None,
            "",
            false,
        ),
        it(
            "Application",
            "Engine",
            "Rust / egui 0.30".into(),
            None,
            "",
            false,
        ),
        it(
            "Application",
            "License",
            "GPL-3.0-or-later".into(),
            None,
            "",
            false,
        ),
        it(
            "Runtime",
            "Operating system",
            format!("{os} · Linux {kernel}"),
            None,
            "",
            false,
        ),
        it(
            "Runtime",
            "Session",
            if desktop.is_empty() {
                session
            } else {
                format!("{session} ({desktop})")
            },
            None,
            "",
            false,
        ),
        it(
            "Runtime",
            "Processor",
            format!("{cores} threads · {cpu}"),
            None,
            "",
            false,
        ),
        it(
            "Runtime",
            "Memory",
            format!(
                "{:.1} GB total · {:.1} GB available",
                gb(kb("MemTotal")),
                gb(kb("MemAvailable"))
            ),
            None,
            "",
            false,
        ),
        it(
            "Runtime",
            "Scanner threads",
            scan_threads.to_string(),
            None,
            "",
            false,
        ),
        tool("smartctl", true),
        tool("lsblk", false),
        it(
            "Locations",
            "Settings",
            format!(
                "{}/disklens/settings.json",
                xdg("XDG_CONFIG_HOME", ".config")
            ),
            None,
            "",
            true,
        ),
        it(
            "Locations",
            "Logs",
            format!("{}/disklens", xdg("XDG_DATA_HOME", ".local/share")),
            None,
            "",
            true,
        ),
        it(
            "Locations",
            "Cache",
            format!("{}/disklens", xdg("XDG_CACHE_HOME", ".cache")),
            None,
            "",
            true,
        ),
    ]
}

#[derive(Clone, Copy, Default)]
pub struct LiveMetrics {
    pub files_per_sec: u64,
    pub mb_per_sec: f32,
    pub threads_used: usize,
    pub peak_memory_mb: u64,
    pub scan_duration_ms: u64,
    pub last_updated: Option<std::time::Instant>,
}

impl LiveMetrics {
    pub fn worker_threads() -> usize {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
    }
    pub fn from_session(
        _scanning: bool,
        _progress: &crate::models::ScanProgress,
        _elapsed_secs: f64,
    ) -> Self {
        Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changelog_parses() {
        let md = "# Changelog\n\n## [Unreleased]\n\n## [0.1.0] - 2026-10-28\n### Added\n- Cleanup page\n- Drive health\n### Fixed\n- Hard links counted twice\n\n## [0.0.9] - 2026-09-30\n### Security\n- Path allow-list\n";
        let r = parse_changelog(md);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].version, "0.1.0");
        assert_eq!(r[0].date, "2026-10-28");
        assert_eq!(r[0].notes.len(), 3);
        assert!(r[0].notes[2].0 == Change::Fixed);
        assert!(r[1].notes[0].0 == Change::Security);
    }

    #[test]
    fn probe_runs() {
        let v = probe_system("0.1.0", "abc", "2026-01-01", "rustc", "x86_64", 4);
        assert!(v
            .iter()
            .any(|x| x.label == "Operating system" && !x.value.is_empty()));
        assert!(v.iter().any(|x| x.label == "smartctl"));
    }

    #[test]
    fn markdown_parser_strips_markers() {
        let text = "Added **Bento Grid** with `layout_job` formatting";
        let job = rich_markdown_job(text, Color32::WHITE);
        assert_eq!(job.sections.len(), 5);
        assert_eq!(&job.text, "Added Bento Grid with layout_job formatting");
    }
}
