use eframe::egui::{self, Color32, Margin, Rounding, Stroke, Style, Vec2, Visuals};

pub struct AppTheme;

/// Shared layout rhythm for page insets and dashboard grids (egui points).
pub mod spacing {
    pub const PAGE_VERTICAL: f32 = 10.0;
    pub const GRID_GAP: f32 = 12.0;
}

/// Tokyo Night & Modern Slate Semantic Tokens
#[derive(Clone, Copy)]
pub struct ThemeTokens {
    pub bg_base: Color32,
    pub bg_surface: Color32,
    pub bg_elevated: Color32,
    pub bg_container: Color32,
    pub bg_input: Color32,
    pub border: Color32,
    pub border_subtle: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub purple: Color32,
    pub cyan: Color32,
}

/// Centralized Liquid Glass & Aurora visual system tokens
pub mod liquid_glass {
    use eframe::egui::Color32;

    pub const CANVAS: Color32 = Color32::from_rgb(0x08, 0x0D, 0x1B);
    pub fn glass_base() -> Color32 {
        Color32::from_rgba_unmultiplied(0x10, 0x1A, 0x33, 205)
    }
    pub fn glass_elevated() -> Color32 {
        Color32::from_rgba_unmultiplied(0x17, 0x27, 0x47, 215)
    }
    pub fn glass_hover() -> Color32 {
        Color32::from_rgba_unmultiplied(0x20, 0x36, 0x5B, 228)
    }
    pub fn border_subtle() -> Color32 {
        Color32::from_rgba_unmultiplied(0x53, 0x6D, 0x9B, 65)
    }
    pub const BORDER_GLOW: Color32 = Color32::from_rgb(0x45, 0xB9, 0xFF);
    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF3, 0xF6, 0xFF);
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xB2, 0xC0, 0xDE);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x82, 0x93, 0xB8);
    pub const ACCENT_CYAN: Color32 = Color32::from_rgb(0x32, 0xD5, 0xFF);
    pub const ACCENT_BLUE: Color32 = Color32::from_rgb(0x39, 0x7B, 0xFF);
    pub const ACCENT_VIOLET: Color32 = Color32::from_rgb(0xA5, 0x6B, 0xFF);
    pub const ACCENT_MAGENTA: Color32 = Color32::from_rgb(0xFF, 0x5F, 0xB7);
    pub const ACCENT_EMERALD: Color32 = Color32::from_rgb(0x27, 0xE0, 0xB2);
    pub const ACCENT_AMBER: Color32 = Color32::from_rgb(0xFF, 0xBE, 0x69);
    pub const ACCENT_RED: Color32 = Color32::from_rgb(0xFF, 0x64, 0x7C);
    pub const ACCENT_ORANGE: Color32 = Color32::from_rgb(0xF8, 0x61, 0x02);
    pub const ACCENT_ORANGE_HI: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x2A);
    pub const ACCENT_PEACH: Color32 = Color32::from_rgb(0xFB, 0xC7, 0xA6);

    pub const R_PANEL: f32 = 16.0;
    pub const R_CARD: f32 = 14.0;
    pub const R_CONTROL: f32 = 8.0;
}

impl AppTheme {
    pub fn setup_fonts(ctx: &egui::Context) {
        let mut fonts = egui::FontDefinitions::default();

        let font_paths = [
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/truetype/ubuntu/UbuntuSans[wdth,wght].ttf",
            "/usr/share/fonts/truetype/ubuntu/Ubuntu[wdth,wght].ttf",
        ];

        for path in font_paths {
            if let Ok(font_data) = std::fs::read(path) {
                fonts.font_data.insert(
                    "system_sans".to_owned(),
                    std::sync::Arc::new(egui::FontData::from_owned(font_data)),
                );
                if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                    family.insert(0, "system_sans".to_owned());
                }
                break;
            }
        }

        // Register DejaVuSans as fallback for Unicode symbols (▲, ●, ⋮, etc.)
        let dejavu_paths = [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/snap/alacritty/165/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ];
        for path in dejavu_paths {
            if let Ok(font_data) = std::fs::read(path) {
                fonts.font_data.insert(
                    "symbol_fallback".to_owned(),
                    std::sync::Arc::new(egui::FontData::from_owned(font_data)),
                );
                if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                    family.push("symbol_fallback".to_owned());
                }
                if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                    family.push("symbol_fallback".to_owned());
                }
                break;
            }
        }

        // Register semibold font for About view headers and titles
        crate::ui::layout_kit::add_semibold(
            &mut fonts,
            include_bytes!("../assets/fonts/NotoSans-SemiBold.ttf"),
        );

        ctx.set_fonts(fonts);
    }

    pub fn tokens(dark_mode: bool) -> ThemeTokens {
        if dark_mode {
            // Liquid Glass Charcoal & Electric Orange Dark Palette
            ThemeTokens {
                bg_base: Color32::from_rgb(0x0F, 0x0F, 0x0F), // #0F0F0F Page background behind everything
                bg_surface: Color32::from_rgb(0x16, 0x16, 0x16), // #161616 Glass card base
                bg_elevated: Color32::from_rgb(0x1C, 0x1C, 0x1C), // #1C1C1C Popovers, elevated sheets
                bg_container: Color32::from_rgb(0x16, 0x16, 0x16), // #161616 Glass container
                bg_input: Color32::from_rgb(0x16, 0x16, 0x16),    // #161616 Inset wells (35% black)
                border: Color32::from_rgb(0x2B, 0x2B, 0x2B),      // #2B2B2B Solid hairlines
                border_subtle: Color32::from_rgb(0x1F, 0x1F, 0x1F), // #1F1F1F Subtle dividers
                text: Color32::from_rgb(0xF4, 0xF4, 0xF4),        // #F4F4F4 Primary crisp text
                text_secondary: Color32::from_rgb(0xD0, 0xD0, 0xD0), // #D0D0D0 Body text
                text_muted: Color32::from_rgb(0xA0, 0xA0, 0xA0),  // #A0A0A0 Labels
                accent: Color32::from_rgb(0xF8, 0x61, 0x02),      // #F86102 Primary Electric Orange
                success: Color32::from_rgb(0x6F, 0xD9, 0x8A),     // #6FD98A Success / OK
                warning: Color32::from_rgb(0xFF, 0xC6, 0x6B),     // #FFC66B Amber warning
                danger: Color32::from_rgb(0xFF, 0x8F, 0x8A),      // #FF8F8A Error text & icons
                purple: Color32::from_rgb(165, 107, 255),         // #A56BFF Aurora violet
                cyan: Color32::from_rgb(0xFB, 0xC7, 0xA6), // #FBC7A6 Peach focus / secondary accent
            }
        } else {
            // Modern Slate Light Palette - Rich, Vibrant & High Contrast
            ThemeTokens {
                bg_base: Color32::from_rgb(243, 246, 251), // Crisp soft cool gray (#F3F6FB)
                bg_surface: Color32::from_rgb(255, 255, 255), // Pure clean white (#FFFFFF)
                bg_elevated: Color32::from_rgb(248, 250, 254), // Light clean elevation (#F8FAFE)
                bg_container: Color32::from_rgb(243, 246, 252), // Clean container card background (#F3F6FC)
                bg_input: Color32::from_rgb(238, 242, 248),     // Slightly recessed well (#EEF2F8)
                border: Color32::from_rgb(219, 226, 239),       // Crisp border (#DBE2EF)
                border_subtle: Color32::from_rgb(228, 233, 242), // Subtle border (#E4E9F2)
                text: Color32::from_rgb(15, 23, 42), // Deep Obsidian Slate (WCAG AAA - 13:1 contrast against white)
                text_secondary: Color32::from_rgb(51, 65, 85), // Rich dark slate (#334155 - 8.5:1 contrast)
                text_muted: Color32::from_rgb(71, 85, 105), // Legible medium slate (#475569 - 5.5:1 contrast)
                accent: Color32::from_rgb(37, 99, 235),     // Vivid Electric Cobalt (#2563EB)
                success: Color32::from_rgb(16, 149, 69),    // Vivid Emerald Green (#109545)
                warning: Color32::from_rgb(217, 119, 6),    // Vivid Amber/Bronze (#D97706)
                danger: Color32::from_rgb(220, 38, 38),     // Vivid Crimson Red (#DC2626)
                purple: Color32::from_rgb(126, 34, 206),    // Vivid Royal Purple (#7E22CE)
                cyan: Color32::from_rgb(14, 116, 144),      // Vivid Ocean Cyan (#0E7490)
            }
        }
    }

    pub fn apply_dark(ctx: &egui::Context) {
        let mut visuals = Visuals::dark();

        // 1. Transparent Panel Fill so disklens_bg Backdrop shines through smoothly
        visuals.panel_fill = Color32::TRANSPARENT;
        visuals.window_fill = Color32::from_rgba_unmultiplied(22, 22, 25, 252); // Dark liquid-glass popups
        visuals.window_rounding = Rounding::same(12.0);
        visuals.menu_rounding = Rounding::same(10.0);
        visuals.window_stroke =
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 30));
        visuals.extreme_bg_color = Color32::from_rgba_unmultiplied(14, 14, 16, 230); // Recessed Inset Wells

        // 2. High-Contrast Typography (WCAG AA Compliant)
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(
            1.0_f32,
            Color32::from_rgb(244, 244, 244), // Primary Text: Crisp Off-White
        );
        visuals.widgets.noninteractive.bg_fill = Color32::from_rgba_unmultiplied(22, 22, 25, 225);
        visuals.widgets.noninteractive.rounding = Rounding::same(liquid_glass::R_CONTROL);
        visuals.widgets.noninteractive.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20));

        // 3. Interactive Widget Colors (Buttons, Chips, Tabs)
        visuals.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(28, 28, 32, 230);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(226, 232, 240));
        visuals.widgets.inactive.rounding = Rounding::same(liquid_glass::R_CONTROL);
        visuals.widgets.inactive.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 25));

        visuals.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(38, 38, 44, 240);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(255, 255, 255));
        visuals.widgets.hovered.rounding = Rounding::same(liquid_glass::R_CONTROL);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(248, 97, 2));

        visuals.widgets.active.bg_fill = Color32::from_rgb(248, 97, 2); // Electric Orange
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        visuals.widgets.active.rounding = Rounding::same(liquid_glass::R_CONTROL);
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(248, 97, 2));

        // 5. Distinct Table Stripes
        visuals.faint_bg_color = Color32::from_rgba_unmultiplied(22, 22, 25, 140);
        visuals.striped = true;

        visuals.override_text_color = Some(Color32::from_rgb(244, 244, 244));
        visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(248, 97, 2, 70);
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(248, 97, 2));
        visuals.window_stroke =
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 30));

        let mut style = Style::default();
        style.visuals = visuals;
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(10.0, 5.0);
        style.spacing.window_margin = Margin::same(12.0);
        style.spacing.scroll.floating = true;
        style.spacing.scroll.bar_width = 5.0_f32;
        style.spacing.scroll.floating_width = 3.0_f32;
        style.spacing.scroll.handle_min_length = 36.0_f32;
        style.spacing.scroll.bar_inner_margin = 2.0_f32;
        style.spacing.scroll.bar_outer_margin = 1.0_f32;
        style.spacing.scroll.floating_allocated_width = 0.0_f32;
        style.spacing.scroll.foreground_color = true;
        style.spacing.scroll.dormant_background_opacity = 0.0_f32;
        style.spacing.scroll.active_background_opacity = 0.0_f32;
        style.spacing.scroll.interact_background_opacity = 12.0 / 255.0;
        style.spacing.scroll.dormant_handle_opacity = 35.0 / 255.0;
        style.spacing.scroll.active_handle_opacity = 80.0 / 255.0;
        style.spacing.scroll.interact_handle_opacity = 180.0 / 255.0;

        ctx.set_style(style);
    }

    pub fn apply_light(ctx: &egui::Context) {
        let t = Self::tokens(false);
        let mut visuals = Visuals::light();

        visuals.dark_mode = false;
        visuals.override_text_color = Some(t.text);
        visuals.window_fill = t.bg_base;
        visuals.panel_fill = t.bg_base;
        visuals.faint_bg_color = Color32::from_rgb(238, 242, 249);
        visuals.extreme_bg_color = t.bg_input;

        visuals.widgets.noninteractive.bg_fill = t.bg_surface;
        visuals.widgets.noninteractive.rounding = Rounding::same(6.0_f32);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, t.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.text);

        visuals.widgets.inactive.bg_fill = t.bg_elevated;
        visuals.widgets.inactive.rounding = Rounding::same(6.0_f32);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, t.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, t.text);

        visuals.widgets.hovered.bg_fill = Color32::from_rgb(224, 231, 255);
        visuals.widgets.hovered.rounding = Rounding::same(6.0_f32);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, t.accent);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, t.accent);

        visuals.widgets.active.bg_fill = t.accent;
        visuals.widgets.active.rounding = Rounding::same(6.0_f32);
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, t.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);

        visuals.striped = true;
        visuals.selection.bg_fill = Color32::from_rgb(219, 234, 254);
        visuals.selection.stroke = Stroke::new(1.0_f32, t.accent);
        visuals.window_stroke = Stroke::new(1.0_f32, t.border);

        let mut style = Style::default();
        style.visuals = visuals;
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(10.0, 5.0);
        style.spacing.window_margin = Margin::same(12.0);
        style.spacing.scroll.floating = true;
        style.spacing.scroll.bar_width = 5.0_f32;
        style.spacing.scroll.floating_width = 3.0_f32;
        style.spacing.scroll.handle_min_length = 36.0_f32;
        style.spacing.scroll.bar_inner_margin = 2.0_f32;
        style.spacing.scroll.bar_outer_margin = 1.0_f32;
        style.spacing.scroll.floating_allocated_width = 0.0_f32;
        style.spacing.scroll.foreground_color = false;
        style.spacing.scroll.dormant_background_opacity = 0.0_f32;
        style.spacing.scroll.active_background_opacity = 0.0_f32;
        style.spacing.scroll.interact_background_opacity = 0.04_f32;
        style.spacing.scroll.dormant_handle_opacity = 0.15_f32;
        style.spacing.scroll.active_handle_opacity = 0.32_f32;
        style.spacing.scroll.interact_handle_opacity = 0.65_f32;

        ctx.set_style(style);
    }

    pub fn accent_color() -> Color32 {
        Color32::from_rgb(122, 162, 247) // #7AA2F7
    }

    pub fn text_muted(dark_mode: bool) -> Color32 {
        Self::tokens(dark_mode).text_muted
    }

    pub fn text_secondary(dark_mode: bool) -> Color32 {
        Self::tokens(dark_mode).text_secondary
    }

    pub fn text_subtle(dark_mode: bool) -> Color32 {
        if dark_mode {
            Color32::from_rgb(86, 95, 137)
        } else {
            Color32::from_rgb(148, 163, 184)
        }
    }

    pub fn success_color() -> Color32 {
        Color32::from_rgb(158, 206, 106) // #9ECE6A
    }

    pub fn warning_color() -> Color32 {
        Color32::from_rgb(224, 175, 104) // #E0AF68
    }

    pub fn danger_color() -> Color32 {
        Color32::from_rgb(247, 118, 142) // #F7768E
    }

    pub fn purple_color() -> Color32 {
        Color32::from_rgb(187, 154, 247) // #BB9AF7
    }

    pub fn cyan_color() -> Color32 {
        Color32::from_rgb(115, 218, 202) // #73DACA
    }
}

pub fn truncate_middle(text: &str, max_len: usize) -> String {
    let char_count = text.chars().count();
    if char_count <= max_len {
        text.to_string()
    } else {
        let half = (max_len.saturating_sub(3)) / 2;
        let prefix: String = text.chars().take(half).collect();
        let suffix: String = text
            .chars()
            .rev()
            .take(half)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        format!("{}...{}", prefix, suffix)
    }
}
