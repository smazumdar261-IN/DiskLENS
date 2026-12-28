//! About page — DiskLENS professional identity & diagnostics view.
//! 5 tabs: Overview, What's new, System, Support, Legal.

use crate::models::ScanProgress;
use crate::ui::about::{diagnostics, AboutData, AboutEvent, AboutPage, AboutTab, LiveMetrics, Tab};
use eframe::egui::{Key, Ui};
use std::time::Instant;

/// Persistent About page state
pub struct AboutState {
    pub page: AboutPage,
    pub data: Option<AboutData>,
    pub active_tab: AboutTab,
    pub tab_enter_time: Option<Instant>,
    pub last_metrics: LiveMetrics,
    pub clipboard_feedback: Option<Instant>,
}

impl Default for AboutState {
    fn default() -> Self {
        Self::new()
    }
}

impl AboutState {
    pub fn new() -> Self {
        Self {
            page: AboutPage::new(),
            data: None,
            active_tab: Tab::Overview,
            tab_enter_time: Some(Instant::now()),
            last_metrics: LiveMetrics::default(),
            clipboard_feedback: None,
        }
    }
}

/// Main entry point for rendering the About page
pub fn render_about_page(
    ui: &mut Ui,
    _dark: bool,
    state: &mut AboutState,
    _scanning: bool,
    _progress: &ScanProgress,
    _elapsed_secs: f64,
) {
    // Lazily load AboutData once at first render
    if state.data.is_none() {
        let threads = LiveMetrics::worker_threads();
        state.data = Some(AboutData::load(threads));
    }

    // Keyboard-first tab switching: 1..=5 keys and Left / Right arrows
    if ui.input(|i| i.key_pressed(Key::Num1)) {
        state.active_tab = Tab::Overview;
        state.page.set_tab(Tab::Overview);
    } else if ui.input(|i| i.key_pressed(Key::Num2)) {
        state.active_tab = Tab::WhatsNew;
        state.page.set_tab(Tab::WhatsNew);
    } else if ui.input(|i| i.key_pressed(Key::Num3)) {
        state.active_tab = Tab::System;
        state.page.set_tab(Tab::System);
    } else if ui.input(|i| i.key_pressed(Key::Num4)) {
        state.active_tab = Tab::Support;
        state.page.set_tab(Tab::Support);
    } else if ui.input(|i| i.key_pressed(Key::Num5)) {
        state.active_tab = Tab::Legal;
        state.page.set_tab(Tab::Legal);
    } else if ui.input(|i| i.key_pressed(Key::ArrowLeft)) {
        let idx = Tab::ALL
            .iter()
            .position(|&t| t == state.active_tab)
            .unwrap_or(0);
        if idx > 0 {
            state.active_tab = Tab::ALL[idx - 1];
            state.page.set_tab(state.active_tab);
        }
    } else if ui.input(|i| i.key_pressed(Key::ArrowRight)) {
        let idx = Tab::ALL
            .iter()
            .position(|&t| t == state.active_tab)
            .unwrap_or(0);
        if idx + 1 < Tab::ALL.len() {
            state.active_tab = Tab::ALL[idx + 1];
            state.page.set_tab(state.active_tab);
        }
    }

    // Synchronize tab state if external callers changed state.active_tab
    if state.page.active_tab() != state.active_tab {
        state.page.set_tab(state.active_tab);
    }

    // Render the new 5-tab About page
    let mut ev_opt = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;

            // Enforce global layout standard ~24px right margin matching Volumes, Home, History & Trash
            let scrollbar_margin = ui.spacing().scroll.bar_width + 17.0_f32;
            let content_w = (ui.available_width() - scrollbar_margin).max(320.0);

            ui.vertical(|ui| {
                ui.set_width(content_w);
                ui.set_max_width(content_w);

                if let Some(data) = &state.data {
                    ev_opt = state.page.ui(ui, data);
                }
            });
        });

    if let Some(data) = &state.data {
        if let Some(ev) = ev_opt {
            match ev {
                AboutEvent::OpenUrl(url) => {
                    let _ = open::that(&url);
                }
                AboutEvent::CopyText(text) => {
                    ui.ctx().copy_text(text);
                    state.clipboard_feedback = Some(Instant::now());
                }
                AboutEvent::OpenPath(path) => {
                    let p = std::path::Path::new(&path);
                    let target = if p.exists() {
                        p.to_path_buf()
                    } else if let Some(parent) = p.parent() {
                        let _ = std::fs::create_dir_all(parent);
                        parent.to_path_buf()
                    } else {
                        let _ = std::fs::create_dir_all(p);
                        p.to_path_buf()
                    };
                    let _ = open::that(&target);
                }
                AboutEvent::ExportLogs => {
                    if let Some(save_path) = rfd::FileDialog::new()
                        .set_file_name("disklens_diagnostics.txt")
                        .add_filter("Text Report", &["txt", "log"])
                        .save_file()
                    {
                        let report = diagnostics(data);
                        let _ = std::fs::write(save_path, report);
                    }
                }
            }
        }
    }

    state.active_tab = state.page.active_tab();
}
