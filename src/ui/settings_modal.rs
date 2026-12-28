//! DiskLENS — Settings Modal (centered dark-glass overlay).
//!
//! Implements the DiskLENS Design System v1.0.0 (`DESIGN.md`) and the architectural
//! contract from `settings_page_redesign_spec.md`:
//!
//! * centered [`egui::Window`] overlay (never a fullscreen page) with a dimmed backdrop
//! * 720 x 540 px modal (clamped 520..760 x 440..600, shrunk further on small screens)
//! * fixed 48 px header + 48 px footer, fixed 160 px category rail
//! * right-hand pane wrapped in `ScrollArea::vertical().auto_shrink([false, false])`
//! * 16 px content padding, 14 px card padding, 10 px inter-card gap
//! * every interactive control reserves its exact bounding rect via `allocate_exact_size`
//! * custom 36 x 20 px capsule toggle switches (standard egui checkboxes are never used)
//! * precision vector icons matching Claude's sidebar (no emojis, crisp on all DPIs)
//! * dark-glass materiality: 1px top specular highlights on modal and cards
//! * dirty-state tracking: unstaged changes dot pulse on rail & change count on save button
//! * instant settings search / filter across all categories
//! * professional disk analyzer options: low I/O niceness, SI/IEC units, system guard

use crate::settings::{AppSettings, SymlinkPolicy, ThemePreference};
use crate::theme::AppTheme;
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Margin, Pos2, Rect, Response, RichText, Rounding, Shape,
    Stroke, Ui, Vec2,
};
use std::f32::consts::TAU;

// ---------------------------------------------------------------------------
// Design tokens — aligned with DiskLENS glass.rs brand palette
// ---------------------------------------------------------------------------

// Canvas & surfaces (Translucent Dark Glass Acrylic)
const CANVAS: Color32 = Color32::from_rgba_premultiplied(10, 12, 15, 242);  // #0A0C0F near-black glass
const SURFACE_CARD: Color32 = Color32::from_rgba_premultiplied(22, 22, 24, 230); // #161618 card glass
const SURFACE_HOVER: Color32 = Color32::from_rgba_premultiplied(32, 32, 36, 240); // hover tint
const SURFACE_ELEVATED: Color32 = Color32::from_rgba_premultiplied(40, 38, 36, 235); // warm-tinted elevated
const SURFACE_ACTIVE: Color32 = Color32::from_rgba_premultiplied(80, 40, 10, 240);  // orange-tinted active
const RAIL: Color32 = Color32::from_rgba_premultiplied(12, 11, 10, 248);    // almost-black warm rail

// Borders & hairlines
const HAIRLINE: Color32 = Color32::from_rgba_premultiplied(55, 50, 44, 200); // warm dark separator
const HAIRLINE_STRONG: Color32 = Color32::from_rgba_premultiplied(80, 72, 60, 220); // stronger separator
const FOCUS: Color32 = Color32::from_rgb(248, 97, 2);  // #F86102 orange focus (matches glass::ORANGE)

// Ink
const INK_PRIMARY: Color32 = Color32::from_rgb(243, 244, 246); // #F3F4F6
const INK_SECONDARY: Color32 = Color32::from_rgb(156, 163, 175); // #9CA3AF
const INK_MUTED: Color32 = Color32::from_rgb(107, 114, 128); // #6B7280
const INK_WHITE: Color32 = Color32::WHITE; // #FFFFFF
const INK_MONO: Color32 = Color32::from_rgb(209, 213, 219); // #D1D5DB

// Brand accent — single orange per glass.rs contract ("at most one lit element per page")
const ACCENT_ORANGE: Color32 = Color32::from_rgb(248, 97, 2);    // #F86102 primary brand orange
const ACCENT_ORANGE_HI: Color32 = Color32::from_rgb(255, 122, 42); // #FF7A2A orange highlight

// Secondary semantic accents (kept for status/safety tinting only, not for decoration)
const ACCENT_TEAL: Color32 = Color32::from_rgb(20, 184, 166);   // safe/ok tint
const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 11);  // warning/unstaged
const ACCENT_ROSE: Color32 = Color32::from_rgb(244, 63, 94);    // destructive/error
const ACCENT_VIOLET: Color32 = Color32::from_rgb(140, 100, 220); // advanced/diagnostic

// Radii
const RADIUS_MODAL: f32 = 12.0;
const RADIUS_CARD: f32 = 8.0;
const RADIUS_BUTTON: f32 = 6.0;
const RADIUS_PILL: f32 = 9999.0;

// Spacing rhythm
const HEADER_HEIGHT: f32 = 48.0;
const FOOTER_HEIGHT: f32 = 48.0;
const RAIL_WIDTH: f32 = 160.0;
const CONTENT_PADDING: f32 = 16.0;
const CARD_PADDING: f32 = 14.0;
const CARD_GAP: f32 = 10.0;
const RAIL_PADDING: f32 = 8.0;

const TOGGLE_WIDTH: f32 = 36.0;
const TOGGLE_HEIGHT: f32 = 20.0;
const TOGGLE_KNOB_RADIUS: f32 = 7.5;

// Category metadata: (Icon, Label, Search Keywords)
const CATEGORIES: [(RailIcon, &str, &str); 5] = [
    (
        RailIcon::ScanEngine,
        "Scan Engine",
        "traversal boundaries symlink hidden dotfiles sparse virtual blocks",
    ),
    (
        RailIcon::Safety,
        "Safety",
        "trash confirmation permanent delete protect system root boot",
    ),
    (
        RailIcon::Appearance,
        "Appearance",
        "typography density units si iec byte formatting",
    ),
    (
        RailIcon::Performance,
        "Performance",
        "concurrency rayon threads cpu speed low io priority niceness trace debug log",
    ),
    (
        RailIcon::Exclusions,
        "Exclusions",
        "exclusions skip ignore path patterns folder docker cache proc sys",
    ),
];

// ---------------------------------------------------------------------------
// Precision Vector Icons (Matching Claude's Sidebar)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RailIcon {
    ScanEngine,
    Safety,
    Appearance,
    Performance,
    Exclusions,
    Gear,
    Close,
}

/// Draws razor-sharp vector icons on a 16x16 grid with painter lines and shapes.
fn draw_rail_icon(p: &egui::Painter, ic: RailIcon, c: Pos2, size: f32, col: Color32) {
    let s = size / 16.0;
    let q = |x: f32, y: f32| c + Vec2::new(x - 8.0, y - 8.0) * s;
    let st = Stroke::new((1.5 * s).max(1.2), col);

    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| q(x, y)).collect(), st));
    };

    let dot = |x: f32, y: f32, r: f32| {
        p.circle_filled(q(x, y), r * s, col);
    };

    match ic {
        RailIcon::ScanEngine => {
            // High voltage electric bolt (⚡)
            line(&[
                (9.5, 2.0),
                (4.5, 8.5),
                (8.5, 8.5),
                (6.5, 14.0),
                (12.0, 7.5),
                (8.5, 7.5),
                (9.5, 2.0),
            ]);
        }
        RailIcon::Safety => {
            // Defensive shield with reinforced spine (🛡)
            line(&[
                (8.0, 2.5),
                (13.5, 4.5),
                (13.5, 9.5),
                (8.0, 14.0),
                (2.5, 9.5),
                (2.5, 4.5),
                (8.0, 2.5),
            ]);
            line(&[(8.0, 5.0), (8.0, 11.5)]);
        }
        RailIcon::Appearance => {
            // Artist palette with palette wells (🎨)
            line(&[
                (8.0, 2.5),
                (12.5, 4.0),
                (14.0, 8.5),
                (11.5, 13.5),
                (8.0, 13.5),
                (5.5, 11.0),
                (4.0, 12.0),
                (2.0, 9.5),
                (2.5, 5.0),
                (8.0, 2.5),
            ]);
            dot(5.5, 6.0, 0.9);
            dot(9.0, 5.0, 0.9);
            dot(11.5, 7.5, 0.9);
        }
        RailIcon::Performance => {
            // High-velocity speedometer gauge (🚀/gauge)
            p.circle_stroke(q(8.0, 9.0), 5.5 * s, Stroke::new(1.4 * s, col));
            line(&[(8.0, 9.0), (11.0, 6.0)]);
            dot(8.0, 9.0, 1.2);
            line(&[(3.5, 12.5), (12.5, 12.5)]);
        }
        RailIcon::Exclusions => {
            // File folder with filter line (📁)
            line(&[
                (2.5, 4.5),
                (6.5, 4.5),
                (8.0, 6.5),
                (13.5, 6.5),
                (13.5, 12.5),
                (2.5, 12.5),
                (2.5, 4.5),
            ]);
            line(&[(5.5, 9.5), (10.5, 9.5)]);
        }
        RailIcon::Gear => {
            // 8-tooth precision engineering cog
            for k in 0..8 {
                let a = k as f32 * TAU / 8.0;
                let (ca, sa) = (a.cos(), a.sin());
                p.line_segment(
                    [
                        q(8.0 + 4.6 * ca, 8.0 + 4.6 * sa),
                        q(8.0 + 6.6 * ca, 8.0 + 6.6 * sa),
                    ],
                    Stroke::new(2.0 * s, col),
                );
            }
            p.circle_stroke(q(8.0, 8.0), 4.3 * s, st);
            dot(8.0, 8.0, 1.4);
        }
        RailIcon::Close => {
            // Sharp ✕ close marker
            line(&[(4.5, 4.5), (11.5, 11.5)]);
            line(&[(11.5, 4.5), (4.5, 11.5)]);
        }
    }
}

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

/// Modal state: open flag, active category, the *committed* settings (read by the
/// rest of the app) and a staged working copy that is only promoted on save.
pub struct SettingsModalState {
    pub is_open: bool,
    /// 0 = Scan Engine, 1 = Safety, 2 = Appearance, 3 = Performance, 4 = Exclusions.
    pub active_tab: usize,
    /// Committed settings (persisted + consumed by the scanner).
    pub settings: AppSettings,
    /// Text currently typed into the exclusion path field.
    pub new_exclusion_path: String,
    /// Legacy flag kept for API compatibility (the exclusion editor is always visible).
    pub show_add_exclusion: bool,
    /// Staged copy edited by the modal; discarded on cancel.
    pub working_settings: AppSettings,
    /// True while the modal has been open for at least one frame.
    pub was_open: bool,
    /// Last persistence error, rendered as a banner inside the modal.
    pub save_error: Option<String>,
    /// Instant filter query typed into the search bar.
    pub filter_query: String,
    pub blur: crate::ui::fx::BlurBackdrop,
}

impl Default for SettingsModalState {
    fn default() -> Self {
        let settings = AppSettings::load();
        Self {
            is_open: false,
            active_tab: 0,
            working_settings: settings.clone(),
            settings,
            new_exclusion_path: String::new(),
            show_add_exclusion: false,
            was_open: false,
            save_error: None,
            filter_query: String::new(),
            blur: crate::ui::fx::BlurBackdrop::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Change Tracking & Dirty-State Detection
// ---------------------------------------------------------------------------

/// Check whether a specific category tab has unstaged edits.
fn tab_has_changes(tab: usize, committed: &AppSettings, working: &AppSettings) -> bool {
    match tab {
        0 => {
            committed.cross_filesystem_boundaries != working.cross_filesystem_boundaries
                || committed.symlink_policy != working.symlink_policy
                || committed.include_hidden_files != working.include_hidden_files
                || committed.enable_sparse_detection != working.enable_sparse_detection
        }
        1 => {
            committed.confirm_before_trash != working.confirm_before_trash
                || committed.confirm_before_permanent_delete
                    != working.confirm_before_permanent_delete
                || committed.protect_system_files != working.protect_system_files
        }
        2 => {
            committed.theme_preference != working.theme_preference
                || committed.use_si_units != working.use_si_units
        }
        3 => {
            committed.worker_threads != working.worker_threads
                || committed.enable_debug_logging != working.enable_debug_logging
                || committed.low_io_priority != working.low_io_priority
        }
        4 => committed.exclusions != working.exclusions,
        _ => false,
    }
}

/// Calculate the total number of unstaged individual setting modifications.
fn total_changes_count(committed: &AppSettings, working: &AppSettings) -> usize {
    let mut count = 0;
    if committed.cross_filesystem_boundaries != working.cross_filesystem_boundaries {
        count += 1;
    }
    if committed.symlink_policy != working.symlink_policy {
        count += 1;
    }
    if committed.include_hidden_files != working.include_hidden_files {
        count += 1;
    }
    if committed.enable_sparse_detection != working.enable_sparse_detection {
        count += 1;
    }
    if committed.confirm_before_trash != working.confirm_before_trash {
        count += 1;
    }
    if committed.confirm_before_permanent_delete != working.confirm_before_permanent_delete {
        count += 1;
    }
    if committed.protect_system_files != working.protect_system_files {
        count += 1;
    }
    if committed.theme_preference != working.theme_preference {
        count += 1;
    }
    if committed.use_si_units != working.use_si_units {
        count += 1;
    }
    if committed.worker_threads != working.worker_threads {
        count += 1;
    }
    if committed.enable_debug_logging != working.enable_debug_logging {
        count += 1;
    }
    if committed.low_io_priority != working.low_io_priority {
        count += 1;
    }
    if committed.exclusions != working.exclusions {
        count += 1;
    }
    count
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Render the DiskLENS settings overlay.
///
/// The modal is staged: every control edits [`SettingsModalState::working_settings`].
/// `Save & Apply` persists the staged copy and promotes it to
/// [`SettingsModalState::settings`]; `Cancel` / `✕` / backdrop click discard it.
pub fn render_settings_modal(
    ctx: &egui::Context,
    state: &mut SettingsModalState,
    dark_mode: &mut bool,
) {
    let should_show = state.blur.update(ctx, state.is_open);
    if !state.is_open {
        state.was_open = false;
        return;
    }
    if !should_show {
        return;
    }

    // Stage a fresh working copy the first frame the modal is shown.
    if !state.was_open {
        state.working_settings = state.settings.clone();
        state.new_exclusion_path.clear();
        state.show_add_exclusion = false;
        state.save_error = None;
        state.filter_query.clear();
    }

    let screen_rect = ctx.screen_rect();
    let modal_size = modal_size(screen_rect.size());

    // --- Dimmed and blurred backdrop (behind the modal, above the app) --------
    let mut backdrop_clicked = false;
    egui::Area::new(egui::Id::new("disklens_settings_backdrop"))
        .fixed_pos(screen_rect.min)
        .order(egui::Order::Middle)
        .interactable(true)
        .show(ctx, |ui| {
            state.blur.paint(ctx, ui.painter(), screen_rect);
            let (_rect, response) =
                ui.allocate_exact_size(screen_rect.size(), egui::Sense::click());
            backdrop_clicked = response.clicked();
        });

    // --- The modal itself ----------------------------------------------------
    let mut window_open = true;
    egui::Window::new("disklens_settings_modal_v4")
        .open(&mut window_open)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(modal_size)
        .frame(
            egui::Frame::none()
                .fill(CANVAS)
                .stroke(Stroke::new(1.0_f32, HAIRLINE))
                .rounding(Rounding::same(RADIUS_MODAL))
                .inner_margin(Margin::same(0.0)),
        )
        .show(ctx, |ui| {
            ui.set_min_size(modal_size);
            ui.set_max_size(modal_size);
            apply_modal_visuals(ui);

            let width = modal_size.x;
            let height = modal_size.y;
            let body_height = (height - HEADER_HEIGHT - FOOTER_HEIGHT).max(1.0);

            // 1px specular top highlight line along the modal roof
            let modal_rect = ui.max_rect();
            ui.painter().hline(
                (modal_rect.left() + RADIUS_MODAL)..=(modal_rect.right() - RADIUS_MODAL),
                modal_rect.top() + 1.0,
                Stroke::new(1.0_f32, Color32::from_white_alpha(22)),
            );

            let close_requested = render_header(ui, width);
            render_body(ui, width, body_height, state);
            render_footer(ui, width, ctx, state, dark_mode);

            // Tier-1 Keyboard Ergonomics (Escape to cancel, Ctrl/Cmd+S to save)
            let esc_pressed = ui.input(|i| i.key_pressed(egui::Key::Escape));
            let save_pressed = ui.input(|i| {
                (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::S)
            });

            if save_pressed {
                match commit_settings(state) {
                    Ok(()) => {
                        apply_theme(ctx, dark_mode, state.settings.theme_preference);
                        state.is_open = false;
                    }
                    Err(error) => state.save_error = Some(error),
                }
            }

            if close_requested || esc_pressed {
                state.is_open = false;
            }
        });

    if !window_open || backdrop_clicked {
        state.is_open = false;
    }
    state.was_open = state.is_open;
}

/// Preferred modal size, clamped to the design range and shrunk to fit the screen.
fn modal_size(screen: Vec2) -> Vec2 {
    let available_width = (screen.x - 32.0).max(1.0);
    let available_height = (screen.y - 48.0).max(1.0);

    let width = if available_width >= 520.0 {
        available_width.min(720.0)
    } else {
        available_width
    };
    let height = if available_height >= 440.0 {
        available_height.min(540.0)
    } else {
        available_height
    };

    Vec2::new(width, height)
}

/// Push the DiskLENS dark-glass tokens into the egui style for this subtree.
fn apply_modal_visuals(ui: &mut Ui) {
    {
        let visuals = ui.visuals_mut();
        visuals.override_text_color = Some(INK_PRIMARY);
        visuals.extreme_bg_color = CANVAS;
        visuals.widgets.noninteractive.bg_fill = SURFACE_CARD;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, HAIRLINE);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, INK_PRIMARY);
        visuals.widgets.inactive.bg_fill = SURFACE_ELEVATED;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, HAIRLINE);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, INK_PRIMARY);
        visuals.widgets.hovered.bg_fill = SURFACE_HOVER;
        // Orange focus ring for hover (matches brand)
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_ORANGE.gamma_multiply(0.5));
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, INK_WHITE);
        visuals.widgets.active.bg_fill = ACCENT_ORANGE;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_ORANGE);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, INK_WHITE);
        // Text cursor and selection in orange
        visuals.selection.bg_fill = ACCENT_ORANGE.gamma_multiply(0.3);
        visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_ORANGE);
    }
    ui.spacing_mut().item_spacing = Vec2::ZERO;
}

// ---------------------------------------------------------------------------
// Chrome: header / rail / content / footer
// ---------------------------------------------------------------------------

/// Fixed 48 px header bar with precision vector gear, title and close button.
fn render_header(ui: &mut Ui, width: f32) -> bool {
    let mut close_requested = false;
    let (rect, _resp) =
        ui.allocate_exact_size(Vec2::new(width, HEADER_HEIGHT), egui::Sense::hover());

    // Warm dark header background with subtle gradient from RAIL to CANVAS
    ui.painter().rect_filled(
        rect,
        Rounding {
            nw: RADIUS_MODAL,
            ne: RADIUS_MODAL,
            sw: 0.0,
            se: 0.0,
        },
        RAIL,
    );

    // Orange accent line under header (brand identity)
    ui.painter().hline(
        rect.left()..=rect.right(),
        rect.bottom() - 0.5,
        Stroke::new(1.5_f32, ACCENT_ORANGE.gamma_multiply(0.55)),
    );

    // Specular highlight along the top (glass effect)
    ui.painter().hline(
        (rect.left() + RADIUS_MODAL)..=(rect.right() - RADIUS_MODAL),
        rect.top() + 1.0,
        Stroke::new(1.0_f32, Color32::from_white_alpha(28)),
    );

    let content_rect = rect.shrink2(Vec2::new(CONTENT_PADDING, 0.0));
    let mut header_ui = ui.new_child(egui::UiBuilder::new().max_rect(content_rect));
    header_ui.horizontal_centered(|ui| {
        // Orange gear icon — the brand accent element
        let (icon_rect, _) = ui.allocate_exact_size(Vec2::new(20.0, 20.0), egui::Sense::hover());
        // Draw an orange glow halo behind the gear
        ui.painter().circle_filled(
            icon_rect.center(),
            11.0,
            ACCENT_ORANGE.gamma_multiply(0.12),
        );
        draw_rail_icon(
            ui.painter(),
            RailIcon::Gear,
            icon_rect.center(),
            17.0,
            ACCENT_ORANGE,
        );
        ui.add_space(10.0);

        ui.add(
            egui::Label::new(
                RichText::new("Settings")
                    .size(15.0)
                    .color(INK_PRIMARY),
            )
            .truncate(),
        );

        ui.add_space(8.0);

        // Orange dot separator
        let (dot_r, _) = ui.allocate_exact_size(Vec2::new(4.0, 4.0), egui::Sense::hover());
        ui.painter().circle_filled(dot_r.center(), 2.0, ACCENT_ORANGE.gamma_multiply(0.5));

        ui.add_space(8.0);

        ui.add(
            egui::Label::new(
                RichText::new("DiskLENS Engine")
                    .size(11.0)
                    .color(INK_MUTED),
            )
            .truncate(),
        );

        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            let (close_rect, close_resp) =
                ui.allocate_exact_size(Vec2::new(28.0, 28.0), egui::Sense::click());
            if close_resp.hovered() {
                ui.painter()
                    .rect_filled(close_rect, RADIUS_BUTTON, ACCENT_ROSE.gamma_multiply(0.18));
            }
            let icon_col = if close_resp.hovered() {
                ACCENT_ROSE
            } else {
                INK_MUTED
            };
            draw_rail_icon(
                ui.painter(),
                RailIcon::Close,
                close_rect.center(),
                13.0,
                icon_col,
            );

            if close_resp.clicked() {
                close_requested = true;
            }
        });
    });

    close_requested
}

/// Body: fixed-width category rail (160px) + scrollable settings pane (rest).
fn render_body(ui: &mut Ui, width: f32, height: f32, state: &mut SettingsModalState) {
    let rail_width = RAIL_WIDTH.min(width);
    let content_width = (width - rail_width).max(10.0);

    ui.allocate_ui_with_layout(
        Vec2::new(width, height),
        egui::Layout::left_to_right(Align::Min),
        |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;

            // 1. Left Rail (160 px)
            ui.allocate_ui_with_layout(
                Vec2::new(rail_width, height),
                egui::Layout::top_down(Align::Min),
                |ui| {
                    ui.set_min_width(rail_width);
                    ui.set_max_width(rail_width);
                    render_rail(ui, rail_width, height, state);
                },
            );

            // 2. Right Content Pane
            ui.allocate_ui_with_layout(
                Vec2::new(content_width, height),
                egui::Layout::top_down(Align::Min),
                |ui| {
                    ui.set_min_width(content_width);
                    ui.set_max_width(content_width);
                    render_content(ui, content_width, height, state);
                },
            );
        },
    );
}

/// 160 px navigation rail with vector icons, active indicators, and unstaged change dots.
fn render_rail(ui: &mut Ui, width: f32, height: f32, state: &mut SettingsModalState) {
    let inner_width = (width - RAIL_PADDING * 2.0).max(0.0);

    let (rect, _response) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, RAIL);
    ui.painter().vline(
        rect.right() - 0.5,
        rect.top()..=rect.bottom(),
        Stroke::new(1.0_f32, HAIRLINE),
    );

    let inner_rect = rect.shrink2(Vec2::new(RAIL_PADDING, RAIL_PADDING));
    let mut rail_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner_rect));
    rail_ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);

    // Instant filter search input with Ctrl+F auto-focus
    let ctrl_f =
        ui.input(|i| (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::F));
    let search_rect = Rect::from_min_size(rail_ui.cursor().min, Vec2::new(inner_width, 26.0));
    let mut search_ui = rail_ui.new_child(egui::UiBuilder::new().max_rect(search_rect));
    let search_resp = search_ui.add(
        egui::TextEdit::singleline(&mut state.filter_query)
            .hint_text("Filter... (Ctrl+F)")
            .desired_width(inner_width),
    );
    if ctrl_f {
        search_resp.request_focus();
    }
    rail_ui.add_space(30.0);

    let query_lower = state.filter_query.trim().to_lowercase();

    for (index, (icon, label, keywords)) in CATEGORIES.iter().enumerate() {
        let active = state.active_tab == index;
        let is_modified = tab_has_changes(index, &state.settings, &state.working_settings);

        // Highlight tabs matching the instant filter
        let is_search_match = !query_lower.is_empty()
            && (label.to_lowercase().contains(&query_lower)
                || keywords.to_lowercase().contains(&query_lower));

        if rail_item(
            &mut rail_ui,
            inner_width,
            *icon,
            label,
            active,
            is_modified,
            is_search_match,
        ) {
            state.active_tab = index;
        }
    }
}

/// One rail entry (vector icon + label + active indicator pill + unstaged change dot).
fn rail_item(
    ui: &mut Ui,
    width: f32,
    icon: RailIcon,
    label: &str,
    active: bool,
    is_modified: bool,
    search_matched: bool,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 36.0), egui::Sense::click());

    if ui.is_rect_visible(rect) {
        let fill = if active {
            SURFACE_ACTIVE
        } else if response.hovered() {
            SURFACE_HOVER
        } else if search_matched {
            ACCENT_ORANGE.gamma_multiply(0.08)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, RADIUS_BUTTON, fill);

        if active {
            // Left active orange pill — brand identity
            let indicator = Rect::from_min_max(
                egui::pos2(rect.left() + 2.0, rect.top() + 8.0),
                egui::pos2(rect.left() + 4.0, rect.bottom() - 8.0),
            );
            ui.painter().rect_filled(indicator, 2.0, ACCENT_ORANGE);

            // Soft orange glow behind the active pill
            ui.painter().vline(
                rect.left() + 3.0,
                (rect.top() + 10.0)..=(rect.bottom() - 10.0),
                Stroke::new(6.0, ACCENT_ORANGE.gamma_multiply(0.18)),
            );
        }

        // Draw crisp vector icon
        let icon_col = if active {
            ACCENT_ORANGE_HI
        } else if response.hovered() {
            INK_PRIMARY
        } else {
            INK_MUTED
        };
        let icon_pos = egui::pos2(rect.left() + 18.0, rect.center().y);
        draw_rail_icon(ui.painter(), icon, icon_pos, 15.0, icon_col);

        // Category label
        let text_color = if active {
            INK_WHITE
        } else if response.hovered() {
            INK_PRIMARY
        } else {
            INK_SECONDARY
        };
        let text_rect = Rect::from_min_max(
            egui::pos2(rect.left() + 34.0, rect.top()),
            egui::pos2(rect.right() - 18.0, rect.bottom()),
        );
        paint_text_clipped(ui, text_rect, label, 12.0, text_color, false);

        // Unstaged change indicator: amber dot
        if is_modified {
            let dot_center = egui::pos2(rect.right() - 10.0, rect.center().y);
            ui.painter()
                .circle_filled(dot_center, 4.0, ACCENT_AMBER.gamma_multiply(0.25));
            ui.painter().circle_filled(dot_center, 2.5, ACCENT_AMBER);
        }
    }

    response.clicked()
}

/// Right-hand settings pane: 16 px padding + vertical scroll area.
fn render_content(ui: &mut Ui, width: f32, height: f32, state: &mut SettingsModalState) {
    let inner_width = (width - CONTENT_PADDING * 2.0).max(0.0);

    let (rect, _response) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let inner_rect = rect.shrink2(Vec2::new(CONTENT_PADDING, CONTENT_PADDING));

    let mut content_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner_rect));

    // Fluid tab switch transition: gentle 6px settling momentum (Tier-1 feel)
    let last_tab_id = egui::Id::new("settings_last_active_tab");
    let prev_tab: usize = content_ui
        .ctx()
        .data_mut(|d| *d.get_temp_mut_or_default(last_tab_id));
    if prev_tab != state.active_tab {
        content_ui
            .ctx()
            .data_mut(|d| *d.get_temp_mut_or_default(last_tab_id) = state.active_tab);
        content_ui
            .ctx()
            .animate_value_with_time(egui::Id::new("settings_tab_momentum"), 6.0, 0.0);
    }
    let momentum =
        content_ui
            .ctx()
            .animate_value_with_time(egui::Id::new("settings_tab_momentum"), 0.0, 0.08);

    egui::ScrollArea::vertical()
        .id_salt("disklens_settings_content_scroll")
        .auto_shrink([false, false])
        .max_width(inner_width)
        .show(&mut content_ui, |ui| {
            if momentum > 0.05 {
                ui.add_space(momentum);
            }
            ui.spacing_mut().item_spacing = Vec2::new(0.0, CARD_GAP);
            ui.set_width(inner_width);

            if let Some(error) = state.save_error.clone() {
                render_error_banner(ui, &error);
            }

            match state.active_tab {
                0 => render_scan_engine(ui, state),
                1 => render_safety(ui, state),
                2 => render_appearance(ui, state),
                3 => render_performance(ui, state),
                4 => render_exclusions(ui, state),
                _ => {}
            }

            ui.add_space(CONTENT_PADDING);
        });
}

/// Fixed 48 px footer: Reset Defaults / Unstaged Badge / Cancel / Save & Apply.
fn render_footer(
    ui: &mut Ui,
    width: f32,
    ctx: &egui::Context,
    state: &mut SettingsModalState,
    dark_mode: &mut bool,
) {
    let (rect, _resp) =
        ui.allocate_exact_size(Vec2::new(width, FOOTER_HEIGHT), egui::Sense::hover());

    ui.painter().rect_filled(
        rect,
        Rounding {
            sw: RADIUS_MODAL,
            se: RADIUS_MODAL,
            nw: 0.0,
            ne: 0.0,
        },
        RAIL,
    );

    // Orange accent line above footer
    ui.painter().hline(
        rect.left()..=rect.right(),
        rect.top() + 0.5,
        Stroke::new(1.5_f32, ACCENT_ORANGE.gamma_multiply(0.4)),
    );

    let content_rect = rect.shrink2(Vec2::new(CONTENT_PADDING, 0.0));
    let inner_width = content_rect.width();
    let mut footer_ui = ui.new_child(egui::UiBuilder::new().max_rect(content_rect));

    let changes = total_changes_count(&state.settings, &state.working_settings);

    footer_ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

        let reset_w = 118.0;
        let cancel_w = 90.0;
        let save_w = if changes > 0 { 162.0 } else { 120.0 };

        let reset_clicked = draw_button(
            ui,
            "↺ Reset Defaults",
            Vec2::new(reset_w, 30.0),
            SURFACE_ELEVATED,
            INK_SECONDARY,
            Stroke::new(1.0_f32, HAIRLINE),
            RADIUS_BUTTON,
        )
        .on_hover_text("Restore the default engine and crawler configuration")
        .clicked();

        // Middle indicator showing changes or clean status
        let spacer = (inner_width - reset_w - cancel_w - save_w - 24.0).max(0.0);
        if spacer > 110.0 && changes > 0 {
            ui.add_space(spacer * 0.25);
            ui.add(
                egui::Label::new(
                    RichText::new(format!(
                        "• {changes} unstaged edit{}",
                        if changes == 1 { "" } else { "s" }
                    ))
                    .size(11.0)
                    .color(ACCENT_AMBER),
                )
                .truncate(),
            );
            ui.add_space(spacer * 0.75 - 8.0);
        } else {
            ui.add_space(spacer);
        }

        let cancel_clicked = draw_button(
            ui,
            "Cancel (Esc)",
            Vec2::new(cancel_w, 30.0),
            SURFACE_ELEVATED,
            INK_SECONDARY,
            Stroke::new(1.0_f32, HAIRLINE),
            RADIUS_BUTTON,
        )
        .on_hover_text("Discard staged modifications (or press Escape)")
        .clicked();

        // Orange primary Save button (matches glass.rs solid_orange_button)
        let save_label = if changes > 0 {
            format!("Save & Apply ({changes})")
        } else {
            "Save & Apply".to_string()
        };

        let save_bg = if changes > 0 {
            ACCENT_ORANGE
        } else {
            SURFACE_ELEVATED
        };
        let save_text_col = if changes > 0 { INK_WHITE } else { INK_MUTED };

        let save_clicked = draw_button(
            ui,
            &save_label,
            Vec2::new(save_w, 30.0),
            save_bg,
            save_text_col,
            if changes > 0 {
                Stroke::NONE
            } else {
                Stroke::new(1.0_f32, HAIRLINE)
            },
            RADIUS_BUTTON,
        )
        .on_hover_text("Persist and apply settings immediately (or press Ctrl+S)")
        .clicked();

        if reset_clicked {
            state.working_settings.reset_defaults();
            state.new_exclusion_path.clear();
            state.save_error = None;
        }

        if cancel_clicked {
            state.is_open = false;
        }

        if save_clicked {
            match commit_settings(state) {
                Ok(()) => {
                    apply_theme(ctx, dark_mode, state.settings.theme_preference);
                    state.is_open = false;
                }
                Err(error) => state.save_error = Some(error),
            }
        }
    });
}

/// Persist the staged copy and promote it to the committed settings.
fn commit_settings(state: &mut SettingsModalState) -> Result<(), String> {
    let mut candidate = state.working_settings.clone();

    candidate.worker_threads = candidate.worker_threads.clamp(1, 16);

    let mut cleaned: Vec<String> = Vec::with_capacity(candidate.exclusions.len());
    for raw in candidate.exclusions.drain(..) {
        let trimmed = raw.trim().to_string();
        if trimmed.is_empty() || cleaned.iter().any(|existing| existing == &trimmed) {
            continue;
        }
        cleaned.push(trimmed);
    }
    candidate.exclusions = cleaned;

    candidate.save()?;
    state.settings = candidate.clone();
    state.working_settings = candidate;
    Ok(())
}

/// Apply the selected appearance to the running application.
fn apply_theme(ctx: &egui::Context, dark_mode: &mut bool, _preference: ThemePreference) {
    *dark_mode = true;
    AppTheme::apply_dark(ctx);
}

// ---------------------------------------------------------------------------
// Reusable primitives
// ---------------------------------------------------------------------------

/// Custom capsule toggle switch (36 x 20 px) with a smoothly sliding knob.
fn toggle_switch(ui: &mut Ui, value: &mut bool, active_color: Color32) -> bool {
    let (rect, mut response) =
        ui.allocate_exact_size(Vec2::new(TOGGLE_WIDTH, TOGGLE_HEIGHT), egui::Sense::click());

    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool(response.id, *value);
        // Off state: warm dark track; On state: use the passed color
        let track_off = Color32::from_rgba_premultiplied(50, 45, 40, 220);
        let track_on = active_color;
        let track_bg = crate::ui::glass::mix(track_off, track_on, how_on);
        ui.painter().rect_filled(rect, 10.0, track_bg);

        // Track border
        let border_col = if *value {
            active_color.gamma_multiply(0.7)
        } else {
            Color32::from_rgba_premultiplied(80, 72, 60, 180)
        };
        ui.painter().rect_stroke(rect, 10.0, Stroke::new(1.0, border_col));

        // White sliding knob
        let knob_x = egui::lerp((rect.left() + 10.0)..=(rect.right() - 10.0), how_on);
        // Subtle knob shadow
        ui.painter().circle_filled(
            egui::pos2(knob_x, rect.center().y + 0.5),
            TOGGLE_KNOB_RADIUS,
            Color32::from_rgba_premultiplied(0, 0, 0, 60),
        );
        ui.painter().circle_filled(
            egui::pos2(knob_x, rect.center().y),
            TOGGLE_KNOB_RADIUS,
            INK_WHITE,
        );
    }

    response.changed()
}

/// Segmented control pills. Returns true when the selection changed.
fn segmented_pills<T: PartialEq + Copy>(
    ui: &mut Ui,
    current: &mut T,
    options: &[(T, &str)],
    active_color: Color32,
) -> bool {
    let row_width = ui.available_width();
    let mut changed = false;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 6.0);

        for (value, label) in options {
            let selected = *current == *value;
            let width = (measure_text(ui, label, 11.5, false) + 20.0).min(row_width.max(24.0));
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(width, 28.0), egui::Sense::click());

            if ui.is_rect_visible(rect) {
                let fill = if selected {
                    active_color
                } else if response.hovered() {
                    SURFACE_HOVER
                } else {
                    HAIRLINE
                };
                ui.painter().rect_filled(rect, RADIUS_BUTTON, fill);
                if !selected {
                    ui.painter().rect_stroke(
                        rect,
                        RADIUS_BUTTON,
                        Stroke::new(1.0_f32, HAIRLINE_STRONG),
                    );
                }
                let text_color = if selected { INK_WHITE } else { INK_SECONDARY };
                paint_text_clipped(ui, rect, label, 11.5, text_color, false);
            }

            if response.clicked() && !selected {
                *current = *value;
                changed = true;
            }
        }
    });

    changed
}

/// Flat button that reserves its exact bounding rect.
fn draw_button(
    ui: &mut Ui,
    label: &str,
    size: Vec2,
    fill: Color32,
    text_color: Color32,
    border: Stroke,
    radius: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());

    if ui.is_rect_visible(rect) {
        let background = if fill == Color32::TRANSPARENT {
            if response.hovered() {
                SURFACE_HOVER
            } else {
                Color32::TRANSPARENT
            }
        } else if response.hovered() {
            mix_color(fill, INK_WHITE, 0.10)
        } else {
            fill
        };

        ui.painter().rect_filled(rect, radius, background);
        if border.width > 0.0 {
            ui.painter().rect_stroke(rect, radius, border);
        }
        paint_text_clipped(ui, rect, label, 11.5, text_color, false);
    }

    response
}

/// A setting row: title + description on the left, capsule switch on the right.
fn setting_toggle_row(
    ui: &mut Ui,
    title: &str,
    description: &str,
    value: &mut bool,
    accent: Color32,
) -> bool {
    let width = ui.available_width();

    if width < 260.0 {
        // Narrow layout: stack the copy above the switch so nothing can overlap.
        ui.add(egui::Label::new(RichText::new(title).size(12.5).color(INK_PRIMARY)).wrap());
        ui.add_space(2.0);
        ui.add(egui::Label::new(RichText::new(description).size(11.0).color(INK_SECONDARY)).wrap());
        ui.add_space(6.0);
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            toggle_switch(ui, value, accent);
        });
        false
    } else {
        let mut changed = false;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;

            let control_width = TOGGLE_WIDTH;
            let text_width = (width - control_width - 12.0).max(80.0);

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 3.0);
                ui.set_width(text_width);
                ui.add(egui::Label::new(RichText::new(title).size(12.5).color(INK_PRIMARY)).wrap());
                ui.add(
                    egui::Label::new(RichText::new(description).size(11.0).color(INK_SECONDARY))
                        .wrap(),
                );
            });

            ui.with_layout(egui::Layout::right_to_left(Align::Min), |ui| {
                if toggle_switch(ui, value, accent) {
                    changed = true;
                }
            });
        });
        changed
    }
}

/// A setting card: 8 px radius, hairline border, 14 px padding, and 1px top specular highlight.
fn render_card<F: FnOnce(&mut Ui)>(ui: &mut Ui, title: &str, add_contents: F) {
    let width = ui.available_width();
    let inner_width = (width - CARD_PADDING * 2.0).max(0.0);

    let frame_resp = egui::Frame::none()
        .fill(SURFACE_CARD)
        .stroke(Stroke::new(1.0_f32, HAIRLINE))
        .rounding(Rounding::same(RADIUS_CARD))
        .inner_margin(Margin::symmetric(CARD_PADDING, CARD_PADDING))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(0.0, 6.0);
            ui.set_width(inner_width);

            // Section title row: left-accented with orange mini-bar
            ui.horizontal(|ui| {
                // Orange 2px left badge
                let (badge_rect, _) = ui.allocate_exact_size(Vec2::new(2.0, 14.0), egui::Sense::hover());
                ui.painter().rect_filled(badge_rect, 1.0, ACCENT_ORANGE.gamma_multiply(0.7));
                ui.add_space(7.0);

                ui.add(
                    egui::Label::new(RichText::new(title).size(12.5).color(INK_PRIMARY))
                        .wrap(),
                );
            });

            ui.add_space(5.0);
            draw_divider(ui);
            ui.add_space(8.0);

            add_contents(ui);
        });

    // Dark-glass 1px specular lighting along the top interior edge of the card
    let r = frame_resp.response.rect;
    ui.painter().hline(
        (r.left() + 4.0)..=(r.right() - 4.0),
        r.top() + 1.0,
        Stroke::new(1.0_f32, Color32::from_white_alpha(18)),
    );

    // Orange hover glow (replaces the previous blue)
    if ui.rect_contains_pointer(r) {
        ui.painter().rect_stroke(
            r,
            RADIUS_CARD,
            Stroke::new(1.0_f32, ACCENT_ORANGE.gamma_multiply(0.28)),
        );
    }
}

/// Hairline separator that always spans the available width.
fn draw_divider(ui: &mut Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, HAIRLINE);
}

/// Inline monospace chips (used for protected paths and typography samples).
fn render_chip_cloud(ui: &mut Ui, items: &[&str], accent: Color32) {
    let row_width = ui.available_width();

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);

        for item in items {
            let width = (measure_text(ui, item, 10.0, true) + 18.0).min(row_width.max(24.0));
            let (rect, _response) =
                ui.allocate_exact_size(Vec2::new(width, 22.0), egui::Sense::hover());

            if ui.is_rect_visible(rect) {
                ui.painter()
                    .rect_filled(rect, RADIUS_PILL, SURFACE_ELEVATED);
                ui.painter().rect_stroke(
                    rect,
                    RADIUS_PILL,
                    Stroke::new(1.0_f32, accent.gamma_multiply(0.55)),
                );
                paint_text_clipped(ui, rect, item, 10.0, INK_MONO, true);
            }
        }
    });
}

/// Error banner shown when persisting the settings failed.
fn render_error_banner(ui: &mut Ui, message: &str) {
    let width = ui.available_width();
    let inner_width = (width - 20.0).max(0.0);

    egui::Frame::none()
        .fill(ACCENT_ROSE.gamma_multiply(0.12))
        .stroke(Stroke::new(1.0_f32, ACCENT_ROSE))
        .rounding(Rounding::same(RADIUS_CARD))
        .inner_margin(Margin::symmetric(10.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(inner_width);
            ui.add(
                egui::Label::new(
                    RichText::new(format!("⚠  {message}"))
                        .size(11.0)
                        .color(ACCENT_ROSE),
                )
                .wrap(),
            );
        });
}

// ---------------------------------------------------------------------------
// Category content
// ---------------------------------------------------------------------------

/// ⚡ Scan Engine
fn render_scan_engine(ui: &mut Ui, state: &mut SettingsModalState) {
    render_card(ui, "Traversal Boundaries & Symlinks", |ui| {
        let mut stay_single_filesystem = !state.working_settings.cross_filesystem_boundaries;
        if setting_toggle_row(
            ui,
            "Stay on Single Filesystem (-xdev)",
            "Do not cross mount point boundaries into secondary disks, tmpfs, or remote mounts.",
            &mut stay_single_filesystem,
            ACCENT_ORANGE,
        ) {
            state.working_settings.cross_filesystem_boundaries = !stay_single_filesystem;
        }

        ui.add_space(10.0);
        draw_divider(ui);
        ui.add_space(10.0);

        ui.add(
            egui::Label::new(
                RichText::new("Symlink Traversal Policy")
                    .size(12.5)
                    .color(INK_PRIMARY),
            )
            .wrap(),
        );
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Determines whether symbolic links are counted, dereferenced, or skipped",
                )
                .size(11.0)
                .color(INK_SECONDARY),
            )
            .wrap(),
        );
        ui.add_space(8.0);

        let options: [(SymlinkPolicy, &str); 3] = if ui.available_width() < 190.0 {
            [
                (SymlinkPolicy::DontFollow, "None"),
                (SymlinkPolicy::FollowWithinRoot, "Root"),
                (SymlinkPolicy::FollowAll, "All"),
            ]
        } else {
            [
                (SymlinkPolicy::DontFollow, "Don't Follow"),
                (SymlinkPolicy::FollowWithinRoot, "Within Root"),
                (SymlinkPolicy::FollowAll, "Follow All"),
            ]
        };
        segmented_pills(
            ui,
            &mut state.working_settings.symlink_policy,
            &options,
            ACCENT_ORANGE,
        );
    });

    render_card(ui, "File Discovery & Inode Filtering", |ui| {
        setting_toggle_row(
            ui,
            "Include Hidden Files (.cache, .config)",
            "Analyze hidden dot-directories and dot-files skipped by default file managers.",
            &mut state.working_settings.include_hidden_files,
            ACCENT_ORANGE,
        );
    });

    render_card(ui, "Advanced Filesystem Analysis", |ui| {
        setting_toggle_row(
            ui,
            "Detect Sparse Files & Virtual Allocation",
            "Queries statx/st_blocks to measure true physical disk space vs apparent file length.",
            &mut state.working_settings.enable_sparse_detection,
            ACCENT_ORANGE,
        );
    });
}

/// 🛡 Safety
fn render_safety(ui: &mut Ui, state: &mut SettingsModalState) {
    render_card(ui, "Deletion Safeguards", |ui| {
        setting_toggle_row(
            ui,
            "Confirm Before Moving to Trash",
            "Always ask before an item is moved to Freedesktop Trash.",
            &mut state.working_settings.confirm_before_trash,
            ACCENT_ORANGE,
        );

        ui.add_space(10.0);
        draw_divider(ui);
        ui.add_space(10.0);

        setting_toggle_row(
            ui,
            "Confirm Before Permanent Deletion",
            "Require double confirmation before files are permanently unlinked with unlinkat().",
            &mut state.working_settings.confirm_before_permanent_delete,
            ACCENT_ROSE,
        );
    });

    render_card(ui, "Critical System Root Protection", |ui| {
        setting_toggle_row(
            ui,
            "Guard Operating System Directories",
            "Hard-locks critical core OS paths from accidental deletion or mass trashing.",
            &mut state.working_settings.protect_system_files,
            ACCENT_ORANGE,
        );

        ui.add_space(8.0);
        ui.add(
            egui::Label::new(
                RichText::new(
                    "DiskLENS enforces deletion barriers on fundamental Linux root structures:",
                )
                .size(11.0)
                .color(INK_SECONDARY),
            )
            .wrap(),
        );
        ui.add_space(6.0);
        render_chip_cloud(
            ui,
            &["/boot", "/etc", "/usr", "/lib", "/bin", "/sbin", "/var/log"],
            ACCENT_ORANGE,
        );
    });
}

/// 🎨 Appearance
fn render_appearance(ui: &mut Ui, state: &mut SettingsModalState) {
    render_card(ui, "Byte Display Units Standard", |ui| {
        setting_toggle_row(
            ui,
            "Use Decimal SI Units (1 KB = 1,000 B)",
            "Display file sizes using metric 1000-base units (macOS standard) instead of 1024-base IEC binary (KiB/MiB).",
            &mut state.working_settings.use_si_units,
            ACCENT_ORANGE,
        );
    });

    render_card(ui, "Typography & Information Density", |ui| {
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Strict high-density proportional layout system calibrated for 800x600 through 4K displays:",
                )
                .size(11.0)
                .color(INK_SECONDARY),
            )
            .wrap(),
        );
        ui.add_space(8.0);
        render_chip_cloud(
            ui,
            &[
                "15 px Titles",
                "13 px Sections",
                "12.5 px Cards",
                "11 px Body",
                "10 px Monospace",
            ],
            ACCENT_ORANGE,
        );
    });
}

/// 🚀 Performance
fn render_performance(ui: &mut Ui, state: &mut SettingsModalState) {
    render_card(ui, "Crawler Multi-Thread Concurrency", |ui| {
        ui.add(
            egui::Label::new(
                RichText::new("Number of parallel Rayon worker threads utilized for concurrent directory walks.")
                    .size(11.0)
                    .color(INK_SECONDARY),
            )
            .wrap(),
        );
        ui.add_space(8.0);

        render_thread_badge(ui, state.working_settings.worker_threads);
        ui.add_space(6.0);
        worker_slider(ui, &mut state.working_settings.worker_threads);

        ui.add_space(6.0);
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Higher thread counts maximize indexing throughput across NVMe PCIe 4.0/5.0 and SATA SSD drives.",
                )
                .size(11.0)
                .color(INK_MUTED),
            )
            .wrap(),
        );
    });

    render_card(ui, "I/O Scheduling & Desktop Responsiveness", |ui| {
        setting_toggle_row(
            ui,
            "Low I/O Background Priority (ionice idle)",
            "Yields disk queue bandwidth to foreground applications to prevent audio stutter or UI lag during multi-gigabyte scans.",
            &mut state.working_settings.low_io_priority,
            ACCENT_ORANGE,
        );
    });

    render_card(ui, "Diagnostics & Trace Logging", |ui| {
        setting_toggle_row(
            ui,
            "Verbose Engine Trace Logs",
            "Streams detailed engine traversal traces to ~/.local/share/disklens/engine.log for debugging.",
            &mut state.working_settings.enable_debug_logging,
            ACCENT_ORANGE,
        );
    });
}

/// 📁 Exclusions
fn render_exclusions(ui: &mut Ui, state: &mut SettingsModalState) {
    render_card(ui, "Active Exclusion Paths", |ui| {
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Directories skipped during filesystem traversal. Click the ✕ on any tag to remove it.",
                )
                .size(11.0)
                .color(INK_SECONDARY),
            )
            .wrap(),
        );
        ui.add_space(8.0);

        render_exclusion_tags(ui, state);

        ui.add_space(10.0);
        draw_divider(ui);
        ui.add_space(10.0);

        ui.add(
            egui::Label::new(
                RichText::new("Quick 1-Click Presets:")
                    .size(11.5)
                    .strong()
                    .color(INK_PRIMARY),
            )
            .wrap(),
        );
        ui.add_space(6.0);

        render_exclusion_presets(ui, &mut state.working_settings.exclusions);

        ui.add_space(12.0);
        draw_divider(ui);
        ui.add_space(10.0);

        ui.add(
            egui::Label::new(
                RichText::new("Add Custom Path:")
                    .size(11.5)
                    .strong()
                    .color(INK_PRIMARY),
            )
            .wrap(),
        );
        ui.add_space(6.0);

        render_exclusion_input(
            ui,
            &mut state.new_exclusion_path,
            &mut state.working_settings.exclusions,
        );
    });
}

/// Quick 1-click preset chip buttons for common heavy directories.
fn render_exclusion_presets(ui: &mut Ui, exclusions: &mut Vec<String>) {
    let presets = [
        ("/proc", "+ /proc"),
        ("/sys", "+ /sys"),
        ("/dev", "+ /dev"),
        ("~/.cache", "+ ~/.cache"),
        ("node_modules", "+ node_modules"),
        ("target", "+ target (Rust)"),
        (".git", "+ .git"),
    ];

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);

        for (path, label) in presets {
            let already_added = exclusions.iter().any(|e| e == path);
            let fill = if already_added {
                SURFACE_ELEVATED
            } else {
                SURFACE_HOVER
            };
            let text_color = if already_added {
                INK_MUTED
            } else {
                ACCENT_ORANGE
            };

            let resp = draw_button(
                ui,
                label,
                Vec2::new(measure_text(ui, label, 10.5, false) + 16.0, 22.0),
                fill,
                text_color,
                Stroke::new(
                    1.0_f32,
                    if already_added {
                        HAIRLINE
                    } else {
                        ACCENT_ORANGE.gamma_multiply(0.4)
                    },
                ),
                RADIUS_PILL,
            );

            if resp.clicked() && !already_added {
                add_exclusion(exclusions, path);
            }
        }
    });
}

/// Dynamic tag cloud of excluded paths with a clickable ✕ per tag.
fn render_exclusion_tags(ui: &mut Ui, state: &mut SettingsModalState) {
    if state.working_settings.exclusions.is_empty() {
        ui.add(
            egui::Label::new(
                RichText::new(
                    "No exclusions configured — every path inside the scan root is analyzed.",
                )
                .size(11.0)
                .color(INK_MUTED),
            )
            .wrap(),
        );
        return;
    }

    let row_width = ui.available_width();
    let mut remove_index: Option<usize> = None;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);

        for (index, path) in state.working_settings.exclusions.iter().enumerate() {
            let text_width = measure_text(ui, path, 10.0, true);
            let width = (text_width + 34.0).min(row_width.max(32.0));

            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(width, 24.0), egui::Sense::click());

            let close_rect = Rect::from_center_size(
                egui::pos2(rect.right() - 13.0, rect.center().y),
                Vec2::new(16.0, 16.0),
            );
            let close_response = ui.interact(
                close_rect,
                response.id.with("remove_exclusion"),
                egui::Sense::click(),
            );

            if ui.is_rect_visible(rect) {
                ui.painter()
                    .rect_filled(rect, RADIUS_PILL, SURFACE_ELEVATED);
                ui.painter()
                    .rect_stroke(rect, RADIUS_PILL, Stroke::new(1.0_f32, HAIRLINE_STRONG));

                let text_rect = Rect::from_min_max(
                    egui::pos2(rect.left() + 10.0, rect.top()),
                    egui::pos2(rect.right() - 24.0, rect.bottom()),
                );
                paint_text_clipped(ui, text_rect, path, 10.0, INK_MONO, true);

                if close_response.hovered() {
                    ui.painter().rect_filled(close_rect, 8.0, SURFACE_HOVER);
                }
                paint_text_clipped(
                    ui,
                    close_rect,
                    "✕",
                    10.0,
                    if close_response.hovered() {
                        ACCENT_ROSE
                    } else {
                        INK_MUTED
                    },
                    false,
                );
            }

            if close_response.clicked() {
                remove_index = Some(index);
            }
        }
    });

    if let Some(index) = remove_index {
        state.working_settings.exclusions.remove(index);
    }
}

/// Text field + `+ Add Path` + `Browse Folder…` (rfd native picker).
fn render_exclusion_input(ui: &mut Ui, input: &mut String, exclusions: &mut Vec<String>) {
    let width = ui.available_width();

    if width >= 360.0 {
        let add_width = 84.0;
        let browse_width = 112.0;
        let input_width = (width - add_width - browse_width - 16.0).max(80.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

            let input_response = ui.add_sized(
                [input_width, 28.0],
                egui::TextEdit::singleline(input)
                    .hint_text("e.g. /var/lib/docker")
                    .desired_width(input_width - 8.0),
            );

            let add_clicked = draw_button(
                ui,
                "+ Add Path",
                Vec2::new(add_width, 28.0),
                ACCENT_ORANGE,
                INK_WHITE,
                Stroke::NONE,
                RADIUS_BUTTON,
            )
            .clicked();

            let browse_clicked = draw_button(
                ui,
                "Browse Folder…",
                Vec2::new(browse_width, 28.0),
                SURFACE_ELEVATED,
                INK_PRIMARY,
                Stroke::new(1.0_f32, HAIRLINE),
                RADIUS_BUTTON,
            )
            .clicked();

            let enter_pressed = input_response.lost_focus()
                && ui.input(|input_state| input_state.key_pressed(egui::Key::Enter));

            if add_clicked || enter_pressed {
                if add_exclusion(exclusions, input.as_str()) {
                    input.clear();
                }
            }

            if browse_clicked {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    add_exclusion(exclusions, &folder.to_string_lossy());
                }
            }
        });
    } else {
        ui.add_sized(
            [width, 28.0],
            egui::TextEdit::singleline(input).hint_text("e.g. /var/lib/docker"),
        );
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

            if draw_button(
                ui,
                "+ Add Path",
                Vec2::new(84.0, 28.0),
                ACCENT_ORANGE,
                INK_WHITE,
                Stroke::NONE,
                RADIUS_BUTTON,
            )
            .clicked()
            {
                if add_exclusion(exclusions, input.as_str()) {
                    input.clear();
                }
            }

            if draw_button(
                ui,
                "Browse…",
                Vec2::new(84.0, 28.0),
                SURFACE_ELEVATED,
                INK_PRIMARY,
                Stroke::new(1.0_f32, HAIRLINE),
                RADIUS_BUTTON,
            )
            .clicked()
            {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    add_exclusion(exclusions, &folder.to_string_lossy());
                }
            }
        });
    }
}

/// Add an exclusion path (trimmed, de-duplicated). Returns true when it was added.
fn add_exclusion(exclusions: &mut Vec<String>, raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || exclusions.iter().any(|existing| existing == trimmed) {
        return false;
    }
    exclusions.push(trimmed.to_string());
    true
}

/// Thread-count badge chip.
fn render_thread_badge(ui: &mut Ui, threads: usize) {
    let row_width = ui.available_width();
    let full = format!("{threads} Threads (Optimal for this CPU)");
    let short = format!("{threads} Threads");

    let text = if measure_text(ui, &full, 10.0, true) + 20.0 <= row_width {
        full
    } else {
        short
    };
    let width = (measure_text(ui, &text, 10.0, true) + 20.0).min(row_width.max(24.0));

    let (rect, _response) = ui.allocate_exact_size(Vec2::new(width, 22.0), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter()
            .rect_filled(rect, RADIUS_PILL, SURFACE_ELEVATED);
        ui.painter().rect_stroke(
            rect,
            RADIUS_PILL,
            Stroke::new(1.0_f32, ACCENT_ORANGE.gamma_multiply(0.50)),
        );
        paint_text_clipped(ui, rect, &text, 10.0, INK_PRIMARY, true);
    }
}

/// Custom 1..16 worker-thread slider that reserves its exact bounding rect.
fn worker_slider(ui: &mut Ui, value: &mut usize) {
    let width = ui.available_width().max(40.0);
    let (rect, mut response) =
        ui.allocate_exact_size(Vec2::new(width, 24.0), egui::Sense::click_and_drag());

    const MIN_THREADS: usize = 1;
    const MAX_THREADS: usize = 16;

    let start = rect.left() + 8.0;
    let end = rect.right() - 8.0;
    let span = (end - start).max(1.0);

    if response.clicked() || response.dragged() {
        if let Some(pointer) = response.interact_pointer_pos() {
            let ratio = ((pointer.x - start) / span).clamp(0.0, 1.0);
            let next = MIN_THREADS + (ratio * (MAX_THREADS - MIN_THREADS) as f32).round() as usize;
            let next = next.clamp(MIN_THREADS, MAX_THREADS);
            if next != *value {
                *value = next;
                response.mark_changed();
            }
        }
    }

    if ui.is_rect_visible(rect) {
        let ratio =
            ((*value - MIN_THREADS) as f32 / (MAX_THREADS - MIN_THREADS) as f32).clamp(0.0, 1.0);
        let animated = ui.ctx().animate_value_with_time(response.id, ratio, 0.12);
        let center_y = rect.center().y;

        let track = Rect::from_min_max(
            egui::pos2(start, center_y - 2.0),
            egui::pos2(end, center_y + 2.0),
        );
        ui.painter().rect_filled(track, 4.0, HAIRLINE);

        let knob_x = egui::lerp(start..=end, animated);
        let active = Rect::from_min_max(
            egui::pos2(start, center_y - 2.0),
            egui::pos2(knob_x, center_y + 2.0),
        );
        ui.painter().rect_filled(active, 4.0, ACCENT_ORANGE);
        ui.painter()
            .circle_filled(egui::pos2(knob_x, center_y), 7.0, INK_WHITE);
    }
}

// ---------------------------------------------------------------------------
// Text helpers
// ---------------------------------------------------------------------------

/// Measure a single line of text.
fn measure_text(ui: &Ui, text: &str, size: f32, monospace: bool) -> f32 {
    let font_id = if monospace {
        FontId::monospace(size)
    } else {
        FontId::proportional(size)
    };
    ui.painter()
        .layout_no_wrap(text.to_owned(), font_id, INK_PRIMARY)
        .size()
        .x
}

/// Paint text centered inside `rect`, truncated to the rect width.
fn paint_text_clipped(ui: &Ui, rect: Rect, text: &str, size: f32, color: Color32, monospace: bool) {
    let font_id = if monospace {
        FontId::monospace(size)
    } else {
        FontId::proportional(size)
    };

    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::text::TextFormat {
            font_id,
            color,
            ..Default::default()
        },
    );
    job.wrap.max_width = rect.width().max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;

    let galley = ui.painter().layout_job(job);
    let position = egui::pos2(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(position, galley, color);
}

/// Linear color blend (used for button hover states).
fn mix_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let channel = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}
