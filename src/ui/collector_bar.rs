//! collector_bar.rs: Floating staging drawer for collecting bloat files/folders across views
//! and performing batch review and cleanup (Trash / Shred).

use crate::models::FileCategory;
use crate::ui::glass::{glass_card, with_alpha, CARD_RADIUS, ORANGE};
use crate::ui::layout_kit::semibold_family;
use crate::ui::viz::fmt_size;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Stroke, Ui, UiBuilder, Vec2};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollectorItem {
    pub path: PathBuf,
    pub name: String,
    pub size_bytes: u64,
    pub is_dir: bool,
    pub category: FileCategory,
}

#[derive(Default, Clone, Debug)]
pub struct CollectorState {
    pub items: Vec<CollectorItem>,
    pub is_expanded: bool,
}

impl CollectorState {
    pub fn add(&mut self, item: CollectorItem) {
        if !self.items.iter().any(|i| i.path == item.path) {
            self.items.push(item);
        }
    }

    pub fn remove(&mut self, path: &Path) {
        self.items.retain(|i| i.path != path);
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.is_expanded = false;
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.items.iter().any(|i| i.path == path)
    }

    pub fn total_bytes(&self) -> u64 {
        self.items.iter().map(|i| i.size_bytes).sum()
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }
}

pub enum CollectorAction {
    TrashAll(Vec<PathBuf>),
    ShredAll(Vec<PathBuf>),
}

/// Renders the floating Collector bar when items are queued.
pub fn render_collector_bar(
    ui: &mut Ui,
    collector: &mut CollectorState,
    screen_rect: Rect,
) -> Option<CollectorAction> {
    if collector.count() == 0 {
        return None;
    }

    let mut action = None;
    let bar_w = 480.0_f32.min(screen_rect.width() - 32.0);
    let bar_h = 44.0;
    let bottom_margin = 42.0; // Above status bar
    let bar_x = screen_rect.center().x - bar_w / 2.0;
    let bar_y = screen_rect.bottom() - bottom_margin - bar_h;
    let bar_rect = Rect::from_min_size(Pos2::new(bar_x, bar_y), Vec2::new(bar_w, bar_h));

    // Popover if expanded
    if collector.is_expanded {
        let pop_w = bar_w;
        let pop_h = (collector.items.len() as f32 * 36.0 + 48.0).min(260.0);
        let pop_rect = Rect::from_min_size(
            Pos2::new(bar_x, bar_rect.top() - pop_h - 8.0),
            Vec2::new(pop_w, pop_h),
        );

        let p = ui.painter().clone();
        glass_card(&p, pop_rect, CARD_RADIUS, false, 0.0);
        // Orange top border accent
        p.line_segment(
            [pop_rect.left_top() + Vec2::new(12.0, 0.0), pop_rect.right_top() - Vec2::new(12.0, 0.0)],
            Stroke::new(1.5_f32, with_alpha(ORANGE, 0.6)),
        );

        let mut remove_path = None;
        ui.allocate_new_ui(UiBuilder::new().max_rect(pop_rect.shrink(10.0)), |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("QUEUED FOR CLEANUP")
                        .font(FontId::new(11.0, semibold_family()))
                        .color(with_alpha(Color32::WHITE, 0.7)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Clear all").clicked() {
                        collector.clear();
                    }
                });
            });
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for item in &collector.items {
                        ui.horizontal(|ui| {
                            let icon = if item.is_dir { "📁" } else { "📄" };
                            ui.label(icon);
                            ui.label(
                                egui::RichText::new(&item.name)
                                    .font(FontId::new(12.5, semibold_family()))
                                    .color(Color32::WHITE),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("✕").clicked() {
                                    remove_path = Some(item.path.clone());
                                }
                                ui.label(
                                    egui::RichText::new(fmt_size(item.size_bytes))
                                        .font(FontId::monospace(11.5))
                                        .color(with_alpha(Color32::WHITE, 0.7)),
                                );
                            });
                        });
                        ui.separator();
                    }
                });
        });

        if let Some(p) = remove_path {
            collector.remove(&p);
        }
    }

    // Floating capsule background
    let p = ui.painter().clone();
    glass_card(&p, bar_rect, CARD_RADIUS, false, 0.0);
    p.rect_stroke(
        bar_rect,
        CARD_RADIUS,
        Stroke::new(1.0_f32, with_alpha(ORANGE, 0.5)),
    );

    ui.allocate_new_ui(UiBuilder::new().max_rect(bar_rect.shrink(6.0)), |ui| {
        ui.horizontal(|ui| {
            // Icon & Summary
            let count = collector.count();
            let total = fmt_size(collector.total_bytes());
            let summary_text = format!("✦ Collector: {} items · {}", count, total);

            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(summary_text)
                    .font(FontId::new(13.0, semibold_family()))
                    .color(Color32::WHITE),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Clear button
                if ui.button(egui::RichText::new("✕").size(12.0)).clicked() {
                    collector.clear();
                }

                // Trash All button (destructive action)
                let trash_btn = egui::Button::new(
                    egui::RichText::new("Move to Trash")
                        .size(12.0)
                        .color(Color32::from_rgb(255, 120, 120)),
                )
                .fill(with_alpha(Color32::from_rgb(180, 40, 40), 0.3))
                .stroke(Stroke::new(1.0_f32, with_alpha(Color32::from_rgb(255, 100, 100), 0.4)));

                if ui.add(trash_btn).clicked() {
                    let paths: Vec<PathBuf> = collector.items.iter().map(|i| i.path.clone()).collect();
                    action = Some(CollectorAction::TrashAll(paths));
                }

                // Expand/Collapse toggle
                let toggle_label = if collector.is_expanded { "Hide ▲" } else { "Review ▼" };
                if ui.button(egui::RichText::new(toggle_label).size(12.0)).clicked() {
                    collector.is_expanded = !collector.is_expanded;
                }
            });
        });
    });

    action
}
