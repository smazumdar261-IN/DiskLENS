//! shell.rs: app shell = top toolbar + sidebar + status footer + central panel.
//! Replaces the panel code in your main `update()`. Everything is laid out from fixed sizes,
//! and every text is truncated or dropped by priority, so panels never overlap at any window size.

use crate::ui::kpi_card::{fmt_bytes, Tone};
use crate::ui::layout::{fit, grey, text_w, PAGE_X};
use crate::ui::ui_kit::{mixc, round_rect_pts, txt, BG};
use egui::{
    pos2, vec2, Align2, Color32, FontId, Frame, Id, Key, Painter, Pos2, Rect, RichText, Sense,
    Shape, Stroke, TextureId, Ui, UiBuilder,
};
use std::{collections::HashMap, f32::consts::TAU};

// ═════════════════════════ navigation ═════════════════════════

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Nav {
    Home,
    Overview,
    Duplicates,
    Cleanup,
    History,
    Volumes,
    DriveHealth,
    Logs,
    Settings,
    About,
}

impl Nav {
    pub const SECTIONS: [(&'static str, &'static [Nav]); 3] = [
        (
            "EXPLORE",
            &[Nav::Home, Nav::Overview, Nav::Duplicates, Nav::Cleanup],
        ),
        (
            "SYSTEM",
            &[Nav::History, Nav::Volumes, Nav::DriveHealth, Nav::Logs],
        ),
        ("PREFERENCES", &[Nav::Settings, Nav::About]),
    ];
    pub fn label(self) -> &'static str {
        match self {
            Nav::Home => "Home",
            Nav::Overview => "Overview",
            Nav::Duplicates => "Duplicates",
            Nav::Cleanup => "Cleanup",
            Nav::History => "History",
            Nav::Volumes => "Volumes",
            Nav::DriveHealth => "Drive Health",
            Nav::Logs => "Logs",
            Nav::Settings => "Settings",
            Nav::About => "About",
        }
    }
    /// One consistent shortcut scheme: 1..9 then 0, in sidebar order. (Before: mixed digits and letters, none for Home.)
    pub fn key(self) -> (Key, &'static str) {
        match self {
            Nav::Home => (Key::Num1, "1"),
            Nav::Overview => (Key::Num2, "2"),
            Nav::Duplicates => (Key::Num3, "3"),
            Nav::Cleanup => (Key::Num4, "4"),
            Nav::History => (Key::Num5, "5"),
            Nav::Volumes => (Key::Num6, "6"),
            Nav::DriveHealth => (Key::Num7, "7"),
            Nav::Logs => (Key::Num8, "8"),
            Nav::Settings => (Key::Num9, "9"),
            Nav::About => (Key::Num0, "0"),
        }
    }
    /// Placeholder glyphs. Swap for the icon constants you already use (the screenshots show line icons).
    pub fn icon(self) -> &'static str {
        match self {
            Nav::Home => "⌂",
            Nav::Overview => "▥",
            Nav::Duplicates => "❐",
            Nav::Cleanup => "♻",
            Nav::History => "↗",
            Nav::Volumes => "◈",
            Nav::DriveHealth => "♥",
            Nav::Logs => "≡",
            Nav::Settings => "⚙",
            Nav::About => "ⓘ",
        }
    }
    pub fn all() -> impl Iterator<Item = Nav> {
        Nav::SECTIONS.iter().flat_map(|(_, v)| v.iter().copied())
    }
}

pub enum Badge {
    Dot(Tone),
    Text(String, Tone),
}

#[derive(Clone)]
pub enum Status {
    Ready,
    Busy { label: String, frac: Option<f32> },
    Warn(String),
    Error(String),
}

pub struct DriveSummary {
    pub name: String,
    pub used_frac: f32,
    pub free: u64,
}

pub struct ShellState<'a> {
    pub nav: Nav,
    /// Second line of the toolbar title, e.g. "4 disks · all healthy".
    pub subtitle: &'a str,
    pub badges: &'a HashMap<Nav, Badge>,
    pub status: &'a Status,
    pub drive: Option<&'a DriveSummary>,
    pub dark: bool,
    pub xdev: bool,
    pub version: &'a str,
    /// Optional logo texture; a simple ring mark is drawn when None.
    pub logo: Option<TextureId>,
    /// Reduce motion transitions
    pub reduce_motion: bool,
}

pub enum ShellEvent {
    Navigate(Nav),
    NewScan,
    OpenPalette,
    Refresh,
    SetXdev(bool),
    OpenDirPicker,
    Elevate,
    ExportJson,
}

// ═════════════════════════ tokens ═════════════════════════

pub const TOP_H: f32 = 40.0;
pub const FOOT_H: f32 = 30.0;
pub const SIDE_W: f32 = crate::ui::sidebar::W_WIDE;
pub const SIDE_W_MIN: f32 = crate::ui::sidebar::W_RAIL;
const AUTO_COLLAPSE_W: f32 = 1000.0;
const LOGO_H: f32 = 62.0;
const NAV_H: f32 = 36.0;
const NAV_GAP: f32 = 2.0;
const SECTION_H: f32 = 30.0;
const ICON_X: f32 = 30.0; // icon centre from the sidebar's left edge: constant in both modes, so nothing jumps
const LABEL_X: f32 = 52.0;
const DRIVE_CARD_H: f32 = 76.0;
const WHITE: Color32 = Color32::WHITE;

fn panel_fill(dark: bool) -> Color32 {
    if dark {
        Color32::TRANSPARENT
    } else {
        Color32::from_rgb(255, 255, 255)
    }
}
fn side_fill(dark: bool) -> Color32 {
    if dark {
        Color32::TRANSPARENT
    } else {
        Color32::from_rgb(245, 247, 250)
    }
}
fn frame(fill: Color32) -> Frame {
    Frame {
        fill,
        ..Default::default()
    }
}

// ═════════════════════════ small painted icons ═════════════════════════

fn icon_search(p: &Painter, c: Pos2, col: Color32) {
    crate::ui::viz::ring_stroke(p, c + vec2(-1.5, -1.5), 5.0, 1.6_f32, col);
    p.line_segment(
        [c + vec2(2.2, 2.2), c + vec2(6.0, 6.0)],
        Stroke::new(1.8_f32, col),
    );
}

fn icon_refresh(p: &Painter, c: Pos2, col: Color32, spin: f32) {
    let r = 6.0;
    let (a0, a1) = (spin, spin + TAU * 0.78);
    let pts: Vec<Pos2> = (0..=18)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / 18.0;
            c + r * vec2(a.cos(), a.sin())
        })
        .collect();
    p.add(Shape::line(pts, Stroke::new(1.7_f32, col)));
    let tip = c + r * vec2(a1.cos(), a1.sin());
    let tang = vec2(-a1.sin(), a1.cos());
    let norm = vec2(a1.cos(), a1.sin());
    p.line_segment(
        [tip, tip - tang * 4.0 + norm * 3.0],
        Stroke::new(1.7_f32, col),
    );
    p.line_segment(
        [tip, tip - tang * 4.0 - norm * 3.0],
        Stroke::new(1.7_f32, col),
    );
}

#[allow(dead_code)]
fn icon_dots(p: &Painter, c: Pos2, col: Color32) {
    for dy in [-5.0, 0.0, 5.0] {
        p.circle_filled(c + vec2(0.0, dy), 1.6, col);
    }
}

fn chevrons(p: &Painter, c: Pos2, left: bool, col: Color32) {
    let s = if left { -1.0 } else { 1.0 };
    for dx in [-3.0, 3.0] {
        let x = c.x + dx * s;
        p.line_segment(
            [pos2(x - 2.0 * s, c.y - 4.0), pos2(x + 2.0 * s, c.y)],
            Stroke::new(1.6_f32, col),
        );
        p.line_segment(
            [pos2(x + 2.0 * s, c.y), pos2(x - 2.0 * s, c.y + 4.0)],
            Stroke::new(1.6_f32, col),
        );
    }
}

/// Square icon button. `paint` draws the icon centred on the rect.
fn icon_button(
    ui: &mut Ui,
    r: Rect,
    id: Id,
    tip: &str,
    paint: impl FnOnce(&Painter, Pos2, Color32),
) -> bool {
    let resp = ui
        .interact(r, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tip);
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, 8.0, grey(16));
    }
    paint(
        p,
        r.center(),
        if resp.hovered() { WHITE } else { grey(185) },
    );
    resp.clicked()
}

// ═════════════════════════ the shell ═════════════════════════

#[derive(Default)]
pub struct Shell {
    /// None = automatic (collapses below 1000 px window width). Some = the user's choice (Ctrl+B or the button).
    collapsed: Option<bool>,
}

impl Shell {
    pub fn new() -> Self {
        Self::default()
    }

    /// Shows the top toolbar, status footer, and left sidebar, returning any shell interaction event.
    /// Does not allocate CentralPanel, allowing full control over the central canvas.
    pub fn show_chrome(&mut self, ctx: &egui::Context, st: &ShellState) -> Option<ShellEvent> {
        let mut ev: Option<ShellEvent> = None;
        self.keys(ctx, &mut ev);

        let auto = ctx.screen_rect().width() < AUTO_COLLAPSE_W;
        let collapsed = self.collapsed.unwrap_or(auto);
        let k = ctx.animate_bool_with_time(Id::new("shell_side_open"), !collapsed, 0.14);
        let side_w = SIDE_W_MIN + (SIDE_W - SIDE_W_MIN) * k;

        // 1. Bottom footer: removed per annotated design specification
        /*
        if st.nav != Nav::About {
            egui::TopBottomPanel::bottom("shell_foot")
                .show_separator_line(false)
                .exact_height(FOOT_H)
                .frame(frame(panel_fill(st.dark)))
                .show(ctx, |ui| {
                    Self::footer(ui, st);
                });
        }
        */

        // 2. Left sidebar: floating glass card matching Main.dc.html
        let mut toggle = false;
        let side_outer_w = side_w + 12.0;
        let side_frame =
            egui::Frame::none()
                .fill(Color32::TRANSPARENT)
                .inner_margin(egui::Margin {
                    left: 12.0,
                    right: 0.0,
                    top: 12.0,
                    bottom: 12.0,
                });
        egui::SidePanel::left("shell_side")
            .show_separator_line(false)
            .exact_width(side_outer_w)
            .resizable(false)
            .frame(side_frame)
            .show(ctx, |ui| {
                let props = crate::ui::sidebar::Props {
                    nav: st.nav,
                    badges: st.badges,
                    drive: st.drive,
                    logo: st.logo,
                    t: k,
                    reduce_motion: st.reduce_motion,
                };
                match crate::ui::sidebar::show(ui, &props) {
                    Some(crate::ui::sidebar::SideEvent::Navigate(n)) => {
                        ev = Some(ShellEvent::Navigate(n))
                    }
                    Some(crate::ui::sidebar::SideEvent::NewScan) => ev = Some(ShellEvent::NewScan),
                    Some(crate::ui::sidebar::SideEvent::ToggleCollapse) => toggle = true,
                    None => {}
                }
            });
        if toggle {
            self.collapsed = Some(!collapsed);
        }

        // 3. Top toolbar: floating search pill matching Main.dc.html
        let top_frame = egui::Frame::none()
            .fill(Color32::TRANSPARENT)
            .inner_margin(egui::Margin {
                left: 16.0,
                right: 16.0,
                top: 12.0,
                bottom: 6.0,
            });
        egui::TopBottomPanel::top("shell_top")
            .show_separator_line(false)
            .exact_height(56.0)
            .frame(top_frame)
            .show(ctx, |ui| {
                Self::top_bar(ui, st, &mut ev);
            });
        ev
    }

    /// Draw top bar, footer, sidebar, then `central` in the remaining space.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        st: &ShellState,
        central: impl FnOnce(&mut Ui),
    ) -> Option<ShellEvent> {
        let ev = self.show_chrome(ctx, st);
        egui::CentralPanel::default()
            .frame(frame(if st.dark {
                Color32::TRANSPARENT
            } else {
                Color32::from_rgb(248, 250, 252)
            }))
            .show(ctx, central);
        ev
    }

    fn keys(&mut self, ctx: &egui::Context, ev: &mut Option<ShellEvent>) {
        let typing = ctx.wants_keyboard_input();
        let (palette, toggle, refresh, nav) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            let nav = if !typing && !cmd && !i.modifiers.alt {
                Nav::all().find(|n| i.key_pressed(n.key().0))
            } else {
                None
            };
            (
                cmd && i.key_pressed(Key::K),
                cmd && i.key_pressed(Key::B),
                i.key_pressed(Key::F5),
                nav,
            )
        });
        if toggle {
            let cur = self
                .collapsed
                .unwrap_or(ctx.screen_rect().width() < AUTO_COLLAPSE_W);
            self.collapsed = Some(!cur);
        }
        if let Some(n) = nav {
            *ev = Some(ShellEvent::Navigate(n));
        }
        if refresh {
            *ev = Some(ShellEvent::Refresh);
        }
        if palette {
            *ev = Some(ShellEvent::OpenPalette);
        }
    }

    // ───────────── top toolbar ─────────────
    fn top_bar(ui: &mut Ui, st: &ShellState, ev: &mut Option<ShellEvent>) {
        let rect = ui.max_rect();
        let p = ui.painter().clone();
        let cy = rect.center().y;

        // right cluster: refresh · menu (fixed size, always visible)
        let (bw, bh, gap) = (32.0, 30.0, 6.0);
        let right = rect.right() - PAGE_X;
        let mk = |i: usize| {
            Rect::from_min_size(
                pos2(
                    right - (i as f32 + 1.0) * bw - i as f32 * gap,
                    cy - bh / 2.0,
                ),
                vec2(bw, bh),
            )
        };
        let (r_menu, r_refresh) = (mk(0), mk(1));
        let busy = matches!(st.status, Status::Busy { .. });
        let spin = if busy {
            ui.input(|i| i.time) as f32 * 4.0
        } else {
            0.0
        };
        // Spinning refresh icon updates via scheduled scan/tick repaints, preventing unthrottled redraw loops
        if icon_button(
            ui,
            r_refresh,
            Id::new("top_refresh"),
            "Refresh  (F5)",
            |p, c, col| icon_refresh(p, c, col, spin),
        ) {
            *ev = Some(ShellEvent::Refresh);
        }
        // ⋮ menu: kebab menu with liquid glass popup
        let mut xdev_val = st.xdev;
        if let Some(action) = crate::ui::topbar_menu::kebab_menu_at(ui, r_menu, &mut xdev_val) {
            match action {
                crate::ui::topbar_menu::MenuAction::SelectFolder => {
                    *ev = Some(ShellEvent::OpenDirPicker)
                }
                crate::ui::topbar_menu::MenuAction::ElevateRoot => *ev = Some(ShellEvent::Elevate),
                crate::ui::topbar_menu::MenuAction::ExportJson => {
                    *ev = Some(ShellEvent::ExportJson)
                }
            }
        }
        if xdev_val != st.xdev {
            *ev = Some(ShellEvent::SetXdev(xdev_val));
        }

        // centre: floating search pill matching Main.dc.html (.sr.g: max-width: 460px, height: 38px, radius: 99px)
        let free_l = rect.left() + PAGE_X;
        let free_r = r_refresh.left() - 16.0;
        let avail = free_r - free_l;
        if avail >= 170.0 {
            let sw = avail.min(460.0);
            let sx = (rect.center().x - sw / 2.0).clamp(free_l, free_r - sw);
            let r = Rect::from_min_size(pos2(sx, cy - 19.0), vec2(sw, 38.0));
            let resp = ui
                .interact(r, Id::new("top_search"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);

            let rad = r.height() * 0.5;
            let hover = resp.hovered();

            // Liquid glass pill surface: translucent white tint over ambient glow (no dark rectangular drop shadow!)
            let fill = if hover {
                crate::ui::glass::with_alpha(Color32::WHITE, 0.08)
            } else {
                crate::ui::glass::with_alpha(Color32::WHITE, 0.04)
            };
            p.rect_filled(r, rad, fill);

            // Specular top highlight: 1px specular line along top arc
            let spec_w = (r.width() - 2.0 * rad).max(20.0);
            let x0 = r.center().x - spec_w * 0.5;
            let x1 = r.center().x + spec_w * 0.5;
            let mid = r.center().x;
            let y_spec = r.top() + 1.0;
            let spec_a = if hover { 0.35 } else { 0.20 };
            crate::ui::glass::gradient_h(
                &p,
                Rect::from_min_max(pos2(x0, y_spec), pos2(mid, y_spec + 1.0)),
                crate::ui::glass::with_alpha(Color32::WHITE, 0.0),
                crate::ui::glass::with_alpha(Color32::WHITE, spec_a),
            );
            crate::ui::glass::gradient_h(
                &p,
                Rect::from_min_max(pos2(mid, y_spec), pos2(x1, y_spec + 1.0)),
                crate::ui::glass::with_alpha(Color32::WHITE, spec_a),
                crate::ui::glass::with_alpha(Color32::WHITE, 0.0),
            );

            // Hairline glass border
            let border_a = if hover { 0.24 } else { 0.12 };
            p.rect_stroke(
                r.shrink(0.5),
                rad - 0.5,
                Stroke::new(
                    1.0_f32,
                    crate::ui::glass::with_alpha(Color32::WHITE, border_a),
                ),
            );

            if resp.has_focus() {
                p.rect_stroke(
                    r.expand(1.5),
                    rad + 1.5,
                    Stroke::new(
                        1.5_f32,
                        crate::ui::glass::with_alpha(crate::ui::glass::PEACH, 0.70),
                    ),
                );
            }

            let text_col = if hover { Color32::WHITE } else { grey(175) };
            icon_search(&p, pos2(r.left() + 20.0, cy), text_col);
            let chip_w = text_w(&p, "Ctrl K", FontId::monospace(10.5)) + 14.0;
            let chip = Rect::from_min_size(
                pos2(r.right() - 14.0 - chip_w, cy - 10.0),
                vec2(chip_w, 20.0),
            );
            p.rect_filled(
                chip,
                6.0,
                Color32::from_white_alpha(if hover { 22 } else { 15 }),
            );
            p.rect_stroke(
                chip,
                6.0,
                Stroke::new(
                    1.0_f32,
                    Color32::from_white_alpha(if hover { 45 } else { 30 }),
                ),
            );
            p.text(
                chip.center(),
                Align2::CENTER_CENTER,
                "Ctrl K",
                FontId::monospace(10.5),
                text_col,
            );
            txt(
                &p,
                pos2(r.left() + 38.0, cy - 8.0),
                "Search files, pages and commands",
                FontId::proportional(13.0),
                text_col,
                chip.left() - 10.0 - (r.left() + 38.0),
            );
            if resp.clicked() {
                *ev = Some(ShellEvent::OpenPalette);
            }
        } else if avail >= 40.0 {
            let r = Rect::from_min_size(pos2(free_r - 32.0, cy - 19.0), vec2(38.0, 38.0));
            if icon_button(
                ui,
                r,
                Id::new("top_search_icon"),
                "Search & commands  (Ctrl+K)",
                |p, c, col| icon_search(p, c, col),
            ) {
                *ev = Some(ShellEvent::OpenPalette);
            }
        }
    }

    // ───────────── sidebar ─────────────
    fn sidebar(
        ui: &mut Ui,
        st: &ShellState,
        k: f32,
        ev: &mut Option<ShellEvent>,
        toggle: &mut bool,
    ) {
        let rect = ui.max_rect();
        let p = ui.painter().clone();
        p.vline(
            rect.right() - 0.5,
            rect.y_range(),
            Stroke::new(
                1.0_f32,
                if st.dark {
                    grey(18)
                } else {
                    Color32::from_rgb(226, 232, 240)
                },
            ),
        );
        let wide = k > 0.6;

        // logo
        let lc = pos2(rect.left() + ICON_X, rect.top() + LOGO_H / 2.0);
        match st.logo {
            Some(tex) => {
                p.image(
                    tex,
                    Rect::from_center_size(lc, vec2(30.0, 30.0)),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    WHITE,
                );
            }
            None => {
                crate::ui::viz::ring_stroke(&p, lc, 12.0, 4.0_f32, Tone::Blue.accent());
                crate::ui::viz::ring_stroke(&p, lc, 12.0, 1.0_f32, grey(40));
                p.circle_filled(lc, 3.0, Tone::Teal.accent());
            }
        }
        if wide {
            let tx = rect.left() + LABEL_X;
            let mw = rect.right() - 10.0 - tx;
            txt(
                &p,
                pos2(tx, lc.y - 16.0),
                "DiskLENS",
                FontId::proportional(15.0),
                WHITE,
                mw,
            );
            txt(
                &p,
                pos2(tx, lc.y + 2.0),
                "Disk Space Analyzer",
                FontId::proportional(10.5),
                grey(120),
                mw,
            );
        }

        // bottom stack is reserved first: toggle button, then (if there is room) the drive card
        let toggle_r = Rect::from_min_size(
            pos2(rect.left() + 8.0, rect.bottom() - 8.0 - NAV_H),
            vec2(rect.width() - 16.0, NAV_H),
        );
        let nav_limit = toggle_r.top() - 8.0;

        // navigation: pick the largest row size whose whole list fits above the bottom stack,
        // so every page stays reachable on short windows (nothing is ever cut off)
        let avail = nav_limit - (rect.top() + LOGO_H + 4.0);
        let (mut nav_h, mut sec_h) = (NAV_H, SECTION_H);
        for (nh, sh) in [(36.0, 30.0), (32.0, 26.0), (28.0, 22.0), (26.0, 20.0)] {
            nav_h = nh;
            sec_h = sh;
            let need = if wide {
                3.0 * sh + 10.0 * (nh + NAV_GAP)
            } else {
                6.0 + 36.0 + 10.0 * (nh + NAV_GAP)
            };
            if need <= avail {
                break;
            }
        }
        let mut y = rect.top() + LOGO_H + 4.0;
        let mut drawn: Vec<(Rect, Nav)> = Vec::new();
        for (si, (title, items)) in Nav::SECTIONS.iter().enumerate() {
            if wide {
                txt(
                    &p,
                    pos2(rect.left() + 18.0, y + 12.0),
                    title,
                    FontId::proportional(10.0),
                    grey(95),
                    rect.width() - 36.0,
                );
                y += sec_h;
            } else {
                if si > 0 {
                    p.hline(
                        (rect.left() + 16.0)..=(rect.right() - 16.0),
                        y + 8.0,
                        Stroke::new(1.0_f32, grey(18)),
                    );
                }
                y += if si > 0 { 18.0 } else { 6.0 };
            }
            for &nav in items.iter() {
                let r = Rect::from_min_size(
                    pos2(rect.left() + 8.0, y),
                    vec2(rect.width() - 16.0, nav_h),
                );
                if r.bottom() <= nav_limit {
                    drawn.push((r, nav));
                }
                y += nav_h + NAV_GAP;
            }
        }
        for (r, nav) in drawn {
            if Self::nav_row(ui, &p, r, nav, st.nav == nav, wide, st.badges.get(&nav)) {
                *ev = Some(ShellEvent::Navigate(nav));
            }
        }

        // drive card (only when expanded and there is room: it never covers a nav row)
        if let (true, Some(d)) = (wide, st.drive) {
            let top = nav_limit - DRIVE_CARD_H;
            if top >= y + 4.0 {
                let r = Rect::from_min_size(
                    pos2(rect.left() + 10.0, top),
                    vec2(rect.width() - 20.0, DRIVE_CARD_H),
                );
                let resp = ui
                    .interact(r, Id::new("side_drive"), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Open Volumes");
                p.rect_filled(r, 12.0, if resp.hovered() { grey(14) } else { grey(8) });
                p.add(Shape::closed_line(
                    round_rect_pts(r, 12.0),
                    Stroke::new(1.0_f32, grey(22)),
                ));
                let (x, iw) = (r.left() + 12.0, r.width() - 24.0);
                txt(
                    &p,
                    pos2(x, r.top() + 10.0),
                    "MAIN DRIVE",
                    FontId::proportional(9.5),
                    grey(110),
                    iw,
                );
                txt(
                    &p,
                    pos2(x, r.top() + 24.0),
                    &d.name,
                    FontId::monospace(12.0),
                    grey(225),
                    iw,
                );
                let tr = Rect::from_min_size(pos2(x, r.top() + 46.0), vec2(iw, 6.0));
                let t = Tone::usage(d.used_frac);
                p.rect_filled(tr, 3.0, grey(22));
                p.rect_filled(
                    Rect::from_min_size(
                        tr.min,
                        vec2((iw * d.used_frac.clamp(0.0, 1.0)).max(3.0), 6.0),
                    ),
                    3.0,
                    t.accent(),
                );
                txt(
                    &p,
                    pos2(x, r.top() + 57.0),
                    &format!(
                        "{} free · {:.0}% used",
                        fmt_bytes_short(d.free),
                        d.used_frac * 100.0
                    ),
                    FontId::proportional(10.5),
                    grey(135),
                    iw,
                );
                if resp.clicked() {
                    *ev = Some(ShellEvent::Navigate(Nav::Volumes));
                }
            }
        }
        // collapse / expand
        let resp = ui
            .interact(toggle_r, Id::new("side_toggle"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(if wide {
                "Collapse sidebar  (Ctrl+B)"
            } else {
                "Expand sidebar  (Ctrl+B)"
            });
        if resp.hovered() {
            p.rect_filled(toggle_r, 10.0, grey(10));
        }
        chevrons(
            &p,
            pos2(rect.left() + ICON_X, toggle_r.center().y),
            wide,
            grey(150),
        );
        if wide {
            txt(
                &p,
                pos2(rect.left() + LABEL_X, toggle_r.center().y - 8.0),
                "Collapse",
                FontId::proportional(12.5),
                grey(140),
                toggle_r.right() - 8.0 - (rect.left() + LABEL_X),
            );
        }
        if resp.clicked() {
            *toggle = true;
        }
    }

    fn nav_row(
        ui: &mut Ui,
        p: &Painter,
        r: Rect,
        nav: Nav,
        active: bool,
        wide: bool,
        badge: Option<&Badge>,
    ) -> bool {
        let resp = ui
            .interact(r, Id::new(("nav", nav)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let resp = if wide {
            resp
        } else {
            resp.on_hover_text(format!("{}  ({})", nav.label(), nav.key().1))
        };
        let cy = r.center().y;
        if active {
            p.rect_filled(r, 10.0, Tone::Blue.accent().gamma_multiply(0.20));
            p.rect_filled(
                Rect::from_min_size(pos2(r.left(), cy - 9.0), vec2(3.0, 18.0)),
                1.5,
                Tone::Blue.accent(),
            );
        } else if resp.hovered() {
            p.rect_filled(r, 10.0, grey(11));
        }
        let fg = if active {
            WHITE
        } else if resp.hovered() {
            grey(225)
        } else {
            grey(165)
        };
        let ic = pos2(r.left() - 8.0 + ICON_X, cy);
        p.text(
            ic,
            Align2::CENTER_CENTER,
            nav.icon(),
            FontId::proportional(15.0),
            if active { Tone::Blue.accent() } else { fg },
        );
        if wide {
            // right side: [badge] [key chip]; the label gets whatever is left.
            // If the label would be cut off, the key chip goes first (the shortcut still works and is in the tooltip).
            let lx = r.left() - 8.0 + LABEL_X;
            let label_w = text_w(p, nav.label(), FontId::proportional(13.5));
            let badge_w = match badge {
                Some(Badge::Dot(_)) => 18.0,
                Some(Badge::Text(s, _)) => {
                    text_w(
                        p,
                        &fit(p, s, FontId::proportional(10.0), 56.0),
                        FontId::proportional(10.0),
                    ) + 12.0
                        + 8.0
                }
                None => 0.0,
            };
            let with_chip = r.right() - 10.0 - 18.0 - 8.0 - badge_w - lx >= label_w;
            let mut label_right = r.right() - 10.0;
            if with_chip {
                let chip =
                    Rect::from_min_size(pos2(r.right() - 10.0 - 18.0, cy - 9.0), vec2(18.0, 18.0));
                p.rect_filled(chip, 5.0, grey(if active { 22 } else { 10 }));
                p.text(
                    chip.center(),
                    Align2::CENTER_CENTER,
                    nav.key().1,
                    FontId::monospace(10.5),
                    grey(if active { 200 } else { 120 }),
                );
                label_right = chip.left() - 8.0;
            }
            if let Some(b) = badge {
                match b {
                    Badge::Dot(t) => {
                        let c = pos2(label_right - 6.0, cy);
                        p.circle_filled(c, 6.0, t.accent().gamma_multiply(0.2));
                        p.circle_filled(c, 3.0, t.accent());
                        label_right -= 18.0;
                    }
                    Badge::Text(s, t) => {
                        let s = fit(p, s, FontId::proportional(10.0), 56.0);
                        let w = text_w(p, &s, FontId::proportional(10.0)) + 12.0;
                        let pr =
                            Rect::from_min_size(pos2(label_right - w, cy - 9.0), vec2(w, 18.0));
                        p.rect_filled(pr, 9.0, t.accent().gamma_multiply(0.20));
                        p.text(
                            pr.center(),
                            Align2::CENTER_CENTER,
                            s,
                            FontId::proportional(10.0),
                            t.accent(),
                        );
                        label_right -= w + 8.0;
                    }
                }
            }
            txt(
                p,
                pos2(lx, cy - 8.5),
                nav.label(),
                FontId::proportional(13.5),
                fg,
                (label_right - lx).max(20.0),
            );
        } else if let Some(b) = badge {
            let t = match b {
                Badge::Dot(t) | Badge::Text(_, t) => *t,
            };
            let c = pos2(ic.x + 9.0, cy - 9.0);
            p.circle_filled(c, 4.5, panel_fill(true));
            p.circle_filled(c, 3.0, t.accent());
        }
        resp.clicked()
    }

    // ───────────── footer ─────────────
    fn footer(ui: &mut Ui, st: &ShellState) {
        let rect = ui.max_rect();
        let p = ui.painter().clone();
        // Separator line removed per seamless design
        let cy = rect.center().y;
        let font = FontId::proportional(11.0);

        // right cluster: items are dropped from the left when space is short (never overlapped)
        enum Item {
            Plain(String),
            Credit,
            Key(String),
        }
        let mut items = vec![
            Item::Plain(format!("DiskLENS {}", st.version)),
            Item::Credit,
            Item::Plain("GPL-3.0".to_owned()),
            Item::Key("Ctrl+K".to_owned()),
        ];
        let credit = "Made with ♥ by Sayantan Mazumdar";
        let width_of = |it: &Item| match it {
            Item::Plain(s) => text_w(&p, s, font.clone()),
            Item::Credit => text_w(&p, credit, font.clone()),
            Item::Key(s) => text_w(&p, s, FontId::monospace(10.0)) + 12.0,
        };

        // left: status
        let (tone, text) = match st.status {
            Status::Ready => (Tone::Green, "Ready".to_owned()),
            Status::Busy { label, .. } => (Tone::Blue, label.clone()),
            Status::Warn(s) => (Tone::Amber, s.clone()),
            Status::Error(s) => (Tone::Red, s.clone()),
        };
        let lx = rect.left() + PAGE_X;
        let c = pos2(lx + 5.0, cy);
        p.circle_filled(c, 6.0, tone.accent().gamma_multiply(0.22));
        p.circle_filled(c, 3.0, tone.accent());
        let mut bar_w = 0.0;
        if let Status::Busy { frac: Some(f), .. } = st.status {
            bar_w = 110.0;
            let br = Rect::from_min_size(pos2(lx + 18.0, cy - 2.0), vec2(bar_w, 4.0));
            p.rect_filled(br, 2.0, grey(24));
            p.rect_filled(
                Rect::from_min_size(br.min, vec2(bar_w * f.clamp(0.0, 1.0), 4.0)),
                2.0,
                Tone::Blue.accent(),
            );
            bar_w += 8.0;
        }
        let status_x = lx + 18.0 + bar_w;
        let want_status = (text_w(&p, &text, font.clone()) + 4.0).min(rect.width() * 0.5);
        let budget = (rect.right() - PAGE_X) - (status_x + want_status + 24.0);
        let total = |items: &Vec<Item>| {
            items.iter().map(|i| width_of(i)).sum::<f32>()
                + 21.0 * (items.len() as f32 - 1.0).max(0.0)
        };
        while items.len() > 1 && total(&items) > budget {
            items.remove(0);
        }
        let right_w = if total(&items) <= budget {
            total(&items)
        } else {
            0.0
        };
        if right_w == 0.0 {
            items.clear();
        }

        txt(
            &p,
            pos2(status_x, cy - 7.0),
            &text,
            font.clone(),
            grey(175),
            ((rect.right() - PAGE_X - right_w - 24.0) - status_x).max(20.0),
        );

        let mut x = rect.right() - PAGE_X;
        for (i, it) in items.iter().enumerate().rev() {
            let w = width_of(it);
            x -= w;
            match it {
                Item::Plain(s) => {
                    p.text(pos2(x, cy), Align2::LEFT_CENTER, s, font.clone(), grey(120));
                }
                Item::Credit => {
                    let mut job = egui::text::LayoutJob::default();
                    let f = |c: Color32| egui::text::TextFormat {
                        font_id: font.clone(),
                        color: c,
                        ..Default::default()
                    };
                    job.append("Made with ", 0.0, f(grey(120)));
                    job.append("♥", 0.0, f(Tone::Red.accent()));
                    job.append(" by Sayantan Mazumdar", 0.0, f(grey(120)));
                    let g = p.layout_job(job);
                    p.galley(pos2(x, cy - g.size().y / 2.0), g, WHITE);
                }
                Item::Key(s) => {
                    let r = Rect::from_min_size(pos2(x, cy - 8.0), vec2(w, 16.0));
                    p.rect_filled(r, 4.0, grey(14));
                    p.text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        s,
                        FontId::monospace(10.0),
                        grey(150),
                    );
                }
            }
            if i > 0 {
                x -= 10.5;
                p.vline(x, (cy - 6.0)..=(cy + 6.0), Stroke::new(1.0_f32, grey(28)));
                x -= 10.5;
            }
        }
    }
}

fn fmt_bytes_short(b: u64) -> String {
    fmt_bytes(b)
}
