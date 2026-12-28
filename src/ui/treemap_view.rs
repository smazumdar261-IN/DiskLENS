use crate::actions::FileActions;
use crate::app::ActiveTab;
use crate::models::{format_size, FileCategory, FileNode};
use crate::theme::truncate_middle;
use crate::treemap::{get_node_color, TreemapItem, TreemapLayout};
use crate::ui::glass::{glass_card, with_alpha, CARD_RADIUS, ORANGE};
use crate::ui::modals::{ConfirmAction, ModalManager};
use eframe::egui::{
    self, Align2, Color32, FontId, Margin, Pos2, RichText, Sense, Stroke, Ui, Vec2,
};
use std::path::PathBuf;

pub struct TreemapViewState {
    pub current_path: PathBuf,
    pub max_depth: usize,
    pub hovered_item: Option<TreemapItem>,
    pub selected_item: Option<TreemapItem>,
}

impl Default for TreemapViewState {
    fn default() -> Self {
        Self {
            current_path: PathBuf::new(),
            max_depth: 3,
            hovered_item: None,
            selected_item: None,
        }
    }
}

pub fn render_treemap_view(
    ui: &mut Ui,
    root: &FileNode,
    state: &mut TreemapViewState,
    active_tab: &mut ActiveTab,
    modals: &mut ModalManager,
    _dark_mode: bool,
    on_navigate_path: &mut dyn FnMut(PathBuf),
    _on_rescan: &mut dyn FnMut(PathBuf),
) {
    if state.current_path.as_os_str().is_empty() {
        state.current_path = root.path.clone();
    }

    let current_node = root.find_node_by_path(&state.current_path).unwrap_or(root);
    let scrollbar_margin = ui.spacing().scroll.bar_width + 14.0;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            let total_w = (ui.available_width() - scrollbar_margin).max(320.0);

            ui.vertical(|ui| {
                ui.set_max_width(total_w);
                ui.add_space(2.0);

                // 1. Sticky Navigation Bar & Breadcrumb Controls
                let (nav_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 42.0), Sense::hover());
                let nav_p = ui.painter().clone();
                glass_card(&nav_p, nav_rect, 10.0, false, 0.0);

                ui.allocate_ui_at_rect(nav_rect.shrink(6.0), |ui| {
                    ui.horizontal(|ui| {
                        // Direct Jump to Overview Dashboard
                        if ui.button("📊 Overview").on_hover_text("Return to Overview dashboard").clicked() {
                            *active_tab = ActiveTab::Overview;
                        }

                        ui.separator();

                        // Up One Level button
                        let can_go_up = state.current_path != root.path && state.current_path.parent().is_some();
                        if ui.add_enabled(
                            can_go_up,
                            egui::Button::new("⬆ Up One Level")
                        ).on_hover_text("Navigate to parent directory").clicked() {
                            if let Some(parent) = state.current_path.parent() {
                                if parent.starts_with(&root.path) || parent == root.path {
                                    let p = parent.to_path_buf();
                                    state.current_path = p.clone();
                                    state.selected_item = None;
                                    on_navigate_path(p);
                                }
                            }
                        }

                        // Root button
                        if ui.add(
                            egui::Button::new(RichText::new("🏠 Root").color(ORANGE))
                                .fill(Color32::TRANSPARENT)
                        ).on_hover_text("Return to scan root").clicked() {
                            state.current_path = root.path.clone();
                            state.selected_item = None;
                            on_navigate_path(root.path.clone());
                        }

                        ui.separator();

                        // Breadcrumb path components
                        let rel_path = state
                            .current_path
                            .strip_prefix(root.path.parent().unwrap_or(&root.path))
                            .unwrap_or(&state.current_path)
                            .to_path_buf();

                        let mut accum = root.path.parent().unwrap_or(&root.path).to_path_buf();
                        let mut clicked_crumb = None;

                        for comp in rel_path.iter() {
                            accum.push(comp);
                            let c_str = comp.to_string_lossy().to_string();
                            let is_active = accum == state.current_path;
                            let target_clone = accum.clone();

                            if ui.selectable_label(is_active, &c_str).clicked() {
                                clicked_crumb = Some(target_clone);
                            }
                            ui.label(RichText::new(">").font(FontId::proportional(11.0)).color(Color32::from_rgb(0x8A, 0x8A, 0x8A)));
                        }

                        if let Some(p) = clicked_crumb {
                            state.current_path = p.clone();
                            state.selected_item = None;
                            on_navigate_path(p);
                        }

                        // Right controls: Depth slider
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Depth:").font(FontId::proportional(11.5)).color(Color32::from_rgb(0x8A, 0x8A, 0x8A)));
                                if ui.small_button("−").clicked() && state.max_depth > 1 {
                                    state.max_depth -= 1;
                                }
                                ui.label(RichText::new(format!("{}", state.max_depth)).font(FontId::monospace(12.0)).color(ORANGE));
                                if ui.small_button("+").clicked() && state.max_depth < 6 {
                                    state.max_depth += 1;
                                }
                            });
                        });
                    });
                });

                ui.add_space(8.0);

                // 2. Treemap Canvas + Right Inspector Split (Clamped Layout)
                let is_wide = total_w >= 640.0;
                let spacing = if is_wide { 8.0 } else { 0.0 };
                let inspector_w = if is_wide { (total_w * 0.28).clamp(220.0, 270.0) } else { 0.0 };
                let canvas_w = if is_wide { (total_w - inspector_w - spacing).max(100.0) } else { total_w };
                let canvas_h = (ui.available_height() - 86.0).max(240.0);

                let mut clicked_item: Option<TreemapItem> = None;
                let mut right_clicked_item: Option<TreemapItem> = None;
                let mut new_hovered: Option<TreemapItem> = None;
                let mut drill_down_path = None;

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = spacing;

                    // Main Treemap Stage
                    let (response, painter) = ui.allocate_painter(Vec2::new(canvas_w, canvas_h), Sense::click_and_drag());
                    let canvas_rect = response.rect;
                    let mouse_pos = ui.input(|i| i.pointer.hover_pos());

                    if canvas_rect.width() > 10.0 && canvas_rect.height() > 10.0 {
                        let layout = TreemapLayout::build(current_node, canvas_rect, state.max_depth);

                        painter.rect_filled(canvas_rect, 6.0, with_alpha(Color32::BLACK, 0.45));
                        painter.rect_stroke(canvas_rect, 6.0, Stroke::new(1.0, with_alpha(Color32::WHITE, 0.08)));

                        if let Some(pos) = mouse_pos {
                            if canvas_rect.contains(pos) {
                                let mut best: Option<&TreemapItem> = None;
                                for item in &layout.items {
                                    if item.rect.contains(pos) {
                                        match best {
                                            None => best = Some(item),
                                            Some(prev) => {
                                                if (item.rect.width() * item.rect.height()) < (prev.rect.width() * prev.rect.height()) {
                                                    best = Some(item);
                                                }
                                            }
                                        }
                                    }
                                }
                                new_hovered = best.cloned();
                            }
                        }

                        let is_any_h = new_hovered.is_some();

                        for item in &layout.items {
                            let is_h = match &new_hovered {
                                Some(h) => h.path == item.path,
                                None => false,
                            };
                            let is_sel = match &state.selected_item {
                                Some(s) => s.path == item.path,
                                None => false,
                            };

                            let (fill_col, _) = get_node_color(item, is_h);
                            let mut fill = with_alpha(fill_col, if is_h { 0.90 } else { 0.72 });
                            if is_any_h && !is_h && !is_sel {
                                fill = with_alpha(fill_col, 0.40);
                            }

                            let stroke = if is_sel {
                                Stroke::new(2.0, ORANGE)
                            } else if is_h {
                                Stroke::new(1.5, with_alpha(Color32::WHITE, 0.95))
                            } else {
                                Stroke::new(1.0, with_alpha(Color32::BLACK, 0.40))
                            };

                            painter.rect(item.rect, 3.0, fill, stroke);

                            if item.rect.width() > 44.0 && item.rect.height() > 18.0 {
                                let icon = if item.is_dir { "📁 " } else { "" };
                                let label = format!("{}{}", icon, item.name);

                                let f_size = if item.rect.width() > 80.0 && item.rect.height() > 32.0 { 11.5 } else { 9.5 };
                                let t_pos = Pos2::new(item.rect.min.x + 4.0, item.rect.min.y + 3.0);
                                painter.text(t_pos, Align2::LEFT_TOP, truncate_middle(&label, 16), FontId::proportional(f_size), Color32::WHITE);

                                if item.rect.width() > 60.0 && item.rect.height() > 30.0 {
                                    let sz_pos = Pos2::new(item.rect.min.x + 4.0, item.rect.min.y + 4.0 + f_size + 1.0);
                                    painter.text(sz_pos, Align2::LEFT_TOP, format_size(item.size), FontId::monospace(f_size - 1.0), with_alpha(Color32::WHITE, 0.85));
                                }
                            }
                        }

                        if response.clicked() {
                            if let Some(item) = &new_hovered {
                                clicked_item = Some(item.clone());
                            }
                        }
                        if response.secondary_clicked() {
                            if let Some(item) = &new_hovered {
                                right_clicked_item = Some(item.clone());
                            }
                        }
                    }

                    state.hovered_item = new_hovered;

                    if let Some(item) = clicked_item {
                        if item.is_dir {
                            let p = item.path.clone();
                            state.current_path = p.clone();
                            state.selected_item = None;
                            on_navigate_path(p);
                        } else {
                            state.selected_item = Some(item);
                        }
                    }

                    // Right Inspector Panel
                    if is_wide {
                        let inspect_clone = state.selected_item.clone().or_else(|| state.hovered_item.clone());
                        let (insp_rect, _) = ui.allocate_exact_size(Vec2::new(inspector_w, canvas_h), Sense::hover());
                        let insp_p = ui.painter().clone();
                        glass_card(&insp_p, insp_rect, CARD_RADIUS, false, 0.0);

                        ui.allocate_ui_at_rect(insp_rect.shrink(10.0), |ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("NODE INSPECTOR").font(FontId::proportional(10.5)).color(Color32::from_rgb(0x8A, 0x8A, 0x8A)));
                                    if let Some(item) = &inspect_clone {
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(RichText::new(item.category.display_name()).font(FontId::proportional(10.0)).color(item.category.color()));
                                        });
                                    }
                                });

                                ui.add_space(4.0);
                                ui.separator();
                                ui.add_space(4.0);

                                if let Some(item) = &inspect_clone {
                                    ui.label(RichText::new(&item.name).font(FontId::proportional(14.0)).color(Color32::WHITE));
                                    ui.add_space(2.0);

                                    // Path with copy button in an inner glass card
                                    let p_str = item.path.display().to_string();
                                    egui::Frame::none()
                                        .fill(with_alpha(Color32::WHITE, 0.03))
                                        .rounding(6.0_f32)
                                        .stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 0.07)))
                                        .inner_margin(Margin::same(6.0))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(truncate_middle(&p_str, 24)).font(FontId::monospace(10.5)).color(Color32::from_rgb(0xB0, 0xB0, 0xB0)));
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    if ui.small_button("📋").on_hover_text("Copy path").clicked() {
                                                        ui.output_mut(|o| o.copied_text = p_str.clone());
                                                        modals.show_toast("Copied path".to_string(), false);
                                                    }
                                                });
                                            });
                                        });

                                    ui.add_space(8.0);

                                    // Metrics
                                    let total_v = current_node.size.max(1);
                                    let share_pct = (item.size as f64 / total_v as f64) * 100.0;

                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("Allocated Size:").font(FontId::proportional(11.0)).color(Color32::from_rgb(0x8A, 0x8A, 0x8A)));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(RichText::new(format_size(item.size)).font(FontId::monospace(12.5)).color(ORANGE));
                                        });
                                    });

                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("View Share:").font(FontId::proportional(11.0)).color(Color32::from_rgb(0x8A, 0x8A, 0x8A)));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(RichText::new(format!("{:.1}%", share_pct)).font(FontId::monospace(11.5)).color(Color32::WHITE));
                                        });
                                    });

                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("Type:").font(FontId::proportional(11.0)).color(Color32::from_rgb(0x8A, 0x8A, 0x8A)));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(RichText::new(if item.is_dir { "Directory" } else { "File" }).font(FontId::proportional(11.0)).color(Color32::from_rgb(0xD0, 0xD0, 0xD0)));
                                        });
                                    });

                                    ui.add_space(10.0);

                                    // Heatmap navigation action: Focus in Overview
                                    if ui.add_sized([ui.available_width(), 26.0], egui::Button::new("📊 Focus in Overview"))
                                        .on_hover_text("Open and focus this folder in the Overview list & tree")
                                        .clicked()
                                    {
                                        let target = if item.is_dir { item.path.clone() } else { item.path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| item.path.clone()) };
                                        on_navigate_path(target);
                                        *active_tab = ActiveTab::Overview;
                                    }

                                    if item.is_dir {
                                        if ui.add_sized([ui.available_width(), 26.0], egui::Button::new("📂 Explore in Treemap →")).clicked() {
                                            drill_down_path = Some(item.path.clone());
                                        }
                                    } else {
                                        if ui.add_sized([ui.available_width(), 26.0], egui::Button::new("👁 Quick Preview")).on_hover_text("Preview file metadata and bloat diagnostics").clicked() {
                                            modals.pending_preview = Some(item.path.clone());
                                        }

                                        if ui.add_sized([ui.available_width(), 26.0], egui::Button::new("📄 Open File")).clicked() {
                                            let _ = FileActions::open_file(&item.path);
                                        }
                                    }

                                    if ui.add_sized([ui.available_width(), 26.0], egui::Button::new("📁 Show in Files")).clicked() {
                                        let _ = FileActions::open_in_file_manager(&item.path);
                                    }

                                    let trash_btn = egui::Button::new(RichText::new("🗑 Move to Trash...").color(Color32::from_rgb(0xFF, 0xB0, 0xAC)))
                                        .fill(with_alpha(Color32::from_rgb(0xFF, 0x8F, 0x8A), 0.12));
                                    if ui.add_sized([ui.available_width(), 26.0], trash_btn).clicked() {
                                        modals.pending_confirm = Some(ConfirmAction::MoveToTrash(item.path.clone(), item.size));
                                    }

                                    render_file_types_section(ui, current_node);
                                } else {
                                    // Default Inspector: Show telemetry of current viewport directory
                                    ui.label(RichText::new(&current_node.name).font(FontId::proportional(13.5)).color(Color32::WHITE));
                                    ui.add_space(2.0);

                                    let cur_p = current_node.path.display().to_string();
                                    egui::Frame::none()
                                        .fill(with_alpha(Color32::WHITE, 0.03))
                                        .rounding(6.0_f32)
                                        .stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 0.07)))
                                        .inner_margin(Margin::same(6.0))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(truncate_middle(&cur_p, 24)).font(FontId::monospace(10.5)).color(Color32::from_rgb(0xB0, 0xB0, 0xB0)));
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    if ui.small_button("📋").on_hover_text("Copy path").clicked() {
                                                        ui.output_mut(|o| o.copied_text = cur_p.clone());
                                                        modals.show_toast("Copied path".to_string(), false);
                                                    }
                                                });
                                            });
                                        });

                                    ui.add_space(8.0);

                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("Apparent Size:").font(FontId::proportional(11.0)).color(Color32::from_rgb(0x8A, 0x8A, 0x8A)));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(RichText::new(current_node.formatted_size()).font(FontId::monospace(12.0)).color(ORANGE));
                                        });
                                    });

                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("Allocated Disk:").font(FontId::proportional(11.0)).color(Color32::from_rgb(0x8A, 0x8A, 0x8A)));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(RichText::new(current_node.formatted_allocated_size()).font(FontId::monospace(12.0)).color(Color32::from_rgb(0x38, 0xBD, 0xF8)));
                                        });
                                    });

                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("Contained Items:").font(FontId::proportional(11.0)).color(Color32::from_rgb(0x8A, 0x8A, 0x8A)));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(RichText::new(format!("{}f · {}d", current_node.file_count, current_node.dir_count)).font(FontId::monospace(11.0)).color(Color32::WHITE));
                                        });
                                    });

                                    render_file_types_section(ui, current_node);

                                    ui.add_space(8.0);

                                    if ui.add_sized([ui.available_width(), 26.0], egui::Button::new("📂 Open in File Manager")).clicked() {
                                        let _ = FileActions::open_in_file_manager(&current_node.path);
                                    }

                                    if ui.add_sized([ui.available_width(), 26.0], egui::Button::new("📟 Open Terminal Here")).clicked() {
                                        let _ = FileActions::open_terminal(&current_node.path);
                                    }

                                    if ui.add_sized([ui.available_width(), 26.0], egui::Button::new("📁 Reveal in Folder Tree")).clicked() {
                                        *active_tab = ActiveTab::DirectoryTree;
                                    }

                                    ui.add_space(8.0);
                                    ui.label(RichText::new("Hover or click any treemap block to inspect individual files and subfolders.").font(FontId::proportional(10.5)).color(Color32::from_rgb(0x8A, 0x8A, 0x8A)));
                                }
                            });
                        });
                    }
                });

                if let Some(p) = drill_down_path {
                    state.current_path = p;
                    state.selected_item = None;
                }

                if let Some(item) = right_clicked_item {
                    state.selected_item = Some(item);
                }

                ui.add_space(8.0);

                // 3. Bottom Category Color Legend
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 4.0);
                    ui.label(RichText::new("Color Legend:").font(FontId::proportional(11.0)).color(Color32::from_rgb(0x8A, 0x8A, 0x8A)));

                    for cat in FileCategory::ALL {
                        ui.horizontal(|ui| {
                            let (dot, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                            ui.painter().rect_filled(dot, 2.0_f32, cat.color());
                            ui.label(RichText::new(cat.display_name()).font(FontId::proportional(11.0)).color(Color32::from_rgb(0xD0, 0xD0, 0xD0)));
                        });
                    }
                });

                ui.add_space(8.0);
            });
        });
}

fn render_file_types_section(ui: &mut egui::Ui, node: &FileNode) {
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);

    let scoped_types = crate::ui::overview_view::compute_scoped_file_types(node);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("FILE TYPES IN FOLDER")
                .font(FontId::proportional(10.0))
                .color(Color32::from_rgb(0x8A, 0x8A, 0x8A)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{} types", scoped_types.len()))
                    .font(FontId::monospace(10.0))
                    .color(Color32::from_rgb(0x38, 0xBD, 0xF8)),
            );
        });
    });

    ui.add_space(4.0);
    let max_types = scoped_types.len().min(4);
    for s in &scoped_types[..max_types] {
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::new(6.0, 6.0), Sense::hover());
            ui.painter().rect_filled(dot, 1.5_f32, s.category.color());
            ui.label(
                RichText::new(&s.extension)
                    .font(FontId::proportional(10.5))
                    .color(Color32::WHITE),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{} files ({})", s.count, format_size(s.total_size)))
                        .font(FontId::monospace(10.0))
                        .color(Color32::from_rgb(0x8A, 0x8A, 0x8A)),
                );
            });
        });
    }

    if scoped_types.len() > 4 {
        ui.label(
            RichText::new(format!("+ {} more file types", scoped_types.len() - 4))
                .font(FontId::proportional(9.5))
                .color(Color32::from_rgb(0x8A, 0x8A, 0x8A)),
        );
    }
}
