use crate::actions::FileActions;
use crate::duplicates::{DuplicateDetector, DuplicateGroup, DuplicateItem};
use crate::models::{format_size, FileCategory, FileNode};
use crate::theme::{truncate_middle, AppTheme, ThemeTokens};
use crate::ui::modals::{ConfirmAction, ModalManager};
use crossbeam_channel::{Receiver, Sender};
use eframe::egui::{self, Color32, Margin, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use std::collections::{HashMap, HashSet, VecDeque};
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

include!(concat!(env!("OUT_DIR"), "/file_icons.rs"));

static DUPLICATE_HERO_IMAGE: OnceLock<egui::ColorImage> = OnceLock::new();

fn duplicate_hero_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let id = egui::Id::new("disklens_duplicate_hero_texture");
    if let Some(texture) = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id)) {
        return texture;
    }
    let image = DUPLICATE_HERO_IMAGE.get_or_init(|| {
        let bytes = include_bytes!("../../assets/duplicate_search_hero.png");
        let image = image::load_from_memory(bytes).expect("Invalid duplicate search hero image");
        let rgba = image.to_rgba8();
        egui::ColorImage::from_rgba_unmultiplied(
            [rgba.width() as usize, rgba.height() as usize],
            &rgba,
        )
    });
    let texture = ctx.load_texture(
        "duplicate_search_hero",
        image.clone(),
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

pub struct DuplicatesViewState {
    pub duplicate_groups: Vec<DuplicateGroup>,
    pub search_query: String,
    pub category_filter: String,
    pub sort_option: usize,
    pub group_size_filter: usize,
    pub collapsed_groups: HashSet<String>,
    pub has_analyzed: bool,
    pub is_analyzing: bool,
    pub scan_rx: Option<Receiver<Vec<DuplicateGroup>>>,
    pub progress_counter: Option<Arc<AtomicUsize>>,
    pub total_candidate_files: usize,
    pub scan_start_time: Option<std::time::Instant>,
    pub last_scan_duration: Option<std::time::Duration>,
    thumbnail_cache: HashMap<PathBuf, ThumbnailEntry>,
    file_icon_cache: HashMap<String, Option<egui::TextureHandle>>,
    thumbnail_order: VecDeque<PathBuf>,
    thumbnail_pending: HashSet<PathBuf>,
    thumbnail_tx: Sender<(PathBuf, Option<egui::ColorImage>)>,
    thumbnail_rx: Receiver<(PathBuf, Option<egui::ColorImage>)>,
    cached_visible_indices: Vec<usize>,
    cached_search_query: String,
    cached_category_filter: String,
    cached_sort_option: usize,
    cached_group_size_filter: usize,
    list_revision: u64,
    cached_list_revision: Option<u64>,
}

struct ThumbnailEntry {
    texture: Option<egui::TextureHandle>,
    failed: bool,
}

impl Default for DuplicatesViewState {
    fn default() -> Self {
        let (thumbnail_tx, thumbnail_rx) = crossbeam_channel::unbounded();
        Self {
            duplicate_groups: Vec::new(),
            search_query: String::new(),
            category_filter: "All".to_string(),
            sort_option: 0,
            group_size_filter: 0,
            collapsed_groups: HashSet::new(),
            has_analyzed: false,
            is_analyzing: false,
            scan_rx: None,
            progress_counter: None,
            total_candidate_files: 0,
            scan_start_time: None,
            last_scan_duration: None,
            thumbnail_cache: HashMap::new(),
            file_icon_cache: HashMap::new(),
            thumbnail_order: VecDeque::new(),
            thumbnail_pending: HashSet::new(),
            thumbnail_tx,
            thumbnail_rx,
            cached_visible_indices: Vec::new(),
            cached_search_query: String::new(),
            cached_category_filter: String::new(),
            cached_sort_option: usize::MAX,
            cached_group_size_filter: usize::MAX,
            list_revision: 0,
            cached_list_revision: None,
        }
    }
}

impl DuplicatesViewState {
    pub fn trigger_background_scan(&mut self, root: &FileNode) {
        if self.is_analyzing {
            return;
        }
        let candidates = DuplicateDetector::collect_candidates(root, 1024 * 1024);
        let total_files: usize = candidates.iter().map(|(_, paths)| paths.len()).sum();
        if total_files == 0 {
            self.duplicate_groups.clear();
            self.list_revision = self.list_revision.wrapping_add(1);
            self.has_analyzed = true;
            self.is_analyzing = false;
            self.scan_rx = None;
            self.progress_counter = None;
            self.total_candidate_files = 0;
            self.scan_start_time = None;
            self.last_scan_duration = Some(std::time::Duration::from_millis(50));
            return;
        }
        let (tx, rx) = crossbeam_channel::unbounded();
        let counter = Arc::new(AtomicUsize::new(0));
        self.progress_counter = Some(counter.clone());
        self.total_candidate_files = total_files;
        self.scan_rx = Some(rx);
        self.is_analyzing = true;
        self.scan_start_time = Some(std::time::Instant::now());
        std::thread::spawn(move || {
            let groups =
                DuplicateDetector::compute_duplicates_from_candidates(candidates, Some(counter));
            let _ = tx.send(groups);
        });
    }

    pub fn remove_path(&mut self, path: &Path) {
        for group in &mut self.duplicate_groups {
            group.items.retain(|item| item.path != path);
            group.total_size_bytes = group.items.len() as u64 * group.size_bytes_per_file;
            if !group.items.is_empty() && !group.items.iter().any(|i| i.is_original) {
                if let Some(first) = group.items.first_mut() {
                    first.is_original = true;
                    first.selected_for_trash = false;
                }
            }
        }
        self.duplicate_groups.retain(|group| group.items.len() >= 2);
        self.list_revision = self.list_revision.wrapping_add(1);
    }

    pub fn poll_scan(&mut self) {
        if self.is_analyzing {
            if let Some(rx) = &self.scan_rx {
                if let Ok(groups) = rx.try_recv() {
                    if let Some(st) = self.scan_start_time {
                        self.last_scan_duration = Some(st.elapsed());
                    }
                    let previously_expanded: HashSet<String> = self
                        .duplicate_groups
                        .iter()
                        .filter(|group| !self.collapsed_groups.contains(&group.id))
                        .map(|group| group.id.clone())
                        .collect();
                    let first_load = self.duplicate_groups.is_empty();
                    self.duplicate_groups = groups;
                    self.list_revision = self.list_revision.wrapping_add(1);
                    self.collapsed_groups = self
                        .duplicate_groups
                        .iter()
                        .filter(|group| !previously_expanded.contains(&group.id))
                        .map(|group| group.id.clone())
                        .collect();
                    if first_load {
                        let initial_expanded = self
                            .duplicate_groups
                            .iter()
                            .find(|group| {
                                group.category == FileCategory::Images && group.items.len() <= 8
                            })
                            .or_else(|| {
                                self.duplicate_groups
                                    .iter()
                                    .find(|group| group.items.len() <= 4)
                            })
                            .map(|group| group.id.clone());
                        if let Some(group_id) = initial_expanded {
                            self.collapsed_groups.remove(&group_id);
                        }
                    }
                    self.has_analyzed = true;
                    self.is_analyzing = false;
                    self.scan_rx = None;
                    self.progress_counter = None;
                }
            }
        }
    }
}

pub fn render_duplicates_view(
    ui: &mut Ui,
    root: Option<&FileNode>,
    state: &mut DuplicatesViewState,
    modals: &mut ModalManager,
    dark_mode: bool,
) {
    let t = AppTheme::tokens(dark_mode);

    while let Ok((path, image)) = state.thumbnail_rx.try_recv() {
        state.thumbnail_pending.remove(&path);
        while state.thumbnail_cache.len() >= 48 {
            if let Some(oldest) = state.thumbnail_order.pop_front() {
                state.thumbnail_cache.remove(&oldest);
            } else {
                break;
            }
        }
        let texture = image.map(|image| {
            ui.ctx().load_texture(
                "duplicate_image_preview",
                image,
                egui::TextureOptions::LINEAR,
            )
        });
        state.thumbnail_cache.insert(
            path.clone(),
            ThumbnailEntry {
                failed: texture.is_none(),
                texture,
            },
        );
        state.thumbnail_order.push_back(path);
        if state.is_analyzing || !state.thumbnail_pending.is_empty() {
            ui.ctx().request_repaint();
        }
    }

    if state.is_analyzing {
        ui.ctx().request_repaint();
    }
    state.poll_scan();

    if let Some(root) = root {
        if !state.has_analyzed && !state.is_analyzing {
            state.trigger_background_scan(root);
        }
    }

    let processed = state
        .progress_counter
        .as_ref()
        .map(|c| c.load(Ordering::Relaxed))
        .unwrap_or(0);
    let total = state.total_candidate_files;
    let progress = if total > 0 {
        (processed as f32 / total as f32).clamp(0.0_f32, 1.0_f32)
    } else if state.has_analyzed {
        1.0_f32
    } else {
        0.0_f32
    };

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(ui, |ui| {
            let content_w = ui.available_width();
            let scrollbar_margin = ui.spacing().scroll.bar_width + 14.0_f32;
            let total_avail = (content_w - scrollbar_margin).max(320.0_f32);

            ui.vertical(|ui| {
                ui.set_max_width(total_avail);
                ui.add_space(4.0);

                // 1. Header Banner
                render_header(ui, total_avail, dark_mode, &t);
                ui.add_space(10.0);

                // 2. Hero Scanning Status Banner (Reference Accurate)
                render_hero_banner(ui, total_avail, state, processed, total, progress, &t);
                ui.add_space(10.0);

                // 3. Summary Metric KPI Cards (4 Tiles matching Reference Mockup)
                let group_count = state.duplicate_groups.len();
                let mut file_count = 0;
                let mut wasted_space = 0_u64;
                let mut selected_count = 0;
                let mut selected_bytes = 0_u64;
                for group in &state.duplicate_groups {
                    file_count += group.items.len();
                    if group.items.len() > 1 {
                        wasted_space += (group.items.len() - 1) as u64 * group.size_bytes_per_file;
                    }
                    for item in &group.items {
                        if item.selected_for_trash {
                            selected_count += 1;
                            selected_bytes += item.size_bytes;
                        }
                    }
                }

                render_kpi_cards(
                    ui,
                    total_avail,
                    group_count,
                    file_count,
                    wasted_space,
                    selected_count,
                    selected_bytes,
                    &t,
                );
                ui.add_space(10.0);

                // 4. Search and Filter Toolbar
                render_toolbar(ui, total_avail, state, modals, &t);
                ui.add_space(8.0);

                // 5. Batch Action Summary Bar (shown only when files are selected, matching reference mockup)
                if selected_count > 0 {
                    render_batch_action_bar(
                        ui,
                        total_avail,
                        group_count,
                        file_count,
                        selected_count,
                        selected_bytes,
                        state,
                        modals,
                        &t,
                    );
                    ui.add_space(8.0);
                }

                // 6. Duplicate Groups Accordion List
                if root.is_none() {
                    centered_message(
                        ui,
                        t.bg_surface,
                        t.border,
                        "▤",
                        "No storage target analyzed",
                        "Select a drive or folder from Storage Home to scan for identical duplicate files.",
                        &t,
                    );
                    ui.add_space(20.0);
                    return;
                }

                let filters_changed = state.cached_search_query != state.search_query
                    || state.cached_category_filter != state.category_filter
                    || state.cached_sort_option != state.sort_option
                    || state.cached_group_size_filter != state.group_size_filter
                    || state.cached_list_revision != Some(state.list_revision);
                if filters_changed {
                    let search_query = state.search_query.to_lowercase();
                    let category_filter = state.category_filter.clone();
                    let group_size_filter = state.group_size_filter;
                    let mut indices: Vec<usize> = (0..state.duplicate_groups.len()).collect();
                    indices.retain(|&i| {
                        let group = &state.duplicate_groups[i];
                        let matches_category = category_filter == "All"
                            || group.category.display_name() == category_filter;
                        let matches_group_size = match group_size_filter {
                            1 => group.items.len() == 2,
                            2 => group.items.len() >= 3,
                            3 => group.items.len() >= 5,
                            _ => true,
                        };
                        let matches_search = search_query.is_empty()
                            || group.name.to_lowercase().contains(&search_query)
                            || group.items.iter().any(|item| {
                                item.path
                                    .to_string_lossy()
                                    .to_lowercase()
                                    .contains(&search_query)
                            });
                        matches_category && matches_group_size && matches_search
                    });

                    match state.sort_option {
                        1 => indices.sort_by(|&a, &b| {
                            state.duplicate_groups[b]
                                .items
                                .len()
                                .cmp(&state.duplicate_groups[a].items.len())
                        }),
                        2 => indices.sort_by_cached_key(|index| {
                            state.duplicate_groups[*index].name.to_lowercase()
                        }),
                        3 => indices.sort_by(|&a, &b| {
                            state.duplicate_groups[b]
                                .size_bytes_per_file
                                .cmp(&state.duplicate_groups[a].size_bytes_per_file)
                        }),
                        _ => indices.sort_by(|&a, &b| {
                            state.duplicate_groups[b]
                                .total_size_bytes
                                .cmp(&state.duplicate_groups[a].total_size_bytes)
                        }),
                    }
                    state.cached_visible_indices = indices;
                    state.cached_search_query.clone_from(&state.search_query);
                    state.cached_category_filter.clone_from(&state.category_filter);
                    state.cached_sort_option = state.sort_option;
                    state.cached_group_size_filter = state.group_size_filter;
                    state.cached_list_revision = Some(state.list_revision);
                }
                let indices = state.cached_visible_indices.clone();

                if indices.is_empty() {
                    centered_message(
                        ui,
                        t.bg_surface,
                        t.border,
                        "✧",
                        "No duplicate files found",
                        if state.duplicate_groups.is_empty() {
                            "No duplicate files found larger than 1 MB. Your storage is clean and optimized."
                        } else {
                            "No duplicates match the current category, size filter, or search query."
                        },
                        &t,
                    );
                } else {
                    for index in indices {
                        let group = &state.duplicate_groups[index];
                        let collapsed = state.collapsed_groups.contains(&group.id);
                        let collapsed_card_height = 76.0;
                        let card_rect = Rect::from_min_size(
                            ui.cursor().min,
                            Vec2::new(total_avail, collapsed_card_height),
                        );
                        if !collapsed || ui.is_rect_visible(card_rect) {
                            render_duplicate_group_card(
                                ui,
                                total_avail,
                                index,
                                state,
                                modals,
                                &t,
                            );
                        } else {
                            ui.allocate_space(Vec2::new(total_avail, collapsed_card_height));
                        }
                        ui.add_space(8.0);
                    }
                }
                ui.add_space(20.0);
            });
        });
}

fn render_header(ui: &mut Ui, width: f32, _dark_mode: bool, t: &ThemeTokens) {
    egui::Frame::none()
        .fill(t.bg_surface)
        .rounding(8.0_f32)
        .stroke(Stroke::new(1.0_f32, t.border))
        .inner_margin(Margin::symmetric(12.0, 8.0))
        .show(ui, |ui| {
            ui.set_width((width - 24.0).max(280.0));
            let stacked = width < 680.0;
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let (badge_rect, _) =
                        ui.allocate_exact_size(Vec2::new(38.0, 38.0), Sense::hover());
                    ui.painter().rect_filled(
                        badge_rect,
                        8.0_f32,
                        Color32::from_rgba_unmultiplied(37, 99, 235, 45),
                    );
                    ui.painter().rect_stroke(
                        badge_rect,
                        8.0_f32,
                        Stroke::new(1.0_f32, Color32::from_rgb(56, 189, 248)),
                    );
                    draw_double_document_icon(ui.painter(), badge_rect.center(), Color32::WHITE);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            RichText::new("Duplicate Files")
                                .size(22.0)
                                .strong()
                                .color(t.text),
                        );
                        ui.label(
                            RichText::new(
                                "Find and remove identical files to free up valuable disk space",
                            )
                            .size(11.5)
                            .color(t.text_secondary),
                        );
                    });
                    if !stacked {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            render_sha256_badge(ui, t)
                        });
                    }
                });
                if stacked {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        render_sha256_badge(ui, t);
                    });
                }
            });
        });
}

fn render_sha256_badge(ui: &mut Ui, t: &ThemeTokens) {
    egui::Frame::none()
        .fill(Color32::from_rgb(7, 19, 34))
        .rounding(14.0_f32)
        .stroke(Stroke::new(1.2_f32, Color32::from_rgb(16, 185, 129)))
        .inner_margin(Margin::symmetric(10.0, 5.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("✓")
                        .size(11.0)
                        .strong()
                        .color(Color32::from_rgb(52, 211, 153)),
                );
                ui.label(
                    RichText::new("Byte-for-byte SHA-256 comparison")
                        .size(11.0)
                        .strong()
                        .color(if t.text == Color32::WHITE {
                            Color32::from_rgb(220, 252, 241)
                        } else {
                            Color32::from_rgb(187, 247, 208)
                        }),
                );
            });
        });
}

fn render_hero_banner(
    ui: &mut Ui,
    width: f32,
    state: &DuplicatesViewState,
    processed: usize,
    total: usize,
    progress: f32,
    t: &ThemeTokens,
) {
    egui::Frame::none()
        .fill(t.bg_surface)
        .rounding(12.0_f32)
        .stroke(Stroke::new(1.0_f32, t.border))
        .inner_margin(Margin::same(16.0))
        .show(ui, |ui| {
            ui.set_width((width - 32.0).max(280.0));
            ui.horizontal(|ui| {
                // 1. Large Circular Progress Gauge Widget
                let gauge_size = 142.0_f32;
                let (gauge_rect, _) = ui.allocate_exact_size(Vec2::new(gauge_size, gauge_size), Sense::hover());
                let gauge_center = gauge_rect.center();
                let gauge_radius = gauge_size * 0.44_f32;

                let ring_color = if state.is_analyzing {
                    Color32::from_rgb(56, 189, 248)
                } else if state.has_analyzed {
                    Color32::from_rgb(16, 185, 129)
                } else {
                    t.border
                };

                let ring_fraction = if state.is_analyzing {
                    progress
                } else if state.has_analyzed {
                    1.0_f32
                } else {
                    0.0_f32
                };

                draw_circular_progress_ring(
                    ui.painter(),
                    gauge_center,
                    gauge_radius,
                    6.0_f32,
                    Color32::from_rgb(26, 36, 56),
                    ring_color,
                    ring_fraction,
                    state.is_analyzing,
                );

                ui.painter().text(
                    Pos2::new(gauge_center.x, gauge_center.y - 6.0),
                    egui::Align2::CENTER_CENTER,
                    format!("{:.0}%", ring_fraction * 100.0),
                    egui::FontId::proportional(18.0),
                    Color32::WHITE,
                );

                let status_sub = if state.is_analyzing {
                    "Scanning..."
                } else if state.has_analyzed {
                    "Completed"
                } else {
                    "Idle"
                };

                ui.painter().text(
                    Pos2::new(gauge_center.x, gauge_center.y + 11.0),
                    egui::Align2::CENTER_CENTER,
                    status_sub,
                    egui::FontId::proportional(10.0),
                    ring_color,
                );

                ui.add_space(14.0);

                // 2. Middle Content Column: Status, Progress Bar, Metrics
                let avail_w = ui.available_width();
                let has_artwork = avail_w >= 400.0;
                let middle_w = if has_artwork { avail_w - 185.0 } else { avail_w };

                ui.allocate_ui_with_layout(
                    Vec2::new(middle_w, 150.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        let headline = if state.is_analyzing {
                            "Scanning for duplicate files..."
                        } else if state.has_analyzed {
                            "Analysis complete — duplicate clusters identified"
                        } else {
                            "Ready to scan for identical duplicates"
                        };

                        ui.label(RichText::new(headline).size(15.5).strong().color(Color32::WHITE));

                        ui.label(
                            RichText::new("Comparing files using SHA-256 (byte-for-byte) to find identical copies.")
                                .size(11.0)
                                .color(t.text_secondary),
                        );

                        ui.add_space(6.0);

                        // Progress text right aligned above progress bar
                        let total_display = if total > 0 { total } else { state.duplicate_groups.iter().map(|g| g.items.len()).sum() };
                        let processed_display = if state.is_analyzing { processed } else { total_display };

                        ui.horizontal(|ui| {
                            let bar_w = (middle_w - 140.0).max(100.0);
                            let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 6.0), Sense::hover());
                            ui.painter().rect_filled(bar_rect, 3.0_f32, Color32::from_rgb(26, 36, 56));
                            let fill_w = bar_w * ring_fraction;
                            if fill_w > 0.0 {
                                ui.painter().rect_filled(
                                    Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, 6.0)),
                                    3.0_f32,
                                    Color32::from_rgb(56, 189, 248),
                                );
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!("{} / {} files", processed_display, total_display))
                                        .size(10.5)
                                        .color(t.text_secondary),
                                );
                            });
                        });

                        ui.add_space(8.0);

                        // 4 Sub-Metrics horizontally below the bar (Matches Reference Screenshot)
                        let duplicate_bytes: u64 = state.duplicate_groups.iter().map(|g| g.total_size_bytes).sum();
                        let elapsed_sec = if let Some(st) = state.scan_start_time {
                            if state.is_analyzing {
                                st.elapsed().as_secs()
                            } else {
                                state.last_scan_duration.map(|d| d.as_secs()).unwrap_or(st.elapsed().as_secs())
                            }
                        } else {
                            state.last_scan_duration.map(|d| d.as_secs()).unwrap_or(0)
                        };
                        let elapsed_formatted = format!("{:02}:{:02}:{:02}", elapsed_sec / 3600, (elapsed_sec % 3600) / 60, elapsed_sec % 60);

                        let gap = 12.0;
                        let wide_metrics = middle_w >= 600.0;
                        let columns = if wide_metrics { 4.0 } else { 2.0 };
                        let slot_w = ((middle_w - gap * (columns - 1.0)) / columns).max(100.0);
                        if wide_metrics {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                render_hero_metric(ui, slot_w, "groups", &total_display.to_string(), "Candidate Files", Color32::from_rgb(56, 189, 248), t);
                                render_hero_metric(ui, slot_w, "files", &processed_display.to_string(), "Processed", Color32::from_rgb(168, 85, 247), t);
                                render_hero_metric(ui, slot_w, "storage", &format_size(duplicate_bytes), "Duplicate Size (so far)", Color32::from_rgb(239, 68, 68), t);
                                render_hero_metric(ui, slot_w, "clock", &elapsed_formatted, "Elapsed Time", Color32::from_rgb(52, 211, 153), t);
                            });
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(gap, 5.0);
                                render_hero_metric(ui, slot_w, "groups", &total_display.to_string(), "Candidate Files", Color32::from_rgb(56, 189, 248), t);
                                render_hero_metric(ui, slot_w, "files", &processed_display.to_string(), "Processed", Color32::from_rgb(168, 85, 247), t);
                                render_hero_metric(ui, slot_w, "storage", &format_size(duplicate_bytes), "Duplicate Size (so far)", Color32::from_rgb(239, 68, 68), t);
                                render_hero_metric(ui, slot_w, "clock", &elapsed_formatted, "Elapsed Time", Color32::from_rgb(52, 211, 153), t);
                            });
                        }
                    },
                );

                // 3. Right Side: Hero Visual Inspection Art (Folder + Lens Badge)
                if has_artwork {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let art_size = 160.0_f32;
                        let (art_rect, _) = ui.allocate_exact_size(Vec2::new(art_size, art_size), Sense::hover());
                        draw_hero_scanner_artwork(ui.painter(), art_rect.center(), art_size * 0.46_f32);
                    });
                }
            });
        });
}

fn render_kpi_cards(
    ui: &mut Ui,
    width: f32,
    group_count: usize,
    file_count: usize,
    wasted_space: u64,
    selected_count: usize,
    selected_bytes: u64,
    t: &ThemeTokens,
) {
    let cols = if width >= 860.0 {
        4
    } else if width >= 540.0 {
        2
    } else {
        1
    };
    let gap = 10.0_f32;
    let card_w = ((width - (cols as f32 - 1.0) * gap) / cols as f32).max(120.0);

    let recovery_str = if selected_count > 0 {
        format_size(selected_bytes)
    } else {
        format_size(wasted_space)
    };

    let recovery_sub = if selected_count > 0 {
        format!("{} files selected for trash", selected_count)
    } else {
        "Maximum safely recoverable".to_string()
    };

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.spacing_mut().item_spacing.y = gap;

        // Card 1: Duplicate Groups (Purple)
        render_reference_kpi_tile(
            ui,
            card_w,
            "groups",
            Color32::from_rgb(168, 85, 247),
            &group_count.to_string(),
            "Duplicate Groups",
            "(2 or more identical files)",
            t,
        );

        // Card 2: Duplicate Files (Cyan)
        render_reference_kpi_tile(
            ui,
            card_w,
            "files",
            Color32::from_rgb(56, 189, 248),
            &file_count.to_string(),
            "Duplicate Files",
            "Across all groups",
            t,
        );

        // Card 3: Total Wasted Space (Red/Coral)
        render_reference_kpi_tile(
            ui,
            card_w,
            "storage",
            Color32::from_rgb(239, 68, 68),
            &format_size(wasted_space),
            "Total Wasted Space",
            "Can be safely removed",
            t,
        );

        // Card 4: Potential Recovery (Emerald Green)
        render_reference_kpi_tile(
            ui,
            card_w,
            "recovery",
            Color32::from_rgb(16, 185, 129),
            &recovery_str,
            "Potential Space Recovery",
            &recovery_sub,
            t,
        );
    });
}

fn render_hero_metric(
    ui: &mut Ui,
    width: f32,
    icon: &str,
    value: &str,
    label: &str,
    color: Color32,
    t: &ThemeTokens,
) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 38.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
            draw_kpi_icon(ui.painter(), icon_rect.center(), 9.0, icon, color);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new(value).size(11.5).strong().color(t.text));
                ui.label(RichText::new(label).size(9.5).color(t.text_muted));
            });
        },
    );
}

fn render_reference_kpi_tile(
    ui: &mut Ui,
    width: f32,
    icon: &str,
    accent: Color32,
    value: &str,
    label: &str,
    subtitle: &str,
    t: &ThemeTokens,
) {
    let gradient_top = t.bg_surface.lerp_to_gamma(accent, 0.11);
    let gradient_bottom = t.bg_surface.lerp_to_gamma(accent, 0.035);
    egui::Frame::none()
        .fill(t.bg_surface)
        .rounding(10.0_f32)
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 72),
        ))
        .inner_margin(Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_min_size(Vec2::new((width - 28.0).max(100.0), 72.0));
            let gradient_rect = ui.min_rect().expand(14.0).shrink(1.0);
            paint_rounded_vertical_gradient(
                ui.painter(),
                gradient_rect,
                9.0,
                gradient_top,
                gradient_bottom,
            );

            ui.horizontal(|ui| {
                // Responsive icon sizing: default 48px, adaptive 42px on extremely narrow card widths
                let icon_size = if width < 160.0 { 42.0_f32 } else { 48.0_f32 };
                let (icon_rect, icon_response) =
                    ui.allocate_exact_size(Vec2::new(icon_size, icon_size), Sense::hover());

                if !draw_kpi_svg_icon(ui, icon_rect, icon) {
                    ui.painter().circle_filled(
                        icon_rect.center(),
                        icon_size * 0.5,
                        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 48),
                    );
                    ui.painter().circle_stroke(
                        icon_rect.center(),
                        icon_size * 0.5,
                        Stroke::new(
                            1.0_f32,
                            Color32::from_rgba_unmultiplied(
                                accent.r(),
                                accent.g(),
                                accent.b(),
                                120,
                            ),
                        ),
                    );
                    draw_kpi_icon(
                        ui.painter(),
                        icon_rect.center(),
                        icon_size * 0.38,
                        icon,
                        accent,
                    );
                } else if icon_response.hovered() {
                    ui.painter().circle_stroke(
                        icon_rect.center(),
                        icon_size * 0.5 + 1.0,
                        Stroke::new(
                            1.5_f32,
                            Color32::from_rgba_unmultiplied(
                                accent.r(),
                                accent.g(),
                                accent.b(),
                                180,
                            ),
                        ),
                    );
                }

                ui.add_space(8.0);

                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new(value).size(22.0).strong().color(t.text));
                    ui.label(RichText::new(label).size(12.0).strong().color(accent));
                    ui.label(RichText::new(subtitle).size(10.5).color(t.text_muted));
                });
            });
        });
}

fn draw_kpi_svg_icon(ui: &Ui, bounds: Rect, kind: &str) -> bool {
    let bytes: &[u8] = match kind {
        "groups" | "duplicate-groups" => include_bytes!("../../assets/kpi-icons/groups.svg"),
        "files" | "duplicate-files" => include_bytes!("../../assets/kpi-icons/files.svg"),
        "storage" | "wasted-space" => include_bytes!("../../assets/kpi-icons/storage.svg"),
        "recovery" | "space-recovery" => include_bytes!("../../assets/kpi-icons/recovery.svg"),
        _ => return false,
    };
    let texture_id = egui::Id::new(("duplicate_kpi_icon_texture", kind));
    let failed_id = egui::Id::new(("duplicate_kpi_icon_failed", kind));
    let texture = ui
        .ctx()
        .data(|data| data.get_temp::<egui::TextureHandle>(texture_id));
    let texture = if let Some(texture) = texture {
        texture
    } else {
        if ui
            .ctx()
            .data(|data| data.get_temp::<bool>(failed_id).unwrap_or(false))
        {
            return false;
        }
        let image = match egui_extras::image::load_svg_bytes_with_size(
            bytes,
            Some(egui::SizeHint::Size(96, 96)),
        ) {
            Ok(image) => image,
            Err(_) => {
                ui.ctx().data_mut(|data| data.insert_temp(failed_id, true));
                return false;
            }
        };
        let texture = ui.ctx().load_texture(
            format!("duplicate_kpi_icon_{kind}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        ui.ctx()
            .data_mut(|data| data.insert_temp(texture_id, texture.clone()));
        texture
    };

    let image_rect = fit_rect(bounds, texture.size_vec2());
    ui.painter().image(
        texture.id(),
        image_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    true
}

fn draw_kpi_icon(painter: &egui::Painter, center: Pos2, radius: f32, kind: &str, color: Color32) {
    let line = Stroke::new((radius * 0.12).max(1.5), color);
    match kind {
        "groups" => {
            painter.circle_filled(
                Pos2::new(center.x, center.y - radius * 0.38),
                radius * 0.2,
                color,
            );
            painter.circle_filled(
                Pos2::new(center.x - radius * 0.53, center.y - radius * 0.12),
                radius * 0.15,
                color,
            );
            painter.circle_filled(
                Pos2::new(center.x + radius * 0.53, center.y - radius * 0.12),
                radius * 0.15,
                color,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - radius * 0.43, center.y + radius * 0.48),
                    Pos2::new(center.x - radius * 0.43, center.y + radius * 0.12),
                ],
                line,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - radius * 0.43, center.y + radius * 0.12),
                    Pos2::new(center.x + radius * 0.43, center.y + radius * 0.12),
                ],
                line,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + radius * 0.43, center.y + radius * 0.12),
                    Pos2::new(center.x + radius * 0.43, center.y + radius * 0.48),
                ],
                line,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - radius * 0.77, center.y + radius * 0.3),
                    Pos2::new(center.x - radius * 0.77, center.y + radius * 0.03),
                ],
                line,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + radius * 0.77, center.y + radius * 0.3),
                    Pos2::new(center.x + radius * 0.77, center.y + radius * 0.03),
                ],
                line,
            );
        }
        "files" => {
            let left = center.x - radius * 0.55;
            let right = center.x + radius * 0.42;
            let top = center.y - radius * 0.72;
            let bottom = center.y + radius * 0.72;
            let fold = radius * 0.28;
            let points = [
                Pos2::new(left, top),
                Pos2::new(right - fold, top),
                Pos2::new(right, top + fold),
                Pos2::new(right, bottom),
                Pos2::new(left, bottom),
                Pos2::new(left, top),
            ];
            painter.add(egui::Shape::line(points.to_vec(), line));
            painter.line_segment(
                [
                    Pos2::new(right - fold, top),
                    Pos2::new(right - fold, top + fold),
                ],
                line,
            );
            painter.line_segment(
                [
                    Pos2::new(right - fold, top + fold),
                    Pos2::new(right, top + fold),
                ],
                line,
            );
        }
        "storage" => {
            let left = center.x - radius * 0.58;
            let right = center.x + radius * 0.58;
            let top = center.y - radius * 0.48;
            let bottom = center.y + radius * 0.48;
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, bottom)),
                radius * 0.12,
                color.gamma_multiply(0.28),
            );
            painter.line_segment([Pos2::new(left, top), Pos2::new(left, bottom)], line);
            painter.line_segment([Pos2::new(right, top), Pos2::new(right, bottom)], line);
            for y in [-0.48, 0.0, 0.48] {
                painter.add(egui::Shape::ellipse_stroke(
                    Pos2::new(center.x, center.y + radius * y),
                    Vec2::new(radius * 0.58, radius * 0.2),
                    line,
                ));
            }
            painter.add(egui::Shape::ellipse_filled(
                Pos2::new(center.x, top),
                Vec2::new(radius * 0.58, radius * 0.2),
                color.gamma_multiply(0.48),
            ));
            painter.add(egui::Shape::ellipse_stroke(
                Pos2::new(center.x, top),
                Vec2::new(radius * 0.58, radius * 0.2),
                line,
            ));
        }
        "recovery" => {
            let leaf = vec![
                Pos2::new(center.x - radius * 0.66, center.y + radius * 0.46),
                Pos2::new(center.x - radius * 0.50, center.y - radius * 0.22),
                Pos2::new(center.x - radius * 0.08, center.y - radius * 0.68),
                Pos2::new(center.x + radius * 0.64, center.y - radius * 0.55),
                Pos2::new(center.x + radius * 0.45, center.y + radius * 0.10),
                Pos2::new(center.x - radius * 0.12, center.y + radius * 0.54),
            ];
            painter.add(egui::Shape::convex_polygon(
                leaf,
                color.gamma_multiply(0.28),
                line,
            ));
            painter.line_segment(
                [
                    Pos2::new(center.x - radius * 0.48, center.y + radius * 0.42),
                    Pos2::new(center.x + radius * 0.42, center.y - radius * 0.42),
                ],
                line,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - radius * 0.08, center.y + radius * 0.03),
                    Pos2::new(center.x + radius * 0.25, center.y + radius * 0.14),
                ],
                line,
            );
        }
        "clock" => {
            painter.circle_stroke(center, radius * 0.72, line);
            painter.line_segment(
                [center, Pos2::new(center.x, center.y - radius * 0.42)],
                line,
            );
            painter.line_segment(
                [
                    center,
                    Pos2::new(center.x + radius * 0.36, center.y + radius * 0.18),
                ],
                line,
            );
        }
        _ => {
            let leaf = vec![
                Pos2::new(center.x - radius * 0.55, center.y + radius * 0.3),
                Pos2::new(center.x - radius * 0.15, center.y - radius * 0.55),
                Pos2::new(center.x + radius * 0.58, center.y - radius * 0.5),
                Pos2::new(center.x + radius * 0.38, center.y + radius * 0.22),
                Pos2::new(center.x - radius * 0.55, center.y + radius * 0.3),
            ];
            painter.add(egui::Shape::line(leaf, line));
            painter.line_segment(
                [
                    Pos2::new(center.x - radius * 0.42, center.y + radius * 0.42),
                    Pos2::new(center.x + radius * 0.35, center.y - radius * 0.3),
                ],
                line,
            );
        }
    }
}

fn render_toolbar(
    ui: &mut Ui,
    width: f32,
    state: &mut DuplicatesViewState,
    modals: &mut ModalManager,
    t: &ThemeTokens,
) {
    egui::Frame::none()
        .fill(t.bg_surface)
        .rounding(8.0_f32)
        .stroke(Stroke::new(1.0_f32, t.border))
        .inner_margin(Margin::symmetric(12.0, 9.0))
        .show(ui, |ui| {
            ui.set_width((width - 24.0).max(280.0));
            ui.scope(|ui| {
                let visuals = ui.visuals_mut();
                visuals.extreme_bg_color = t.bg_input;
                visuals.widgets.inactive.bg_fill = t.bg_elevated;
                visuals.widgets.inactive.weak_bg_fill = t.bg_elevated;
                visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, t.border);
                visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, t.text);
                visuals.widgets.hovered.bg_fill = t.bg_container;
                visuals.widgets.hovered.weak_bg_fill = t.bg_container;
                visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, t.accent);
                visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, t.text);
                visuals.widgets.active.bg_fill = t.bg_elevated;
                visuals.widgets.active.weak_bg_fill = t.bg_elevated;
                visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, t.accent);
                visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, t.text);

            ui.horizontal_wrapped(|ui| {
                // Search Input Box (with search icon hint)
                ui.add_sized(
                    [
                        (width * 0.28).clamp(220.0, 360.0),
                        32.0,
                    ],
                    egui::TextEdit::singleline(&mut state.search_query)
                        .hint_text("🔍 Search duplicate files or groups…")
                        .vertical_align(egui::Align::Center),
                );

                ui.add_space(4.0);

                // Category Filter Dropdown
                egui::ComboBox::from_id_salt("dup_category_filter")
                    .selected_text(format!("Category: {}", state.category_filter))
                    .width(145.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut state.category_filter, "All".to_string(), "All");
                        for cat in FileCategory::ALL {
                            ui.selectable_value(&mut state.category_filter, cat.display_name().to_string(), cat.display_name());
                        }
                    });

                // Sort Dropdown
                egui::ComboBox::from_id_salt("dup_sort_filter")
                    .selected_text(match state.sort_option {
                        1 => "Sort by: Group Size",
                        2 => "Sort by: File Name A–Z",
                        3 => "Sort by: File Size",
                        _ => "Sort by: Total Size",
                    })
                    .width(165.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut state.sort_option, 0, "Sort by: Total Size");
                        ui.selectable_value(&mut state.sort_option, 1, "Sort by: Group Size");
                        ui.selectable_value(&mut state.sort_option, 2, "Sort by: File Name A–Z");
                        ui.selectable_value(&mut state.sort_option, 3, "Sort by: File Size");
                    });

                // Group Size Dropdown (Matches Reference Screenshot)
                egui::ComboBox::from_id_salt("dup_group_size_filter")
                    .selected_text(match state.group_size_filter {
                        1 => "Group size: 2 copies",
                        2 => "Group size: 3+ copies",
                        3 => "Group size: 5+ copies",
                        _ => "Group size: All",
                    })
                    .width(160.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut state.group_size_filter, 0, "Group size: All");
                        ui.selectable_value(&mut state.group_size_filter, 1, "Group size: 2 copies");
                        ui.selectable_value(&mut state.group_size_filter, 2, "Group size: 3+ copies");
                        ui.selectable_value(&mut state.group_size_filter, 3, "Group size: 5+ copies");
                    });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button(RichText::new("✦  Auto Select").strong())
                        .on_hover_text("Select redundant copies while preserving the primary keeper in each group")
                        .clicked()
                    {
                        let mut count = 0;
                        for group in &mut state.duplicate_groups {
                            for (index, item) in group.items.iter_mut().enumerate() {
                                item.selected_for_trash = index > 0;
                                if index > 0 {
                                    count += 1;
                                }
                            }
                        }
                        modals.show_toast(format!("Auto-selected {} redundant copies", count), false);
                    }

                });
            });
            });
        });
}

fn render_batch_action_bar(
    ui: &mut Ui,
    width: f32,
    group_count: usize,
    file_count: usize,
    selected_count: usize,
    selected_bytes: u64,
    state: &mut DuplicatesViewState,
    modals: &mut ModalManager,
    t: &ThemeTokens,
) {
    egui::Frame::none()
        .fill(Color32::from_rgb(20, 28, 46))
        .rounding(8.0_f32)
        .stroke(Stroke::new(1.0_f32, t.border))
        .inner_margin(Margin::symmetric(14.0, 9.0))
        .show(ui, |ui| {
            ui.set_width((width - 28.0).max(280.0));
            ui.horizontal(|ui| {
                ui.label(RichText::new("▱").size(15.0).color(t.purple));
                ui.label(
                    RichText::new(format!("{} groups", group_count))
                        .strong()
                        .color(Color32::WHITE),
                );
                ui.separator();
                ui.label(RichText::new(format!("{} files", file_count)).color(t.text_secondary));
                ui.separator();

                if selected_count > 0 {
                    ui.label(
                        RichText::new(format!(
                            "●  {} selected ({})",
                            selected_count,
                            format_size(selected_bytes)
                        ))
                        .strong()
                        .color(Color32::from_rgb(248, 113, 113)),
                    );
                } else {
                    ui.label(RichText::new("0 selected").color(t.text_muted));
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let btn_fill = if selected_count > 0 {
                        Color32::from_rgb(220, 38, 38)
                    } else {
                        Color32::from_rgb(28, 36, 54)
                    };
                    let btn = ui.add_enabled(
                        selected_count > 0,
                        egui::Button::new(
                            RichText::new(format!("🗑  Move to Trash ({})", selected_count))
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(btn_fill),
                    );

                    if btn.clicked() {
                        let selected_paths: Vec<PathBuf> = state
                            .duplicate_groups
                            .iter()
                            .flat_map(|g| &g.items)
                            .filter(|i| i.selected_for_trash)
                            .map(|i| i.path.clone())
                            .collect();
                        if !selected_paths.is_empty() {
                            modals.pending_confirm = Some(ConfirmAction::MoveMultipleToTrash(
                                selected_paths,
                                selected_bytes,
                            ));
                        }
                    }

                    if ui
                        .add_enabled(selected_count > 0, egui::Button::new("Deselect all"))
                        .clicked()
                    {
                        for group in &mut state.duplicate_groups {
                            for item in &mut group.items {
                                item.selected_for_trash = false;
                            }
                        }
                    }

                    if ui
                        .button(RichText::new("Keep Shortest").size(11.0))
                        .on_hover_text("Smart Select: Keep file closest to root in each group, select deep copies for trash")
                        .clicked()
                    {
                        for group in &mut state.duplicate_groups {
                            group.apply_smart_selection(crate::duplicates::SmartSelectionStrategy::KeepShortestPath);
                        }
                    }

                    if ui
                        .button(RichText::new("Keep Oldest").size(11.0))
                        .on_hover_text("Smart Select: Keep original oldest file in each group, select newer copies for trash")
                        .clicked()
                    {
                        for group in &mut state.duplicate_groups {
                            group.apply_smart_selection(crate::duplicates::SmartSelectionStrategy::KeepOldest);
                        }
                    }

                    if ui
                        .button(RichText::new("Keep Newest").size(11.0))
                        .on_hover_text("Smart Select: Keep newest file in each group, select older copies for trash")
                        .clicked()
                    {
                        for group in &mut state.duplicate_groups {
                            group.apply_smart_selection(crate::duplicates::SmartSelectionStrategy::KeepNewest);
                        }
                    }
                });
            });
        });
}

fn render_duplicate_group_card(
    ui: &mut Ui,
    width: f32,
    index: usize,
    state: &mut DuplicatesViewState,
    modals: &mut ModalManager,
    t: &ThemeTokens,
) {
    let (thumbnail_cache, thumbnail_pending, thumbnail_tx, file_icon_cache) = (
        &mut state.thumbnail_cache,
        &mut state.thumbnail_pending,
        &state.thumbnail_tx,
        &mut state.file_icon_cache,
    );
    let group = &mut state.duplicate_groups[index];
    let is_collapsed = state.collapsed_groups.contains(&group.id);
    let all_copies_selected = group.items.iter().skip(1).all(|i| i.selected_for_trash);
    let mut group_checkbox = all_copies_selected && group.items.len() > 1;

    egui::Frame::none()
        .fill(t.bg_surface)
        .rounding(10.0_f32)
        .stroke(Stroke::new(1.0_f32, t.border))
        .inner_margin(Margin::same(12.0))
        .show(ui, |ui| {
            ui.set_width(width - 24.0);

            // Group Card Header Row
            let header_rect =
                Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), 50.0));
            ui.painter().rect_filled(header_rect, 8.0, t.bg_elevated);
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 50.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    // Group Checkbox
                    if render_selection_checkbox(ui, &mut group_checkbox, true, 18.0).clicked() {
                        for (idx, item) in group.items.iter_mut().enumerate() {
                            if idx > 0 {
                                item.selected_for_trash = group_checkbox;
                            }
                        }
                    }
                    ui.add_space(6.0);

                    // Category Icon Badge (Colored Rounded Square matching Reference Screenshot)
                    let (cat_rect, _) =
                        ui.allocate_exact_size(Vec2::new(32.0, 32.0), Sense::hover());
                    let cat_color = group.category.color();
                    ui.painter()
                        .rect_filled(cat_rect, 7.0_f32, cat_color.gamma_multiply(0.25));
                    ui.painter().rect_stroke(
                        cat_rect,
                        7.0_f32,
                        Stroke::new(1.0_f32, cat_color.gamma_multiply(0.70)),
                    );
                    draw_file_type_icon(ui, cat_rect, &group.extension, file_icon_cache);

                    ui.add_space(6.0);

                    // File Name and Copies Subtitle
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            RichText::new(&group.name)
                                .size(13.5)
                                .strong()
                                .color(Color32::WHITE),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} duplicate files  •  {} total",
                                group.items.len(),
                                format_size(group.total_size_bytes)
                            ))
                            .size(11.0)
                            .color(t.text_secondary),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Chevron expand/collapse toggle
                        let chevron = if is_collapsed { "▾" } else { "▴" };
                        if ui
                            .button(RichText::new(chevron).size(13.0).strong())
                            .clicked()
                        {
                            if is_collapsed {
                                state.collapsed_groups.remove(&group.id);
                            } else {
                                state.collapsed_groups.insert(group.id.clone());
                            }
                        }

                        ui.add_space(6.0);

                        // Category Pill Badge
                        egui::Frame::none()
                            .fill(Color32::from_rgba_unmultiplied(
                                cat_color.r(),
                                cat_color.g(),
                                cat_color.b(),
                                28,
                            ))
                            .rounding(12.0_f32)
                            .stroke(Stroke::new(
                                1.0_f32,
                                Color32::from_rgba_unmultiplied(
                                    cat_color.r(),
                                    cat_color.g(),
                                    cat_color.b(),
                                    100,
                                ),
                            ))
                            .inner_margin(Margin::symmetric(10.0, 5.0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(group.category.display_name())
                                        .size(11.0)
                                        .strong()
                                        .color(t.text),
                                );
                            });

                        ui.add_space(6.0);

                        // Static size badge with enough contrast to read as a value, not a disabled control.
                        egui::Frame::none()
                            .fill(Color32::from_rgb(38, 54, 82))
                            .rounding(12.0_f32)
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(83, 108, 151)))
                            .inner_margin(Margin::symmetric(10.0, 5.0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format_size(group.total_size_bytes))
                                        .size(11.5)
                                        .strong()
                                        .color(Color32::from_rgb(226, 235, 250)),
                                );
                            });
                    });
                },
            );

            // Expanded Card Body
            if !is_collapsed {
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);

                let is_image_group = group.category == FileCategory::Images;

                let row_w = (width - 44.0).max(200.0);
                if is_image_group {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                        for item in group.items.iter_mut() {
                            render_image_thumb_card(
                                ui,
                                item,
                                thumbnail_cache,
                                thumbnail_pending,
                                thumbnail_tx,
                            );
                        }
                    });
                    ui.add_space(8.0);
                }

                for item in group.items.iter_mut() {
                    render_compact_path_row(ui, row_w, item, modals, t, file_icon_cache);
                }

                ui.add_space(6.0);

                // Group Bottom Action Bar (Matches Reference Screenshot)
                ui.horizontal(|ui| {
                    let all_sel_text = format!("Select All ({})", group.items.len());
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(all_sel_text).strong().color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(37, 99, 235)),
                        )
                        .clicked()
                    {
                        for (idx, item) in group.items.iter_mut().enumerate() {
                            if idx > 0 {
                                item.selected_for_trash = true;
                            }
                        }
                    }

                    if ui
                        .button(RichText::new("✓ Keep One (Recommended)").color(Color32::WHITE))
                        .clicked()
                    {
                        for (idx, item) in group.items.iter_mut().enumerate() {
                            item.selected_for_trash = idx > 0;
                        }
                    }

                    let group_selected_count =
                        group.items.iter().filter(|i| i.selected_for_trash).count();
                    let group_selected_bytes: u64 = group
                        .items
                        .iter()
                        .filter(|i| i.selected_for_trash)
                        .map(|i| i.size_bytes)
                        .sum();
                    if ui
                        .add_enabled(
                            group_selected_count > 0,
                            egui::Button::new(RichText::new("🗑 Delete Selected").strong().color(
                                if group_selected_count > 0 {
                                    Color32::from_rgb(248, 113, 113)
                                } else {
                                    Color32::from_rgb(100, 116, 139)
                                },
                            ))
                            .stroke(Stroke::new(
                                1.0_f32,
                                if group_selected_count > 0 {
                                    Color32::from_rgb(239, 68, 68)
                                } else {
                                    Color32::from_rgb(30, 41, 59)
                                },
                            )),
                        )
                        .clicked()
                    {
                        let paths: Vec<PathBuf> = group
                            .items
                            .iter()
                            .filter(|i| i.selected_for_trash)
                            .map(|i| i.path.clone())
                            .collect();
                        if !paths.is_empty() {
                            modals.pending_confirm = Some(ConfirmAction::MoveMultipleToTrash(
                                paths,
                                group_selected_bytes,
                            ));
                        }
                    }

                    if let Some(first) = group.items.first() {
                        let path_clone = first.path.clone();
                        if ui
                            .button(RichText::new("📁 Open File Location").color(t.text_secondary))
                            .clicked()
                        {
                            let _ = FileActions::open_in_file_manager(&path_clone);
                        }
                    }
                });
            }
        });
}

fn draw_file_type_icon(
    ui: &mut Ui,
    rect: Rect,
    extension: &str,
    cache: &mut HashMap<String, Option<egui::TextureHandle>>,
) {
    let extension = extension.trim_start_matches('.').to_ascii_lowercase();
    let (accent, kind, label) = file_icon_style(&extension);
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, accent.gamma_multiply(0.20));
    painter.rect_stroke(rect, 6.0, Stroke::new(1.0_f32, accent.gamma_multiply(0.55)));

    if let Some(texture) = load_custom_file_icon(ui, &extension, cache) {
        let image_rect = fit_rect(rect.shrink(3.0), texture.size_vec2());
        painter.image(
            texture.id(),
            image_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        return;
    }

    let stroke = Stroke::new(1.5_f32, accent);
    let inset = rect.shrink((rect.width().min(rect.height()) * 0.22).max(3.0));
    match kind {
        "video" => {
            painter.rect_stroke(inset, 3.0, stroke);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(inset.center().x - 2.0, inset.center().y - 4.0),
                    Pos2::new(inset.center().x + 4.0, inset.center().y),
                    Pos2::new(inset.center().x - 2.0, inset.center().y + 4.0),
                ],
                accent,
                Stroke::NONE,
            ));
        }
        "audio" => {
            let x = inset.center().x + 2.0;
            let y = inset.top() + 1.0;
            painter.line_segment(
                [Pos2::new(x, y), Pos2::new(x, inset.bottom() - 3.0)],
                Stroke::new(2.0_f32, accent),
            );
            painter.line_segment(
                [Pos2::new(x, y), Pos2::new(x + 4.0, y + 1.0)],
                Stroke::new(2.0_f32, accent),
            );
            painter.circle_filled(Pos2::new(x - 2.0, inset.bottom() - 2.0), 2.5, accent);
            painter.circle_filled(Pos2::new(x + 2.0, inset.bottom()), 2.5, accent);
        }
        "image" => {
            painter.rect_stroke(inset, 2.0, stroke);
            painter.circle_filled(
                Pos2::new(inset.left() + 3.0, inset.top() + 3.0),
                1.5,
                accent,
            );
            painter.line_segment(
                [
                    Pos2::new(inset.left() + 1.0, inset.bottom() - 1.0),
                    Pos2::new(inset.center().x, inset.center().y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(inset.center().x, inset.center().y),
                    Pos2::new(inset.right() - 1.0, inset.bottom() - 1.0),
                ],
                stroke,
            );
        }
        _ => {
            let left = inset.left();
            let right = inset.right();
            let top = inset.top();
            let bottom = inset.bottom();
            painter.add(egui::Shape::line(
                vec![
                    Pos2::new(left, top),
                    Pos2::new(right - 4.0, top),
                    Pos2::new(right, top + 4.0),
                    Pos2::new(right, bottom),
                    Pos2::new(left, bottom),
                    Pos2::new(left, top),
                ],
                stroke,
            ));
            if kind == "code" || kind == "pdf" || kind == "archive" {
                painter.text(
                    inset.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional((rect.width() * 0.25).clamp(5.0, 8.0)),
                    accent,
                );
            } else {
                painter.line_segment(
                    [
                        Pos2::new(inset.left() + 2.0, inset.center().y - 1.0),
                        Pos2::new(inset.right() - 2.0, inset.center().y - 1.0),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        Pos2::new(inset.left() + 2.0, inset.center().y + 2.0),
                        Pos2::new(inset.right() - 2.0, inset.center().y + 2.0),
                    ],
                    stroke,
                );
            }
        }
    }
}

fn file_icon_style(extension: &str) -> (Color32, &'static str, &'static str) {
    let code_label = match extension {
        "py" | "pyw" => "Py",
        "rs" => "Rs",
        "java" => "Ja",
        "go" => "Go",
        "js" | "jsx" | "mjs" | "cjs" => "JS",
        "ts" | "tsx" => "TS",
        "c" | "h" => "C",
        "cc" | "cpp" | "cxx" | "hpp" => "C++",
        "cs" => "C#",
        "php" => "PHP",
        "rb" => "Rb",
        "swift" => "Sw",
        "kt" | "kts" => "Kt",
        "dart" => "Da",
        "scala" | "sc" => "Sc",
        "clj" | "cljs" | "cljc" => "Clj",
        "ex" | "exs" => "Ex",
        "erl" | "hrl" => "Erl",
        "hs" | "lhs" => "Hs",
        "fs" | "fsi" | "fsx" => "Fs",
        "pl" | "pm" => "Pl",
        "jl" => "Jl",
        "zig" => "Zi",
        "groovy" | "gradle" => "Gr",
        "vue" => "Vu",
        "svelte" => "Sv",
        "astro" => "As",
        "graphql" | "gql" => "GQL",
        "proto" => "Pro",
        "lua" => "Lu",
        "r" => "R",
        "sql" => "SQL",
        "html" | "htm" => "HTML",
        "css" | "scss" | "sass" => "CSS",
        "json" => "{}",
        "xml" => "XML",
        "sh" | "bash" | "zsh" => "SH",
        "md" | "markdown" => "MD",
        "txt" | "log" => "TXT",
        _ => "",
    };
    match extension {
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" | "flv" | "mpeg" | "mpg" | "3gp"
        | "m2ts" | "mts" | "vob" | "ogv" | "asf" | "rm" | "rmvb" => {
            (Color32::from_rgb(167, 139, 250), "video", "")
        }
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" | "opus" | "mid" | "midi"
        | "aiff" | "alac" | "ape" | "amr" | "m4b" | "ac3" => {
            (Color32::from_rgb(52, 211, 153), "audio", "")
        }
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "ico" | "avif"
        | "heic" | "heif" => (Color32::from_rgb(56, 189, 248), "image", ""),
        "pdf" => (Color32::from_rgb(248, 113, 113), "pdf", "PDF"),
        "zip" | "7z" | "rar" | "tar" | "gz" | "bz2" | "xz" => {
            (Color32::from_rgb(251, 146, 60), "archive", "ZIP")
        }
        _ if !code_label.is_empty() => (Color32::from_rgb(56, 189, 248), "code", code_label),
        "doc" | "docx" | "odt" | "rtf" => (Color32::from_rgb(96, 165, 250), "document", "DOC"),
        "xls" | "xlsx" | "csv" | "ods" => (Color32::from_rgb(52, 211, 153), "document", "XLS"),
        "ppt" | "pptx" | "odp" => (Color32::from_rgb(251, 146, 60), "document", "PPT"),
        _ => (Color32::from_rgb(148, 163, 184), "document", ""),
    }
}

fn load_custom_file_icon(
    ui: &Ui,
    extension: &str,
    cache: &mut HashMap<String, Option<egui::TextureHandle>>,
) -> Option<egui::TextureHandle> {
    if extension.is_empty() {
        return None;
    }
    if !cache.contains_key(extension) {
        let custom = CUSTOM_FILE_ICONS
            .iter()
            .find(|(file_type, _, _)| *file_type == extension)
            .and_then(|(_, format, bytes)| {
                if *format == "svg" {
                    egui_extras::image::load_svg_bytes(bytes).ok()
                } else {
                    image::load_from_memory(bytes).ok().map(|image| {
                        let image = image.thumbnail(128, 128).to_rgba8();
                        egui::ColorImage::from_rgba_unmultiplied(
                            [image.width() as usize, image.height() as usize],
                            image.as_raw(),
                        )
                    })
                }
            })
            .map(|image| {
                ui.ctx().load_texture(
                    format!("duplicate_file_icon_{extension}"),
                    image,
                    egui::TextureOptions::LINEAR,
                )
            });
        if cache.len() >= 256 {
            if let Some(oldest) = cache.keys().next().cloned() {
                cache.remove(&oldest);
            }
        }
        cache.insert(extension.to_owned(), custom);
    }
    cache.get(extension).and_then(Clone::clone)
}

fn fit_rect(bounds: Rect, image_size: Vec2) -> Rect {
    let scale =
        (bounds.width() / image_size.x.max(1.0)).min(bounds.height() / image_size.y.max(1.0));
    let size = image_size * scale;
    Rect::from_center_size(bounds.center(), size)
}

fn draw_double_document_icon(painter: &egui::Painter, center: Pos2, _color: Color32) {
    let cyan = Color32::from_rgb(61, 202, 255);
    let violet = Color32::from_rgb(130, 118, 255);
    painter.circle_filled(
        center,
        14.0,
        Color32::from_rgba_unmultiplied(56, 189, 248, 22),
    );

    let back_rect = Rect::from_min_size(
        Pos2::new(center.x - 4.0, center.y - 12.0),
        Vec2::new(14.0, 18.0),
    );
    painter.rect_filled(back_rect, 2.5, Color32::from_rgb(43, 70, 132));
    painter.rect_stroke(back_rect, 2.5, Stroke::new(1.3_f32, violet));

    let front_rect = Rect::from_min_size(
        Pos2::new(center.x - 10.0, center.y - 8.0),
        Vec2::new(16.0, 21.0),
    );
    painter.rect_filled(front_rect, 2.5, Color32::from_rgb(25, 92, 158));
    painter.rect_stroke(front_rect, 2.5, Stroke::new(1.5_f32, cyan));
    painter.line_segment(
        [
            Pos2::new(front_rect.right() - 5.0, front_rect.top()),
            Pos2::new(front_rect.right() - 5.0, front_rect.top() + 5.0),
        ],
        Stroke::new(1.1_f32, Color32::from_rgb(180, 235, 255)),
    );
    painter.line_segment(
        [
            Pos2::new(front_rect.right() - 5.0, front_rect.top() + 5.0),
            Pos2::new(front_rect.right(), front_rect.top() + 5.0),
        ],
        Stroke::new(1.1_f32, Color32::from_rgb(180, 235, 255)),
    );
    painter.line_segment(
        [
            Pos2::new(front_rect.left() + 4.0, front_rect.center().y + 2.0),
            Pos2::new(front_rect.right() - 4.0, front_rect.center().y + 2.0),
        ],
        Stroke::new(1.0_f32, cyan),
    );
}

fn draw_hero_scanner_artwork(painter: &egui::Painter, center: Pos2, radius: f32) {
    let texture = duplicate_hero_texture(painter.ctx());
    let diameter = radius * 2.0;
    let rect = Rect::from_center_size(center, Vec2::splat(diameter));
    painter.image(
        texture.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

#[cfg(test)]
mod kpi_icon_tests {
    #[test]
    fn supplied_kpi_icons_rasterize() {
        let icons: [&[u8]; 8] = [
            include_bytes!("../../assets/kpi-icons/groups.svg"),
            include_bytes!("../../assets/kpi-icons/files.svg"),
            include_bytes!("../../assets/kpi-icons/storage.svg"),
            include_bytes!("../../assets/kpi-icons/recovery.svg"),
            include_bytes!("../../assets/kpi-icons/duplicate-groups.svg"),
            include_bytes!("../../assets/kpi-icons/duplicate-files.svg"),
            include_bytes!("../../assets/kpi-icons/wasted-space.svg"),
            include_bytes!("../../assets/kpi-icons/space-recovery.svg"),
        ];
        for svg in icons {
            let image = egui_extras::image::load_svg_bytes_with_size(
                svg,
                Some(egui::SizeHint::Size(96, 96)),
            )
            .expect("KPI SVG should parse and rasterize");
            assert!(image.size[0] > 0 && image.size[1] > 0);
        }
    }
}

fn draw_circular_progress_ring(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    stroke_w: f32,
    track_color: Color32,
    ring_color: Color32,
    fraction: f32,
    scanning: bool,
) {
    painter.circle_stroke(center, radius, Stroke::new(stroke_w, track_color));
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction <= 0.0 {
        return;
    }

    let start_color = if scanning {
        Color32::from_rgb(38, 211, 255)
    } else {
        ring_color
    };
    let end_color = if scanning {
        Color32::from_rgb(139, 92, 246)
    } else {
        ring_color
    };
    let sweep = fraction * TAU;
    draw_ring_arc_glow(painter, center, radius, sweep, start_color, end_color);
    draw_ring_arc(
        painter,
        center,
        radius,
        stroke_w,
        sweep,
        start_color,
        end_color,
    );
}

fn ring_arc_points(center: Pos2, radius: f32, sweep: f32) -> Vec<Pos2> {
    let steps = ((sweep * 36.0).ceil() as usize).clamp(4, 96);
    (0..=steps)
        .map(|index| {
            let angle = -std::f32::consts::FRAC_PI_2 + sweep * index as f32 / steps as f32;
            Pos2::new(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            )
        })
        .collect()
}

fn draw_ring_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    width: f32,
    sweep: f32,
    start_color: Color32,
    end_color: Color32,
) {
    let points = ring_arc_points(center, radius, sweep);
    for (index, pair) in points.windows(2).enumerate() {
        let amount = (index as f32 + 0.5) / (points.len() - 1) as f32;
        painter.line_segment(
            [pair[0], pair[1]],
            Stroke::new(width, start_color.lerp_to_gamma(end_color, amount)),
        );
    }
    painter.circle_filled(points[0], width * 0.5, start_color);
    painter.circle_filled(*points.last().unwrap(), width * 0.5, end_color);
}

fn draw_ring_arc_glow(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    sweep: f32,
    start_color: Color32,
    end_color: Color32,
) {
    for (width, alpha) in [(18.0_f32, 7), (11.0_f32, 13), (6.0_f32, 20)] {
        let with_alpha = |color: Color32| {
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
        };
        draw_ring_arc(
            painter,
            center,
            radius,
            width,
            sweep,
            with_alpha(start_color),
            with_alpha(end_color),
        );
    }
}

fn paint_rounded_vertical_gradient(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    top: Color32,
    bottom: Color32,
) {
    let radius = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let corners = [
        (
            Pos2::new(rect.left() + radius, rect.top() + radius),
            std::f32::consts::PI,
            1.5 * std::f32::consts::PI,
        ),
        (
            Pos2::new(rect.right() - radius, rect.top() + radius),
            1.5 * std::f32::consts::PI,
            2.0 * std::f32::consts::PI,
        ),
        (
            Pos2::new(rect.right() - radius, rect.bottom() - radius),
            0.0,
            0.5 * std::f32::consts::PI,
        ),
        (
            Pos2::new(rect.left() + radius, rect.bottom() - radius),
            0.5 * std::f32::consts::PI,
            std::f32::consts::PI,
        ),
    ];

    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), top.lerp_to_gamma(bottom, 0.5));
    let mut contour = Vec::with_capacity(36);
    for (corner, start, end) in corners {
        for step in 0..=8 {
            let angle = start + (end - start) * step as f32 / 8.0;
            let point = Pos2::new(
                corner.x + radius * angle.cos(),
                corner.y + radius * angle.sin(),
            );
            if contour
                .last()
                .is_none_or(|last: &Pos2| last.distance_sq(point) > 0.01)
            {
                contour.push(point);
            }
        }
    }

    for point in &contour {
        let amount = ((point.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        mesh.colored_vertex(*point, top.lerp_to_gamma(bottom, amount));
    }
    for index in 0..contour.len() {
        let current = index as u32 + 1;
        let next = ((index + 1) % contour.len()) as u32 + 1;
        mesh.add_triangle(0, current, next);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn centered_message(
    ui: &mut Ui,
    fill: Color32,
    border: Color32,
    icon: &str,
    title: &str,
    description: &str,
    t: &ThemeTokens,
) {
    ui.add_space(28.0);
    ui.vertical_centered(|ui| {
        egui::Frame::none()
            .fill(fill)
            .rounding(12.0_f32)
            .stroke(Stroke::new(1.0_f32, border))
            .inner_margin(Margin::same(24.0))
            .show(ui, |ui| {
                ui.set_max_width(560.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(icon).size(34.0).color(t.cyan));
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(title)
                            .size(16.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    ui.add_space(5.0);
                    ui.label(
                        RichText::new(description)
                            .size(11.5)
                            .color(t.text_secondary),
                    );
                });
            });
    });
}

fn render_image_thumb_card(
    ui: &mut Ui,
    item: &mut DuplicateItem,
    cache: &mut HashMap<PathBuf, ThumbnailEntry>,
    pending: &mut HashSet<PathBuf>,
    tx: &Sender<(PathBuf, Option<egui::ColorImage>)>,
) {
    let card_w = 120.0_f32;
    let card_h = 108.0_f32;
    egui::Frame::none()
        .fill(Color32::from_rgb(12, 16, 26))
        .rounding(6.0_f32)
        .stroke(Stroke::new(
            1.0_f32,
            if item.selected_for_trash {
                Color32::from_rgb(239, 68, 68)
            } else {
                Color32::from_rgb(30, 41, 59)
            },
        ))
        .inner_margin(Margin::same(5.0))
        .show(ui, |ui| {
            ui.set_width(card_w);
            ui.set_height(card_h);

            let (thumb_rect, _) =
                ui.allocate_exact_size(Vec2::new(card_w - 10.0, 72.0), Sense::hover());
            ui.painter()
                .rect_filled(thumb_rect, 4.0, Color32::from_rgb(24, 32, 48));
            let path = item.path.clone();
            if let Some(entry) = cache.get(&path) {
                if let Some(texture) = &entry.texture {
                    let image_size = texture.size_vec2();
                    let source_aspect = image_size.x / image_size.y.max(1.0);
                    let target_aspect = thumb_rect.width() / thumb_rect.height();
                    let uv = if source_aspect > target_aspect {
                        let visible = target_aspect / source_aspect;
                        egui::Rect::from_min_max(
                            egui::pos2((1.0 - visible) * 0.5, 0.0),
                            egui::pos2((1.0 + visible) * 0.5, 1.0),
                        )
                    } else {
                        let visible = source_aspect / target_aspect;
                        egui::Rect::from_min_max(
                            egui::pos2(0.0, (1.0 - visible) * 0.5),
                            egui::pos2(1.0, (1.0 + visible) * 0.5),
                        )
                    };
                    ui.painter()
                        .image(texture.id(), thumb_rect, uv, Color32::WHITE);
                } else if entry.failed {
                    ui.painter().text(
                        thumb_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Preview unavailable",
                        egui::FontId::proportional(9.0),
                        Color32::from_rgb(148, 163, 184),
                    );
                }
            } else if !pending.contains(&path) && pending.len() < 6 {
                let extension = extension_for_preview(&path);
                if matches!(extension.as_str(), "png" | "jpg" | "jpeg") {
                    pending.insert(path.clone());
                    let sender = tx.clone();
                    let ctx = ui.ctx().clone();
                    std::thread::spawn(move || {
                        let decoded = image::open(&path).ok().map(|image| {
                            let image = image.thumbnail(320, 200).to_rgba8();
                            egui::ColorImage::from_rgba_unmultiplied(
                                [image.width() as usize, image.height() as usize],
                                image.as_raw(),
                            )
                        });
                        let _ = sender.send((path, decoded));
                        ctx.request_repaint();
                    });
                }
            }
            if !matches!(
                extension_for_preview(&item.path).as_str(),
                "png" | "jpg" | "jpeg"
            ) && !cache.contains_key(&item.path)
            {
                ui.painter().text(
                    thumb_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Image preview unsupported",
                    egui::FontId::proportional(8.5),
                    Color32::from_rgb(148, 163, 184),
                );
            }

            ui.add_space(3.0);
            ui.horizontal(|ui| {
                render_selection_checkbox(
                    ui,
                    &mut item.selected_for_trash,
                    !item.is_original,
                    15.0,
                );
                ui.label(
                    RichText::new(format_size(item.size_bytes))
                        .size(10.0)
                        .color(Color32::WHITE),
                );
            });
        });
}

fn extension_for_preview(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn render_selection_checkbox(
    ui: &mut Ui,
    checked: &mut bool,
    enabled: bool,
    size: f32,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), sense);
    if enabled && response.clicked() {
        *checked = !*checked;
    }

    let painter = ui.painter();
    let accent = Color32::from_rgb(59, 130, 246);
    let fill = if *checked {
        accent
    } else {
        Color32::from_rgb(15, 23, 38)
    };
    let stroke = if *checked {
        Color32::from_rgb(147, 197, 253)
    } else {
        Color32::from_rgb(125, 151, 185)
    };
    painter.rect_filled(
        rect,
        4.0,
        fill.gamma_multiply(if enabled { 1.0 } else { 0.5 }),
    );
    painter.rect_stroke(
        rect,
        4.0,
        Stroke::new(
            1.4_f32,
            stroke.gamma_multiply(if enabled { 1.0 } else { 0.5 }),
        ),
    );
    if *checked {
        let points = [
            Pos2::new(rect.left() + size * 0.24, rect.center().y),
            Pos2::new(rect.left() + size * 0.43, rect.bottom() - size * 0.25),
            Pos2::new(rect.right() - size * 0.2, rect.top() + size * 0.24),
        ];
        painter.line_segment([points[0], points[1]], Stroke::new(1.8_f32, Color32::WHITE));
        painter.line_segment([points[1], points[2]], Stroke::new(1.8_f32, Color32::WHITE));
    }
    response.on_hover_text(if enabled {
        "Select this duplicate for trash"
    } else {
        "Original copy is protected"
    })
}

fn render_compact_path_row(
    ui: &mut Ui,
    row_w: f32,
    item: &mut DuplicateItem,
    modals: &mut ModalManager,
    t: &ThemeTokens,
    file_icon_cache: &mut HashMap<String, Option<egui::TextureHandle>>,
) {
    let path_str = item.path.display().to_string();
    egui::Frame::none()
        .fill(Color32::from_rgb(12, 16, 26))
        .rounding(5.0_f32)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(24, 32, 48)))
        .inner_margin(Margin::symmetric(8.0, 5.0))
        .show(ui, |ui| {
            ui.set_width((row_w - 16.0).max(100.0));
            ui.horizontal(|ui| {
                render_selection_checkbox(
                    ui,
                    &mut item.selected_for_trash,
                    !item.is_original,
                    17.0,
                );
                ui.add_space(5.0);
                let (file_icon_rect, _) =
                    ui.allocate_exact_size(Vec2::new(16.0, 18.0), Sense::hover());
                let extension = item
                    .path
                    .extension()
                    .and_then(|value| value.to_str())
                    .unwrap_or("");
                draw_file_type_icon(ui, file_icon_rect, extension, file_icon_cache);
                let text_color = if item.selected_for_trash {
                    Color32::from_rgb(248, 113, 113)
                } else {
                    Color32::from_rgb(226, 232, 240)
                };

                let avail_txt_w = (ui.available_width() - 126.0).max(40.0);
                let max_chars = ((avail_txt_w / 7.0) as usize).clamp(12, 100);
                let short_path = truncate_middle(&path_str, max_chars);

                ui.add_sized(
                    [avail_txt_w, 18.0],
                    egui::Label::new(
                        RichText::new(short_path)
                            .size(11.0)
                            .monospace()
                            .color(text_color),
                    )
                    .truncate(),
                )
                .on_hover_text(&path_str);

                ui.label(
                    RichText::new(&item.modified_date)
                        .size(9.0)
                        .color(Color32::from_rgb(125, 145, 170)),
                );

                if item.is_hardlink {
                    ui.label(
                        RichText::new("HARDLINK")
                            .size(9.0)
                            .color(Color32::from_rgb(56, 189, 248)),
                    )
                    .on_hover_text(
                        "Shares physical inode with another copy in this group (0 bytes wasted)",
                    );
                } else if item.is_original {
                    ui.label(
                        RichText::new("KEEPER")
                            .size(9.0)
                            .color(Color32::from_rgb(74, 222, 128)),
                    );
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if draw_file_action_button(
                        ui,
                        "trash",
                        "Move this file to trash",
                        t.danger,
                        !item.is_original,
                    )
                    .clicked()
                    {
                        modals.pending_confirm = Some(ConfirmAction::MoveToTrash(
                            item.path.clone(),
                            item.size_bytes,
                        ));
                    }

                    if draw_file_action_button(
                        ui,
                        "folder",
                        "Open folder in file manager",
                        t.text_secondary,
                        true,
                    )
                    .clicked()
                    {
                        let _ = FileActions::open_in_file_manager(&item.path);
                    }
                });
            });
        });
    ui.add_space(2.0);
}

fn draw_file_action_button(
    ui: &mut Ui,
    kind: &str,
    tooltip: &str,
    color: Color32,
    enabled: bool,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), sense);
    let painter = ui.painter();
    let ink = if enabled {
        color
    } else {
        color.gamma_multiply(0.35)
    };
    let fill = if enabled && response.hovered() {
        Color32::from_rgb(30, 41, 59)
    } else {
        Color32::TRANSPARENT
    };
    painter.rect_filled(rect, 5.0, fill);
    painter.rect_stroke(
        rect,
        5.0,
        Stroke::new(1.0_f32, Color32::from_rgb(38, 52, 72)),
    );

    if kind == "folder" {
        let x = rect.left() + 6.0;
        let y = rect.top() + 8.0;
        painter.line_segment(
            [Pos2::new(x, y), Pos2::new(x + 4.0, y)],
            Stroke::new(1.5_f32, ink),
        );
        painter.line_segment(
            [Pos2::new(x + 4.0, y), Pos2::new(x + 6.0, y + 2.0)],
            Stroke::new(1.5_f32, ink),
        );
        painter.rect_stroke(
            Rect::from_min_max(
                Pos2::new(x, y + 2.0),
                Pos2::new(rect.right() - 5.0, rect.bottom() - 6.0),
            ),
            2.0,
            Stroke::new(1.5_f32, ink),
        );
    } else {
        let cx = rect.center().x;
        let top = rect.top() + 7.0;
        let bottom = rect.bottom() - 6.0;
        painter.line_segment(
            [Pos2::new(cx - 6.0, top), Pos2::new(cx + 6.0, top)],
            Stroke::new(1.5_f32, ink),
        );
        painter.line_segment(
            [
                Pos2::new(cx - 3.5, top - 2.0),
                Pos2::new(cx + 3.5, top - 2.0),
            ],
            Stroke::new(1.5_f32, ink),
        );
        painter.line_segment(
            [Pos2::new(cx - 4.5, top + 1.0), Pos2::new(cx - 3.5, bottom)],
            Stroke::new(1.5_f32, ink),
        );
        painter.line_segment(
            [Pos2::new(cx + 4.5, top + 1.0), Pos2::new(cx + 3.5, bottom)],
            Stroke::new(1.5_f32, ink),
        );
        painter.line_segment(
            [Pos2::new(cx - 3.5, bottom), Pos2::new(cx + 3.5, bottom)],
            Stroke::new(1.5_f32, ink),
        );
    }
    response.on_hover_text(tooltip)
}
