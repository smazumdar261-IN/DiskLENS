//! src/ui/overview_view.rs
//!
//! DiskLENS Design System 2.0 Overview Page.
//! Specification: DESIGN.md §6 & §7
//!
//! Features:
//! - Ambient Backdrop (top-right & bottom-left smooth radial glow)
//! - Navigation breadcrumbs with Back / Forward / Rescan / Treemap / Open in File Manager
//! - Left: Two-Level Sunburst Chart Card (inner categories, outer children, orange ramp, hover tooltip)
//! - Right: 4 Equal-Height KPI Cards (Logical usage, Disk footprint, Indexed objects, Mount & boundaries)
//! - Toolbar: Segmented control tabs (All Items, Folders, Files, File Types), Search field, List/Grid toggle
//! - Table: 36px header with sort carets, 58px alternating glass rows, relative size change-bars, category pills, actions
//! - Quick Preview Modal: 720×540 glass modal with 40/60 split (metadata + child directory contents)
//! - Context Menu: 32px items, safe actions group, divider, error-tinted Move to Trash
//! - Safety Invariant: Deletion confirmation dialog naming target item and size

use crate::app::ActiveTab;
use crate::models::{AnalysisCache, FileCategory, FileNode, SortColumn, SortOrder};
use crate::ui::glass::{
    flat_row, glass_card, solid_orange_button, with_alpha, CARD_PAD_X, CARD_PAD_Y, CARD_RADIUS,
    GAP, ORANGE, PEACH,
};
use crate::ui::layout_kit::{
    audit, button_label, layout, pill, text_block, text_centered, text_row_left, text_row_right,
    BODY, BUTTON, CAPTION, EYEBROW, ITEM, MONO, PILL, TITLE,
};
use crate::ui::viz::{
    change_bar, columns, fmt_size, kpi_card, kpi_height, ramp, ring_stroke, sunburst, sunburst_hit,
    Col, SunburstItem,
};

const PAGE_GUTTER: f32 = 16.0;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Id, Key, Margin, Painter, Pos2, Rect, Sense, Shape,
    Stroke, Ui, Vec2,
};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

// ── Enums & State ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverviewListTab {
    #[default]
    AllItems,
    Folders,
    Files,
    FileTypes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverviewMode {
    #[default]
    List,
    Grid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverviewTableScope {
    #[default]
    CurrentFolder,
    GlobalDriveHogs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverviewAction {
    Navigate(ActiveTab),
    NavigateToPath(ActiveTab, PathBuf),
    GoBack,
    GoForward,
    OpenInFileManager(PathBuf),
    OpenFile(PathBuf),
    OpenTerminal(PathBuf),
    MoveToTrash(PathBuf, u64),
    PermanentDelete(PathBuf, u64),
    PreviewFile(PathBuf),
    RenameItem(PathBuf, String),
    CopyPath(PathBuf),
    Rescan(PathBuf),
    FilterCategory(FileCategory),
    ElevatePkexec(PathBuf),
    AddToCollector(PathBuf, String, u64, bool, FileCategory),
    SecureShred(PathBuf, u64),
    SetViewMode(OverviewMode),
}

pub struct OverviewViewState {
    pub mode: OverviewMode,
    pub active_list_tab: OverviewListTab,
    pub table_scope: OverviewTableScope,
    pub current_path: PathBuf,
    pub history: Vec<PathBuf>,
    pub history_index: usize,
    pub sort_column: SortColumn,
    pub sort_order: SortOrder,
    pub search_filter: String,
    pub category_filter: Option<FileCategory>,
    pub min_size_filter_mb: f64,
    pub selected_node: Option<PathBuf>,
    pub preview_node: Option<PathBuf>,
    pub preview_file_type: Option<(String, FileCategory)>,
    pub preview_selected_file: Option<PathBuf>,
    pub preview_just_opened: bool,
    pub preview_split_ratio: f32,
    pub table_col_widths: [f32; 6],
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub hovered_category: Option<FileCategory>,
    pub selected_file_type: Option<String>,
    // Confirmation dialog and context menu
    pub confirm_trash: Option<(PathBuf, u64, String)>,
    pub trash_just_opened: bool,
    pub context_menu: Option<(PathBuf, Pos2)>,
    pub context_menu_just_opened: bool,
    pub rename_dialog: Option<(PathBuf, String)>,
    // Scoped breakdown cache (prevents 60 FPS full-tree re-traversals)
    pub cached_path: PathBuf,
    pub cached_cat_breakdown: [u64; FileCategory::ALL.len()],
    pub cached_file_types: Vec<ScopedFileTypeSummary>,
    pub preview_blur: crate::ui::fx::BlurBackdrop,
    pub trash_blur: crate::ui::fx::BlurBackdrop,
    pub focus_search: bool,
}

impl Default for OverviewViewState {
    fn default() -> Self {
        Self {
            mode: OverviewMode::List,
            active_list_tab: OverviewListTab::AllItems,
            table_scope: OverviewTableScope::CurrentFolder,
            current_path: PathBuf::new(),
            history: Vec::new(),
            history_index: 0,
            sort_column: SortColumn::Size,
            sort_order: SortOrder::Descending,
            search_filter: String::new(),
            category_filter: None,
            min_size_filter_mb: 0.0,
            selected_node: None,
            preview_node: None,
            preview_file_type: None,
            preview_selected_file: None,
            preview_just_opened: false,
            preview_split_ratio: 0.38,
            table_col_widths: [100.0, 130.0, 80.0, 110.0, 100.0, 85.0],
            can_go_back: false,
            can_go_forward: false,
            hovered_category: None,
            selected_file_type: None,
            confirm_trash: None,
            trash_just_opened: false,
            context_menu: None,
            context_menu_just_opened: false,
            rename_dialog: None,
            cached_path: PathBuf::new(),
            cached_cat_breakdown: [0; FileCategory::ALL.len()],
            cached_file_types: Vec::new(),
            preview_blur: crate::ui::fx::BlurBackdrop::new(),
            trash_blur: crate::ui::fx::BlurBackdrop::new(),
            focus_search: false,
        }
    }
}

impl OverviewViewState {
    pub fn navigate_to(&mut self, path: PathBuf) {
        self.selected_file_type = None;
        if self.current_path == path {
            return;
        }
        if self.history.is_empty() && !self.current_path.as_os_str().is_empty() {
            self.history.push(self.current_path.clone());
            self.history_index = 0;
        }
        if !self.history.is_empty() && self.history_index + 1 < self.history.len() {
            self.history.truncate(self.history_index + 1);
        }
        self.history.push(path.clone());
        self.history_index = self.history.len().saturating_sub(1);
        self.current_path = path;
        self.selected_node = None;
        self.preview_node = None;
        self.preview_file_type = None;
        self.preview_selected_file = None;
        self.preview_just_opened = false;
        self.confirm_trash = None;
        self.trash_just_opened = false;
        self.context_menu = None;
        self.context_menu_just_opened = false;
        self.cached_path = PathBuf::new();
    }

    pub fn can_go_back(&self) -> bool {
        self.can_go_back || self.history_index > 0
    }

    pub fn can_go_forward(&self) -> bool {
        self.can_go_forward
            || (!self.history.is_empty() && self.history_index + 1 < self.history.len())
    }

    pub fn go_back(&mut self) -> Option<PathBuf> {
        if self.history_index > 0 {
            self.history_index -= 1;
            let path = self.history[self.history_index].clone();
            self.current_path = path.clone();
            self.selected_node = None;
            self.preview_node = None;
            self.preview_file_type = None;
            self.preview_selected_file = None;
            self.preview_just_opened = false;
            self.confirm_trash = None;
            self.trash_just_opened = false;
            self.context_menu = None;
            self.context_menu_just_opened = false;
            self.cached_path = PathBuf::new();
            Some(path)
        } else {
            None
        }
    }

    pub fn go_forward(&mut self) -> Option<PathBuf> {
        if !self.history.is_empty() && self.history_index + 1 < self.history.len() {
            self.history_index += 1;
            let path = self.history[self.history_index].clone();
            self.current_path = path.clone();
            self.selected_node = None;
            self.preview_node = None;
            self.preview_file_type = None;
            self.preview_selected_file = None;
            self.preview_just_opened = false;
            self.confirm_trash = None;
            self.trash_just_opened = false;
            self.context_menu = None;
            self.context_menu_just_opened = false;
            self.cached_path = PathBuf::new();
            Some(path)
        } else {
            None
        }
    }
}

// ── Data helpers (preserved for cross-view usage) ───────────────────────────

pub fn category_badge_style(cat: FileCategory) -> (Color32, Color32) {
    match cat {
        FileCategory::Videos => (
            Color32::from_rgb(0xFF, 0x85, 0x33), // Warm amber/orange
            Color32::from_rgb(0xFF, 0xD8, 0xB8), // Crisp light text
        ),
        FileCategory::Images => (
            ORANGE,                              // Brand Orange #F86102
            Color32::from_rgb(0xFF, 0xDE, 0xC4), // Crisp peach/white
        ),
        FileCategory::Documents => (
            PEACH,                               // Peach #FF9A5C
            Color32::from_rgb(0xFF, 0xEE, 0xE2), // Crisp white/peach
        ),
        FileCategory::Code => (
            Color32::from_rgb(0x38, 0xBD, 0xF8), // Light Sky Cyan #38BDF8
            Color32::from_rgb(0xBA, 0xE6, 0xFD), // Crisp ice text
        ),
        FileCategory::Audio => (
            Color32::from_rgb(0xFB, 0xC7, 0xA6), // Light Peach
            Color32::from_rgb(0xFF, 0xF0, 0xE8), // Crisp text
        ),
        FileCategory::Archives => (
            Color32::from_rgb(0xC0, 0x84, 0xFC), // Soft purple #C084FC
            Color32::from_rgb(0xFA, 0xE8, 0xFF), // Crisp lilac text
        ),
        FileCategory::DiskImages => (
            Color32::from_rgb(0x81, 0x8C, 0xF8), // Indigo
            Color32::from_rgb(0xE0, 0xE7, 0xFF), // Crisp text
        ),
        FileCategory::Executables => (
            Color32::from_rgb(0xFB, 0xBF, 0x24), // Gold
            Color32::from_rgb(0xFE, 0xF3, 0xC7), // Crisp text
        ),
        FileCategory::SystemConfig => (
            Color32::from_rgb(0xF8, 0x71, 0x71), // Coral red
            Color32::from_rgb(0xFE, 0xE2, 0xE2), // Crisp text
        ),
        FileCategory::Other => (
            Color32::from_rgb(0x94, 0xA3, 0xB8), // Crisp slate
            Color32::from_rgb(0xF8, 0xFA, 0xFC), // Crisp off-white text
        ),
    }
}

#[derive(Debug, Clone)]
pub struct ScopedFileTypeSummary {
    pub extension: String,
    pub category: FileCategory,
    pub count: u64,
    pub total_size: u64,
    pub latest_modified: Option<SystemTime>,
}

pub fn extract_node_extension(node: &FileNode) -> String {
    node.extension
        .as_ref()
        .map(|e| {
            let clean = e.trim_start_matches('.').to_lowercase();
            if clean.is_empty() {
                "no extension".to_string()
            } else {
                format!(".{}", clean)
            }
        })
        .unwrap_or_else(|| {
            node.path
                .extension()
                .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
                .unwrap_or_else(|| "no extension".to_string())
        })
}

pub fn compute_scoped_file_types(node: &FileNode) -> Vec<ScopedFileTypeSummary> {
    use std::collections::HashMap;
    let mut map: HashMap<String, (FileCategory, u64, u64, Option<SystemTime>)> = HashMap::new();

    fn recurse(
        node: &FileNode,
        map: &mut HashMap<String, (FileCategory, u64, u64, Option<SystemTime>)>,
    ) {
        if !node.is_dir {
            let ext = extract_node_extension(node);
            let entry = map.entry(ext).or_insert((node.category, 0, 0, None));
            entry.1 += 1;
            entry.2 += node.size;
            if let Some(m) = node.modified {
                if entry.3.is_none() || entry.3 < Some(m) {
                    entry.3 = Some(m);
                }
            }
        } else {
            for child in &node.children {
                recurse(child, map);
            }
        }
    }

    recurse(node, &mut map);

    let mut result: Vec<ScopedFileTypeSummary> = map
        .into_iter()
        .map(
            |(ext, (cat, count, total_size, latest_modified))| ScopedFileTypeSummary {
                extension: ext,
                category: cat,
                count,
                total_size,
                latest_modified,
            },
        )
        .collect();

    result.sort_by(|a, b| b.total_size.cmp(&a.total_size));
    result
}

pub fn compute_scoped_category_breakdown(node: &FileNode) -> [u64; FileCategory::ALL.len()] {
    let mut totals = [0u64; FileCategory::ALL.len()];
    fn recurse(node: &FileNode, totals: &mut [u64; FileCategory::ALL.len()]) {
        if !node.is_dir {
            if let Some(pos) = FileCategory::ALL.iter().position(|c| *c == node.category) {
                totals[pos] += node.size;
            }
        } else {
            for child in &node.children {
                recurse(child, totals);
            }
        }
    }
    recurse(node, &mut totals);
    totals
}

#[derive(Clone, Debug)]
pub struct ScopedFileItemDetail {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub allocated_size: u64,
    pub modified: Option<SystemTime>,
    pub category: FileCategory,
}

pub fn collect_files_by_extension(node: &FileNode, target_ext: &str) -> Vec<ScopedFileItemDetail> {
    let mut files = Vec::new();
    let norm_target = target_ext.trim_start_matches('.').to_lowercase();
    let target_is_no_ext = target_ext.eq_ignore_ascii_case("no extension") || target_ext.is_empty();

    fn recurse(
        node: &FileNode,
        norm_target: &str,
        target_is_no_ext: bool,
        files: &mut Vec<ScopedFileItemDetail>,
    ) {
        if !node.is_dir {
            let matches = if target_is_no_ext {
                node.extension.as_deref().unwrap_or("").is_empty()
                    && node.path.extension().is_none()
            } else {
                let ext = extract_node_extension(node);
                let ext_clean = ext.trim_start_matches('.').to_lowercase();
                ext_clean == norm_target
            };

            if matches {
                files.push(ScopedFileItemDetail {
                    name: node.name.clone(),
                    path: node.path.clone(),
                    size: node.size,
                    allocated_size: node.allocated_size,
                    modified: node.modified,
                    category: node.category,
                });
            }
        } else {
            for child in &node.children {
                recurse(child, norm_target, target_is_no_ext, files);
            }
        }
    }

    recurse(node, &norm_target, target_is_no_ext, &mut files);
    files.sort_by(|a, b| b.size.cmp(&a.size));
    files
}

#[derive(Clone, Debug)]
struct TableRowItem {
    name: String,
    path: PathBuf,
    is_dir: bool,
    size: u64,
    items_count: u64,
    modified: Option<SystemTime>,
    category: FileCategory,
    is_file_type: bool,
}

fn collect_overview_rows(
    current_node: &FileNode,
    file_types: &[ScopedFileTypeSummary],
    state: &OverviewViewState,
) -> Vec<TableRowItem> {
    let mut rows: Vec<TableRowItem> = Vec::new();
    let is_file_types_mode = state.active_list_tab == OverviewListTab::FileTypes
        || (state.sort_column == SortColumn::Type
            && state.active_list_tab != OverviewListTab::Folders);

    if is_file_types_mode {
        for s in file_types {
            if !state.search_filter.is_empty() {
                let q = state.search_filter.to_lowercase();
                if !s.extension.to_lowercase().contains(&q)
                    && !s.category.display_name().to_lowercase().contains(&q)
                {
                    continue;
                }
            }
            if let Some(cf) = state.category_filter {
                if s.category != cf {
                    continue;
                }
            }
            rows.push(TableRowItem {
                name: s.extension.clone(),
                path: current_node.path.clone(),
                is_dir: false,
                size: s.total_size,
                items_count: s.count,
                modified: s.latest_modified,
                category: s.category,
                is_file_type: true,
            });
        }
    } else {
        for child in &current_node.children {
            match state.active_list_tab {
                OverviewListTab::Folders if !child.is_dir => continue,
                OverviewListTab::Files if child.is_dir => continue,
                _ => {}
            }
            if !state.search_filter.is_empty() {
                let q = state.search_filter.to_lowercase();
                if !child.name.to_lowercase().contains(&q)
                    && !child.path.to_string_lossy().to_lowercase().contains(&q)
                {
                    continue;
                }
            }
            if let Some(cf) = state.category_filter {
                if child.category != cf {
                    continue;
                }
            }
            rows.push(TableRowItem {
                name: child.name.clone(),
                path: child.path.clone(),
                is_dir: child.is_dir,
                size: child.size,
                items_count: child.file_count + child.dir_count,
                modified: child.modified,
                category: child.category,
                is_file_type: false,
            });
        }
    }

    // Sort
    let sort_col = state.sort_column;
    let sort_ord = state.sort_order;
    rows.sort_by(|a, b| {
        let cmp = match sort_col {
            SortColumn::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortColumn::Size => a.size.cmp(&b.size),
            SortColumn::ItemCount => a.items_count.cmp(&b.items_count),
            SortColumn::Type => {
                if a.is_file_type && b.is_file_type {
                    a.category
                        .display_name()
                        .cmp(b.category.display_name())
                        .then_with(|| a.name.cmp(&b.name))
                } else {
                    a.category
                        .display_name()
                        .cmp(b.category.display_name())
                        .then_with(|| a.is_dir.cmp(&b.is_dir))
                        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                }
            }
            SortColumn::Modified => a.modified.cmp(&b.modified),
        };
        if sort_ord == SortOrder::Descending {
            cmp.reverse()
        } else {
            cmp
        }
    });

    rows
}

// ── Main Overview View Render Entry Point ───────────────────────────────────

pub fn render_overview_view(
    ui: &mut Ui,
    root: &FileNode,
    _cache: &AnalysisCache,
    state: &mut OverviewViewState,
    _dark_mode: bool,
) -> Option<OverviewAction> {
    let mut action: Option<OverviewAction> = None;

    if state.current_path.as_os_str().is_empty() {
        state.current_path = root.path.clone();
    }
    if state.history.is_empty() {
        state.history.push(state.current_path.clone());
        state.history_index = 0;
    }

    let current_node = root.find_node_by_path(&state.current_path).unwrap_or(root);

    // Fast cached scoped stats (only re-traverses filesystem when current_path changes)
    let need_recache = state.cached_path != state.current_path
        || (state.cached_file_types.is_empty()
            && (!current_node.is_dir || !current_node.children.is_empty()));
    if need_recache {
        state.cached_cat_breakdown = compute_scoped_category_breakdown(current_node);
        state.cached_file_types = compute_scoped_file_types(current_node);
        state.cached_path = state.current_path.clone();
    }
    let cat_sizes = state.cached_cat_breakdown;
    let file_types = state.cached_file_types.clone();

    let rows = collect_overview_rows(current_node, &file_types, state);

    let is_preview_open = state.preview_node.is_some() || state.preview_file_type.is_some();
    let is_trash_confirm_open = state.confirm_trash.is_some();
    let is_context_open = state.context_menu.is_some();

    // Vim-Style Keyboard Navigation (Strictly disabled while typing in any text box or when modifiers held)
    let is_typing = ui.memory(|m| m.focused().is_some()) || ui.ctx().wants_keyboard_input();
    let no_modifiers = !ui.input(|i| i.modifiers.ctrl || i.modifiers.alt || i.modifiers.command);
    let vim_enabled = !is_typing && no_modifiers;

    if vim_enabled {
        if is_preview_open {
            if let Some((ref ext, _)) = state.preview_file_type.clone() {
                let matching = collect_files_by_extension(current_node, ext);
                if !matching.is_empty() {
                    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::J))
                        || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowDown))
                    {
                        let cur_idx = state
                            .preview_selected_file
                            .as_ref()
                            .and_then(|p| matching.iter().position(|f| &f.path == p))
                            .unwrap_or(0);
                        let next_idx = (cur_idx + 1).min(matching.len() - 1);
                        state.preview_selected_file = Some(matching[next_idx].path.clone());
                    } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::K))
                        || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowUp))
                    {
                        let cur_idx = state
                            .preview_selected_file
                            .as_ref()
                            .and_then(|p| matching.iter().position(|f| &f.path == p))
                            .unwrap_or(0);
                        let prev_idx = cur_idx.saturating_sub(1);
                        state.preview_selected_file = Some(matching[prev_idx].path.clone());
                    } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter))
                        || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::L))
                    {
                        if let Some(target_p) = &state.preview_selected_file {
                            action = Some(OverviewAction::OpenFile(target_p.clone()));
                        }
                    } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::D)) {
                        if let Some(target_p) = state.preview_selected_file.clone() {
                            if let Some(f) = matching.iter().find(|item| item.path == target_p) {
                                state.confirm_trash =
                                    Some((f.path.clone(), f.size, f.name.clone()));
                                state.trash_just_opened = true;
                            }
                        }
                    } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::H))
                        || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Backspace))
                    {
                        state.preview_file_type = None;
                        state.preview_selected_file = None;
                    }
                }
            } else if let Some(preview_path) = state.preview_node.clone() {
                if let Some(node) = root.find_node_by_path(&preview_path) {
                    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter))
                        || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::L))
                    {
                        if node.is_dir {
                            state.navigate_to(preview_path);
                            state.preview_node = None;
                        } else {
                            action = Some(OverviewAction::OpenFile(preview_path));
                        }
                    } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::H))
                        || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Backspace))
                    {
                        state.preview_node = None;
                    } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::D)) {
                        state.confirm_trash = Some((preview_path, node.size, node.name.clone()));
                        state.trash_just_opened = true;
                    }
                }
            }
        } else if !is_trash_confirm_open && !is_context_open {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Slash)) {
                state.focus_search = true;
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::J))
                || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowDown))
            {
                if !rows.is_empty() {
                    let cur_idx = state.selected_node.as_ref().and_then(|p| {
                        rows.iter().position(|r| {
                            &r.path == p && (r.is_file_type == state.selected_file_type.is_some())
                        })
                    });
                    let next_idx = match cur_idx {
                        None => 0,
                        Some(i) => (i + 1).min(rows.len() - 1),
                    };
                    let item = &rows[next_idx];
                    state.selected_node = Some(item.path.clone());
                    if item.is_file_type {
                        state.selected_file_type = Some(item.name.clone());
                    } else {
                        state.selected_file_type = None;
                    }
                }
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::K))
                || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowUp))
            {
                if !rows.is_empty() {
                    let cur_idx = state.selected_node.as_ref().and_then(|p| {
                        rows.iter().position(|r| {
                            &r.path == p && (r.is_file_type == state.selected_file_type.is_some())
                        })
                    });
                    let prev_idx = match cur_idx {
                        None => 0,
                        Some(i) => i.saturating_sub(1),
                    };
                    let item = &rows[prev_idx];
                    state.selected_node = Some(item.path.clone());
                    if item.is_file_type {
                        state.selected_file_type = Some(item.name.clone());
                    } else {
                        state.selected_file_type = None;
                    }
                }
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter))
                || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::L))
            {
                if let Some(item) = state.selected_node.as_ref().and_then(|p| {
                    rows.iter().find(|r| {
                        &r.path == p && (r.is_file_type == state.selected_file_type.is_some())
                    })
                }) {
                    if item.is_file_type {
                        state.preview_just_opened = true;
                        state.preview_file_type = Some((item.name.clone(), item.category));
                        state.preview_node = None;
                        state.preview_selected_file = None;
                    } else if item.is_dir {
                        state.navigate_to(item.path.clone());
                    } else {
                        state.preview_just_opened = true;
                        state.preview_node = Some(item.path.clone());
                        state.preview_file_type = None;
                        state.preview_selected_file = None;
                    }
                }
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::H))
                || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Backspace))
            {
                if state.can_go_back {
                    state.go_back();
                } else if let Some(parent) = state.current_path.parent() {
                    if parent.starts_with(&root.path) || *parent == root.path {
                        state.navigate_to(parent.to_path_buf());
                    }
                }
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::D)) {
                if let Some(item) = state
                    .selected_node
                    .as_ref()
                    .and_then(|p| rows.iter().find(|r| &r.path == p && !r.is_file_type))
                {
                    state.confirm_trash = Some((item.path.clone(), item.size, item.name.clone()));
                    state.trash_just_opened = true;
                }
            }
        }
    }

    let screen_rect = ui.ctx().screen_rect();
    let outer_bottom = ui.max_rect().bottom().min(screen_rect.bottom());

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail_w = ui.available_width();
            let pad = PAGE_GUTTER;
            let content_w = (avail_w - 2.0 * pad).max(320.0);

            ui.add_space(pad);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.vertical(|ui| {
                    ui.set_width(content_w);

                    // 1. Navigation Breadcrumb Sub-Header
                    render_navigation_header(ui, content_w, current_node, state, &mut action);
                    ui.add_space(GAP);

                    // 2. Bento Hero Row: Sunburst Card + 4 KPI Cards
                    render_bento_hero(
                        ui,
                        content_w,
                        current_node,
                        &cat_sizes,
                        &file_types,
                        state,
                        &mut action,
                    );
                    ui.add_space(GAP);

                    // 3. Toolbar (Segmented Tabs, Search Field, List/Grid Toggle)
                    render_toolbar(ui, content_w, current_node, &file_types, state, &mut action);
                    ui.add_space(GAP);

                    // 4. Data Table / Grid (dynamically consumes available vertical space to sleek bottom margin in fullscreen)
                    let available_h = outer_bottom - ui.cursor().top() - pad;
                    let table_h = available_h.max(360.0);
                    render_table_card(
                        ui,
                        content_w,
                        table_h,
                        current_node,
                        &rows,
                        state,
                        &mut action,
                    );
                    ui.add_space(pad);
                });
                ui.add_space(pad);
            });
        });

    // Modal Overlays with blur backdrop
    let is_preview_open = state.preview_node.is_some() || state.preview_file_type.is_some();
    if state.preview_blur.update(ui.ctx(), is_preview_open) {
        if let Some(preview_path) = state.preview_node.clone() {
            render_quick_preview_modal(
                ui,
                root,
                current_node,
                Some(&preview_path),
                None,
                state,
                &mut action,
            );
        } else if let Some((ref ext, cat)) = state.preview_file_type.clone() {
            render_quick_preview_modal(
                ui,
                root,
                current_node,
                None,
                Some((ext, cat)),
                state,
                &mut action,
            );
        }
    }

    let is_trash_confirm_open = state.confirm_trash.is_some();
    if state.trash_blur.update(ui.ctx(), is_trash_confirm_open) {
        if let Some((target_path, target_size, target_name)) = state.confirm_trash.clone() {
            render_trash_confirmation_modal(
                ui,
                &target_path,
                target_size,
                &target_name,
                state,
                &mut action,
            );
        }
    }

    if let Some((menu_path, menu_pos)) = state.context_menu.clone() {
        render_context_menu_popover(ui, root, &menu_path, menu_pos, state, &mut action);
    }

    action
}

// ── 1. Navigation Breadcrumb Sub-Header ─────────────────────────────────────

fn render_navigation_header(
    ui: &mut Ui,
    avail_w: f32,
    node: &FileNode,
    state: &mut OverviewViewState,
    action: &mut Option<OverviewAction>,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(avail_w, 36.0), Sense::hover());
    let p = ui.painter();

    // Back button
    let back_btn = Rect::from_min_size(rect.min, vec2(32.0, 34.0));
    let can_back = state.can_go_back();
    let back_resp = ui.interact(back_btn, Id::new("ov_back"), Sense::click());
    let back_col = if can_back {
        if back_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xD0, 0xD0, 0xD0)
        }
    } else {
        with_alpha(Color32::WHITE, 0.25)
    };
    p.rect_filled(
        back_btn,
        8.0,
        with_alpha(
            Color32::WHITE,
            if back_resp.hovered() && can_back {
                0.08
            } else {
                0.035
            },
        ),
    );
    p.rect_stroke(
        back_btn,
        8.0,
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.09)),
    );
    draw_arrow_left(p, back_btn.center(), back_col);
    if can_back && back_resp.clicked() {
        if let Some(prev) = state.go_back() {
            *action = Some(OverviewAction::NavigateToPath(ActiveTab::Overview, prev));
        }
    }

    // Forward button
    let fwd_btn = Rect::from_min_size(pos2(back_btn.right() + 6.0, rect.top()), vec2(32.0, 34.0));
    let can_fwd = state.can_go_forward();
    let fwd_resp = ui.interact(fwd_btn, Id::new("ov_fwd"), Sense::click());
    let fwd_col = if can_fwd {
        if fwd_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xD0, 0xD0, 0xD0)
        }
    } else {
        with_alpha(Color32::WHITE, 0.25)
    };
    p.rect_filled(
        fwd_btn,
        8.0,
        with_alpha(
            Color32::WHITE,
            if fwd_resp.hovered() && can_fwd {
                0.08
            } else {
                0.035
            },
        ),
    );
    p.rect_stroke(
        fwd_btn,
        8.0,
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.09)),
    );
    draw_arrow_right(p, fwd_btn.center(), fwd_col);
    if can_fwd && fwd_resp.clicked() {
        if let Some(next) = state.go_forward() {
            *action = Some(OverviewAction::NavigateToPath(ActiveTab::Overview, next));
        }
    }

    // Right-aligned action buttons: [Open in File Manager] and [Treemap] and [Rescan]
    let fm_w = 168.0;
    let treemap_w = 98.0;
    let rescan_w = 88.0;

    let fm_btn_rect = Rect::from_min_size(pos2(rect.right() - fm_w, rect.top()), vec2(fm_w, 34.0));
    let treemap_btn_rect = Rect::from_min_size(
        pos2(fm_btn_rect.left() - GAP - treemap_w, rect.top()),
        vec2(treemap_w, 34.0),
    );
    let rescan_btn_rect = Rect::from_min_size(
        pos2(treemap_btn_rect.left() - GAP - rescan_w, rect.top()),
        vec2(rescan_w, 34.0),
    );

    // Open in File Manager (Solid Orange button)
    let fm_resp = ui.interact(fm_btn_rect, Id::new("ov_fm"), Sense::click());
    solid_orange_button(
        p,
        fm_btn_rect,
        10.0,
        if fm_resp.hovered() { 1.0 } else { 0.0 },
    );
    button_label(
        p,
        "fm_label",
        fm_btn_rect,
        "Open in Files",
        Color32::WHITE,
        true,
    );
    if fm_resp.clicked() {
        *action = Some(OverviewAction::OpenInFileManager(node.path.clone()));
    }

    // Treemap (Glass Pill)
    let tm_resp = ui.interact(treemap_btn_rect, Id::new("ov_tm"), Sense::click());
    p.rect_filled(
        treemap_btn_rect,
        10.0,
        with_alpha(Color32::WHITE, if tm_resp.hovered() { 0.08 } else { 0.035 }),
    );
    p.rect_stroke(
        treemap_btn_rect,
        10.0,
        Stroke::new(
            1.0,
            with_alpha(Color32::WHITE, if tm_resp.hovered() { 0.16 } else { 0.09 }),
        ),
    );
    button_label(
        p,
        "tm_label",
        treemap_btn_rect,
        "Treemap",
        if tm_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xD0, 0xD0, 0xD0)
        },
        false,
    );
    if tm_resp.clicked() {
        *action = Some(OverviewAction::NavigateToPath(
            ActiveTab::Treemap,
            node.path.clone(),
        ));
    }

    // Rescan (Glass Pill)
    let sc_resp = ui.interact(rescan_btn_rect, Id::new("ov_rescan"), Sense::click());
    p.rect_filled(
        rescan_btn_rect,
        10.0,
        with_alpha(Color32::WHITE, if sc_resp.hovered() { 0.08 } else { 0.035 }),
    );
    p.rect_stroke(
        rescan_btn_rect,
        10.0,
        Stroke::new(
            1.0,
            with_alpha(Color32::WHITE, if sc_resp.hovered() { 0.16 } else { 0.09 }),
        ),
    );
    button_label(
        p,
        "sc_label",
        rescan_btn_rect,
        "↻ Rescan",
        if sc_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xD0, 0xD0, 0xD0)
        },
        false,
    );
    if sc_resp.clicked() {
        *action = Some(OverviewAction::Rescan(node.path.clone()));
    }

    // Breadcrumb path slot
    let breadcrumb_rect = Rect::from_min_max(
        pos2(fwd_btn.right() + 12.0, rect.top()),
        pos2(rescan_btn_rect.left() - 12.0, rect.bottom()),
    );
    let path_str = node.path.display().to_string();
    let bc_resp = ui.interact(breadcrumb_rect, Id::new("ov_bc"), Sense::click());
    p.rect_filled(
        breadcrumb_rect,
        8.0,
        with_alpha(Color32::WHITE, if bc_resp.hovered() { 0.06 } else { 0.02 }),
    );
    p.rect_stroke(
        breadcrumb_rect,
        8.0,
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.07)),
    );

    let txt_pad = 12.0;
    let label_rect = breadcrumb_rect.shrink2(vec2(txt_pad, 0.0));
    text_row_left(
        p,
        "bc_path",
        &path_str,
        MONO,
        if bc_resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xD0, 0xD0, 0xD0)
        },
        label_rect.left(),
        label_rect,
        Some(label_rect.width()),
    );

    if bc_resp.clicked() {
        *action = Some(OverviewAction::CopyPath(node.path.clone()));
    }
}

// ── 2. Bento Hero: Sunburst Card + 4 KPI Cards ──────────────────────────────

fn render_bento_hero(
    ui: &mut Ui,
    avail_w: f32,
    node: &FileNode,
    cat_sizes: &[u64; FileCategory::ALL.len()],
    file_types: &[ScopedFileTypeSummary],
    state: &mut OverviewViewState,
    action: &mut Option<OverviewAction>,
) {
    let kpi_h = kpi_height(); // 126.0
    let total_hero_h = kpi_h * 2.0 + GAP; // 126 + 14 + 126 = 266.0

    let is_wide = avail_w >= 1040.0;

    if is_wide {
        // Balanced 46 / 54 split
        let left_w = (avail_w * 0.44).clamp(380.0, 520.0);
        let right_w = avail_w - left_w - GAP;

        let (hero_rect, _) = ui.allocate_exact_size(vec2(avail_w, total_hero_h), Sense::hover());
        let left_rect = Rect::from_min_size(hero_rect.min, vec2(left_w, total_hero_h));
        let right_rect = Rect::from_min_size(
            pos2(left_rect.right() + GAP, hero_rect.top()),
            vec2(right_w, total_hero_h),
        );

        // Left: Sunburst Card
        render_sunburst_card(ui, left_rect, node, cat_sizes, file_types, state, action);

        // Right: 4 KPI Cards (2x2 grid)
        render_kpi_grid(ui, right_rect, node);
    } else {
        // Narrow: stack Sunburst card, then 2x2 KPI grid
        let sunburst_h = 280.0;
        let (sb_rect, _) = ui.allocate_exact_size(vec2(avail_w, sunburst_h), Sense::hover());
        render_sunburst_card(ui, sb_rect, node, cat_sizes, file_types, state, action);

        ui.add_space(GAP);

        let (kpi_grid_rect, _) =
            ui.allocate_exact_size(vec2(avail_w, total_hero_h), Sense::hover());
        render_kpi_grid(ui, kpi_grid_rect, node);
    }
}

fn render_sunburst_card(
    ui: &mut Ui,
    rect: Rect,
    node: &FileNode,
    cat_sizes: &[u64; FileCategory::ALL.len()],
    file_types: &[ScopedFileTypeSummary],
    state: &mut OverviewViewState,
    action: &mut Option<OverviewAction>,
) {
    let p = ui.painter();
    glass_card(p, rect, CARD_RADIUS, false, 0.0);
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new("fx_focus"), rect));
    let _g = audit::card("Sunburst", rect, CARD_PAD_Y);

    // Header
    let head_row = Rect::from_min_size(
        pos2(rect.left() + CARD_PAD_X, rect.top() + CARD_PAD_Y),
        vec2(rect.width() - 2.0 * CARD_PAD_X, 18.0),
    );
    text_row_left(
        p,
        "sb_eye",
        "STORAGE HIERARCHY",
        EYEBROW,
        Color32::from_rgb(0xA0, 0xA0, 0xA0),
        head_row.left(),
        head_row,
        None,
    );

    let title_row = Rect::from_min_size(
        pos2(head_row.left(), head_row.bottom() + 4.0),
        vec2(head_row.width(), 20.0),
    );
    text_row_left(
        p,
        "sb_title",
        "Sunburst Distribution",
        TITLE,
        Color32::WHITE,
        title_row.left(),
        title_row,
        None,
    );

    // Prepare Sunburst Items from categories & sub file types
    let total_bytes: u64 = cat_sizes.iter().sum::<u64>().max(node.size).max(1);
    let mut sunburst_items: Vec<SunburstItem> = Vec::new();

    for (cat_idx, &cat_sz) in cat_sizes.iter().enumerate() {
        if cat_sz == 0 {
            continue;
        }
        let cat = FileCategory::ALL[cat_idx];
        let children: Vec<(String, u64)> = file_types
            .iter()
            .filter(|s| s.category == cat && s.total_size > 0)
            .take(4)
            .map(|s| (s.extension.clone(), s.total_size))
            .collect();

        sunburst_items.push(SunburstItem {
            name: cat.display_name().to_string(),
            size: cat_sz,
            children,
        });
    }

    sunburst_items.sort_by(|a, b| b.size.cmp(&a.size));

    // Sunburst geometry
    let chart_avail_h = rect.bottom() - title_row.bottom() - 14.0;
    let chart_c = pos2(rect.center().x, title_row.bottom() + chart_avail_h * 0.5);

    let max_rad = (chart_avail_h * 0.5 - 6.0)
        .min(rect.width() * 0.5 - 20.0)
        .max(50.0);
    let w_outer = (max_rad * 0.22).clamp(16.0, 24.0);
    let r_outer = max_rad - w_outer * 0.5;
    let w_inner = (max_rad * 0.24).clamp(18.0, 26.0);
    let r_inner = r_outer - w_outer * 0.5 - 8.0 - w_inner * 0.5;

    // Hit testing
    let hover_hit = ui.input(|i| i.pointer.hover_pos()).and_then(|pos| {
        sunburst_hit(
            chart_c,
            r_inner,
            w_inner,
            r_outer,
            w_outer,
            &sunburst_items,
            0.04,
            pos,
        )
    });

    let lit_idx = if !sunburst_items.is_empty() {
        Some(0)
    } else {
        None
    };

    // Ring frame: faint halo discs + thin light rim shared across all ring charts
    crate::ui::fx::ring_frame(p, chart_c, max_rad, crate::ui::fx::RingTone::Normal);

    sunburst(
        p,
        chart_c,
        r_inner,
        w_inner,
        r_outer,
        w_outer,
        &sunburst_items,
        0.04,
        lit_idx,
        hover_hit,
    );

    // Center hole label
    let hole_r = (r_inner - w_inner * 0.5 - 2.0).max(24.0);
    p.circle_filled(chart_c, hole_r, Color32::from_rgb(0x13, 0x13, 0x13));
    ring_stroke(p, chart_c, hole_r, 1.0, with_alpha(Color32::WHITE, 0.08));

    let folder_name = if node.name.is_empty() {
        node.path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "/".to_string())
    } else {
        node.name.clone()
    };
    let display_name = if folder_name.len() > 14 {
        format!("{}…", &folder_name[..12])
    } else {
        folder_name
    };

    let center_box = Rect::from_center_size(chart_c, vec2(hole_r * 1.8, hole_r * 1.5));
    let name_row = Rect::from_center_size(
        pos2(chart_c.x, chart_c.y - 8.0),
        vec2(center_box.width(), 16.0),
    );
    text_centered(p, "sb_cname", &display_name, ITEM, Color32::WHITE, name_row);

    let size_row = Rect::from_center_size(
        pos2(chart_c.x, chart_c.y + 10.0),
        vec2(center_box.width(), 14.0),
    );
    text_centered(p, "sb_csize", &fmt_size(total_bytes), MONO, PEACH, size_row);

    // Hover tooltip
    if let Some((parent_i, child_i)) = hover_hit {
        if let Some(item) = sunburst_items.get(parent_i) {
            let (label, size) = if let Some(ci) = child_i {
                if let Some(ch) = item.children.get(ci) {
                    (format!("{}: {}", item.name, ch.0), ch.1)
                } else {
                    (item.name.clone(), item.size)
                }
            } else {
                (item.name.clone(), item.size)
            };
            let pct = (size as f64 / total_bytes as f64 * 100.0).clamp(0.0, 100.0);

            egui::containers::show_tooltip_at_pointer(
                ui.ctx(),
                ui.layer_id(),
                Id::new("sb_tooltip"),
                |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(0x18, 0x18, 0x18))
                        .stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12)))
                        .rounding(8.0)
                        .inner_margin(Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(&label)
                                        .font(FontId::proportional(13.0))
                                        .color(Color32::WHITE),
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} · {:.1}%",
                                        fmt_size(size),
                                        pct
                                    ))
                                    .font(FontId::monospace(12.0))
                                    .color(PEACH),
                                );
                            });
                        });
                },
            );

            // Click segment to filter
            if ui.input(|i| i.pointer.primary_clicked()) {
                if let Some(cat) = FileCategory::ALL
                    .iter()
                    .find(|c| c.display_name() == item.name)
                {
                    state.category_filter = if state.category_filter == Some(*cat) {
                        None
                    } else {
                        Some(*cat)
                    };
                }
            }
        }
    }
}

// ── 2b. 4 Equal KPI Cards Grid ─────────────────────────────────────────────

fn render_kpi_grid(ui: &mut Ui, rect: Rect, node: &FileNode) {
    let p = ui.painter();
    let col_w = (rect.width() - GAP) * 0.5;
    let card_h = kpi_height(); // 126.0

    // Row 1
    let r1_c1 = Rect::from_min_size(rect.min, vec2(col_w, card_h));
    let r1_c2 = Rect::from_min_size(pos2(r1_c1.right() + GAP, rect.top()), vec2(col_w, card_h));

    // Row 2
    let r2_c1 = Rect::from_min_size(pos2(rect.left(), r1_c1.bottom() + GAP), vec2(col_w, card_h));
    let r2_c2 = Rect::from_min_size(
        pos2(r2_c1.right() + GAP, r1_c1.bottom() + GAP),
        vec2(col_w, card_h),
    );

    // 1. Logical Usage (st_size)
    kpi_card(
        p,
        r1_c1,
        "LOGICAL USAGE",
        &fmt_size(node.size),
        Color32::WHITE,
        "st_size",
        |p, tile| draw_kpi_file_icon(p, tile, ORANGE),
    );

    // 2. Disk Footprint (st_blocks)
    let disk_bytes = node.allocated_size;
    kpi_card(
        p,
        r1_c2,
        "DISK FOOTPRINT",
        &fmt_size(disk_bytes),
        Color32::WHITE,
        "st_blocks",
        |p, tile| draw_kpi_disk_icon(p, tile, ramp(1)),
    );

    // 3. Indexed Objects (file + folder counts)
    let total_items = node.file_count + node.dir_count;
    kpi_card(
        p,
        r2_c1,
        "INDEXED OBJECTS",
        &format!("{} items", format_item_number(total_items)),
        Color32::WHITE,
        "files + folders",
        |p, tile| draw_kpi_items_icon(p, tile, ramp(2)),
    );

    // 4. Mount & Boundaries (-xdev)
    kpi_card(
        p,
        r2_c2,
        "MOUNT & BOUNDARIES",
        "ext4 / xfs",
        Color32::WHITE,
        "-xdev enforced",
        |p, tile| draw_kpi_shield_icon(p, tile, ramp(3)),
    );
}

// ── 3. Toolbar Controls ─────────────────────────────────────────────────────

fn render_toolbar(
    ui: &mut Ui,
    avail_w: f32,
    current_node: &FileNode,
    file_types: &[ScopedFileTypeSummary],
    state: &mut OverviewViewState,
    action: &mut Option<OverviewAction>,
) {
    let bar_h = 34.0;
    let (rect, _) = ui.allocate_exact_size(vec2(avail_w, bar_h), Sense::hover());
    let p = ui.painter();

    // Segmented Tabs on Left: All Items (n) · Folders · Files · File Types
    let tab_labels = [
        format!("All Items ({})", current_node.children.len()),
        "Folders".to_string(),
        "Files".to_string(),
        format!("File Types ({})", file_types.len()),
    ];

    let mut tab_x = rect.left();
    for (i, label) in tab_labels.iter().enumerate() {
        let is_active = match (i, state.active_list_tab) {
            (0, OverviewListTab::AllItems) => true,
            (1, OverviewListTab::Folders) => true,
            (2, OverviewListTab::Files) => true,
            (3, OverviewListTab::FileTypes) => true,
            _ => false,
        };

        let gal = layout(
            p,
            label,
            BUTTON,
            if is_active {
                Color32::WHITE
            } else {
                Color32::from_rgb(0xD0, 0xD0, 0xD0)
            },
            None,
        );
        let tab_w = gal.size().x + 24.0;
        let tab_rect = Rect::from_min_size(pos2(tab_x, rect.top()), vec2(tab_w, bar_h));
        let tab_resp = ui.interact(tab_rect, Id::new(format!("ov_tab_{i}")), Sense::click());

        if is_active {
            p.rect_filled(tab_rect, 10.0, with_alpha(ORANGE, 0.16));
            p.rect_stroke(tab_rect, 10.0, Stroke::new(1.0, with_alpha(ORANGE, 0.6)));
        } else {
            p.rect_filled(
                tab_rect,
                10.0,
                with_alpha(
                    Color32::WHITE,
                    if tab_resp.hovered() { 0.08 } else { 0.035 },
                ),
            );
            p.rect_stroke(
                tab_rect,
                10.0,
                Stroke::new(1.0, with_alpha(Color32::WHITE, 0.08)),
            );
        }
        text_centered(
            p,
            &format!("tab_txt_{i}"),
            label,
            BUTTON,
            if is_active {
                Color32::WHITE
            } else {
                Color32::from_rgb(0xD0, 0xD0, 0xD0)
            },
            tab_rect,
        );

        if tab_resp.clicked() {
            state.active_list_tab = match i {
                0 => OverviewListTab::AllItems,
                1 => OverviewListTab::Folders,
                2 => OverviewListTab::Files,
                _ => OverviewListTab::FileTypes,
            };
        }

        tab_x += tab_w + 8.0;
    }

    // Right side: List / Grid toggle
    let toggle_w = 68.0;
    let toggle_rect = Rect::from_min_size(
        pos2(rect.right() - toggle_w, rect.top()),
        vec2(toggle_w, bar_h),
    );
    p.rect_filled(toggle_rect, 10.0, with_alpha(Color32::WHITE, 0.035));
    p.rect_stroke(
        toggle_rect,
        10.0,
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.09)),
    );

    let list_btn_rect = Rect::from_min_size(toggle_rect.min, vec2(toggle_w * 0.5, bar_h));
    let grid_btn_rect = Rect::from_min_size(
        pos2(list_btn_rect.right(), toggle_rect.top()),
        vec2(toggle_w * 0.5, bar_h),
    );

    let list_resp = ui
        .interact(list_btn_rect, Id::new("toggle_list"), Sense::click())
        .on_hover_text("List view");
    let grid_resp = ui
        .interact(grid_btn_rect, Id::new("toggle_grid"), Sense::click())
        .on_hover_text("Grid view");

    if state.mode == OverviewMode::List {
        p.rect_filled(list_btn_rect, 9.0, with_alpha(ORANGE, 0.20));
    } else if list_resp.hovered() {
        p.rect_filled(list_btn_rect, 9.0, with_alpha(Color32::WHITE, 0.08));
    }
    if state.mode == OverviewMode::Grid {
        p.rect_filled(grid_btn_rect, 9.0, with_alpha(ORANGE, 0.20));
    } else if grid_resp.hovered() {
        p.rect_filled(grid_btn_rect, 9.0, with_alpha(Color32::WHITE, 0.08));
    }

    draw_list_glyph(
        p,
        list_btn_rect.center(),
        if state.mode == OverviewMode::List {
            ORANGE
        } else {
            Color32::from_rgb(0xA0, 0xA0, 0xA0)
        },
    );
    draw_grid_glyph(
        p,
        grid_btn_rect.center(),
        if state.mode == OverviewMode::Grid {
            ORANGE
        } else {
            Color32::from_rgb(0xA0, 0xA0, 0xA0)
        },
    );

    if list_resp.clicked() {
        state.mode = OverviewMode::List;
        *action = Some(OverviewAction::SetViewMode(OverviewMode::List));
    }
    if grid_resp.clicked() {
        state.mode = OverviewMode::Grid;
        *action = Some(OverviewAction::SetViewMode(OverviewMode::Grid));
    }

    // Search input field (middle remaining space)
    let search_w = (toggle_rect.left() - tab_x - 16.0).clamp(140.0, 320.0);
    let search_rect = Rect::from_min_size(
        pos2(toggle_rect.left() - search_w - 12.0, rect.top()),
        vec2(search_w, bar_h),
    );

    ui.allocate_ui_at_rect(search_rect, |ui| {
        egui::Frame::none()
            .fill(with_alpha(Color32::WHITE, 0.035))
            .stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 0.09)))
            .rounding(10.0)
            .inner_margin(Margin::symmetric(10.0, 6.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("🔍")
                            .font(FontId::proportional(11.0))
                            .color(Color32::from_rgb(0x80, 0x80, 0x80)),
                    );
                    let text_edit = egui::TextEdit::singleline(&mut state.search_filter)
                        .hint_text(
                            egui::RichText::new("Search files…")
                                .font(FontId::proportional(12.0))
                                .color(Color32::from_rgb(0x70, 0x70, 0x70)),
                        )
                        .text_color(Color32::WHITE)
                        .frame(false);
                    let edit_resp = ui.add(text_edit);
                    if state.focus_search {
                        edit_resp.request_focus();
                        state.focus_search = false;
                    }
                });
            });
    });
}

// ── 4. Table Card & Rows ───────────────────────────────────────────────────

fn render_table_card(
    ui: &mut Ui,
    avail_w: f32,
    table_h: f32,
    current_node: &FileNode,
    rows: &[TableRowItem],
    state: &mut OverviewViewState,
    action: &mut Option<OverviewAction>,
) {
    let (container_rect, _) = ui.allocate_exact_size(vec2(avail_w, table_h), Sense::hover());
    let p = ui.painter();
    glass_card(p, container_rect, CARD_RADIUS, false, 0.0);
    let _g = audit::card("OverviewTable", container_rect, CARD_PAD_Y);

    let tw = state.table_col_widths;
    // Columns specification per DESIGN.md §7 (interactive resizable widths)
    let cols = [
        Col::Flex(1.0),    // Name + caption
        Col::Fixed(tw[0]), // Size
        Col::Fixed(tw[1]), // Relative size (change-bar + %)
        Col::Fixed(tw[2]), // Items
        Col::Fixed(tw[3]), // Modified
        Col::Fixed(tw[4]), // Category pill
        Col::Fixed(tw[5]), // Actions
    ];

    let total_size = current_node.size.max(1);

    if state.mode == OverviewMode::Grid {
        render_grid_mode_content(ui, container_rect, rows, total_size, state);
    } else {
        render_list_mode_content(ui, container_rect, rows, &cols, total_size, state);
    }
}

fn render_empty_rows_state(ui: &mut Ui, body_rect: Rect) {
    ui.vertical_centered(|ui| {
        ui.add_space((body_rect.height() * 0.28).max(24.0));
        let p = ui.painter().clone();
        let center = pos2(body_rect.center().x, ui.cursor().top() + 20.0);
        let tile_r = Rect::from_center_size(center, Vec2::splat(40.0));
        p.rect_filled(tile_r, 10.0, with_alpha(Color32::WHITE, 0.04));
        p.rect_stroke(
            tile_r,
            10.0,
            Stroke::new(1.0, with_alpha(Color32::WHITE, 0.08)),
        );
        draw_file_icon(&p, tile_r, Color32::from_rgb(0x80, 0x80, 0x80));
        ui.add_space(52.0);
        let title_r = Rect::from_center_size(
            pos2(body_rect.center().x, ui.cursor().top()),
            vec2(300.0, 20.0),
        );
        text_centered(
            &p,
            "empty_title",
            "No items found",
            ITEM,
            Color32::WHITE,
            title_r,
        );
        ui.add_space(18.0);
        let sub_r = Rect::from_center_size(
            pos2(body_rect.center().x, ui.cursor().top()),
            vec2(400.0, 16.0),
        );
        text_centered(
            &p,
            "empty_sub",
            "No files or folders match the current search or category filter",
            CAPTION,
            Color32::from_rgb(0x90, 0x90, 0x90),
            sub_r,
        );
    });
}

fn render_grid_mode_content(
    ui: &mut Ui,
    container_rect: Rect,
    rows: &[TableRowItem],
    total_size: u64,
    state: &mut OverviewViewState,
) {
    let p = ui.painter();

    // Sub-Header Bar (32px high): Item count on left, Quick sort pills on right
    let subbar_rect = Rect::from_min_size(
        pos2(container_rect.left(), container_rect.top() + 6.0),
        vec2(container_rect.width(), 32.0),
    );
    p.rect_filled(subbar_rect, 0.0, with_alpha(Color32::WHITE, 0.025));
    p.line_segment(
        [
            pos2(subbar_rect.left(), subbar_rect.bottom()),
            pos2(subbar_rect.right(), subbar_rect.bottom()),
        ],
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.08)),
    );

    let count_str = format!("{} items", rows.len());
    let count_r = Rect::from_min_size(
        pos2(subbar_rect.left() + CARD_PAD_X, subbar_rect.top() + 8.0),
        vec2(150.0, 16.0),
    );
    text_row_left(
        p,
        "g_sub_cnt",
        &count_str,
        CAPTION,
        Color32::from_rgb(0xA0, 0xA0, 0xA0),
        subbar_rect.left() + CARD_PAD_X,
        count_r,
        None,
    );

    // Sort options on the right: "Sort:" [Type] [Items] [Size] [Name]
    let mut sort_x = subbar_rect.right() - CARD_PAD_X;
    let sort_targets = [
        ("Type", SortColumn::Type),
        ("Items", SortColumn::ItemCount),
        ("Size", SortColumn::Size),
        ("Name", SortColumn::Name),
    ];

    for (label, col_target) in sort_targets {
        let is_active = state.sort_column == col_target;
        let display_txt = if is_active {
            format!(
                "{} {}",
                label,
                if state.sort_order == SortOrder::Descending {
                    "▼"
                } else {
                    "▲"
                }
            )
        } else {
            label.to_string()
        };
        let gal = layout(
            p,
            &display_txt,
            EYEBROW,
            if is_active {
                ORANGE
            } else {
                Color32::from_rgb(0xA0, 0xA0, 0xA0)
            },
            None,
        );
        let pill_w = gal.size().x + 16.0;
        sort_x -= pill_w;
        let chip_r = Rect::from_min_size(pos2(sort_x, subbar_rect.top() + 5.0), vec2(pill_w, 22.0));
        let chip_resp = ui.interact(chip_r, Id::new(format!("g_sort_{label}")), Sense::click());

        if is_active {
            p.rect_filled(chip_r, 6.0, with_alpha(ORANGE, 0.16));
            p.rect_stroke(chip_r, 6.0, Stroke::new(1.0, with_alpha(ORANGE, 0.50)));
        } else if chip_resp.hovered() {
            p.rect_filled(chip_r, 6.0, with_alpha(Color32::WHITE, 0.08));
            p.rect_stroke(
                chip_r,
                6.0,
                Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12)),
            );
        }

        text_centered(
            p,
            "g_sort_lbl",
            &display_txt,
            EYEBROW,
            if is_active {
                ORANGE
            } else if chip_resp.hovered() {
                Color32::WHITE
            } else {
                Color32::from_rgb(0xA0, 0xA0, 0xA0)
            },
            chip_r,
        );

        if chip_resp.clicked() {
            if state.sort_column == col_target {
                state.sort_order = if state.sort_order == SortOrder::Descending {
                    SortOrder::Ascending
                } else {
                    SortOrder::Descending
                };
            } else {
                state.sort_column = col_target;
                state.sort_order = SortOrder::Descending;
            }
        }

        sort_x -= 8.0;
    }

    let lbl_r = Rect::from_min_size(
        pos2(sort_x - 38.0, subbar_rect.top() + 8.0),
        vec2(36.0, 16.0),
    );
    text_row_left(
        p,
        "g_sort_txt",
        "Sort:",
        EYEBROW,
        Color32::from_rgb(0x70, 0x70, 0x70),
        sort_x - 38.0,
        lbl_r,
        None,
    );

    // Body rect below subbar
    let body_rect = Rect::from_min_max(
        pos2(container_rect.left(), subbar_rect.bottom() + 1.0),
        pos2(container_rect.right(), container_rect.bottom() - 6.0),
    );

    ui.allocate_ui_at_rect(body_rect, |ui| {
        if rows.is_empty() {
            render_empty_rows_state(ui, body_rect);
            return;
        }

        let avail_w = (ui.available_width() - 2.0 * CARD_PAD_X).max(180.0);
        let card_min_w = 230.0_f32;
        let card_gap = 12.0_f32;
        let cols = (((avail_w + card_gap) / (card_min_w + card_gap)).floor() as usize).max(1);
        let card_w = ((avail_w - card_gap * (cols as f32 - 1.0)) / cols as f32).floor();
        let card_h = 126.0_f32;
        let row_stride = card_h + card_gap;
        let total_items = rows.len();
        let total_rows = (total_items + cols - 1) / cols;

        ui.add_space(8.0);
        egui::ScrollArea::vertical()
            .id_salt("ov_grid_scroll")
            .auto_shrink([false, false])
            .show_rows(ui, row_stride, total_rows, |ui, row_range| {
                for row_idx in row_range {
                    let (grid_row_rect, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), row_stride),
                        Sense::hover(),
                    );
                    let row_top = grid_row_rect.top();
                    let start_x = grid_row_rect.left() + CARD_PAD_X;
                    let start_idx = row_idx * cols;
                    let end_idx = (start_idx + cols).min(total_items);

                    for (col_idx, item_idx) in (start_idx..end_idx).enumerate() {
                        let card_x = start_x + col_idx as f32 * (card_w + card_gap);
                        let card_rect =
                            Rect::from_min_size(pos2(card_x, row_top), vec2(card_w, card_h));
                        let item = &rows[item_idx];

                        let is_selected = state.selected_node.as_ref() == Some(&item.path);
                        let (card_resp, halo_amount) = crate::ui::fx::card_interaction(
                            ui,
                            Id::new(format!("gcard_{item_idx}")),
                            card_rect,
                        );
                        let is_h = card_resp.hovered();

                        let p = ui.painter();

                        // Tile card glass surface
                        if is_selected {
                            p.rect_filled(card_rect, 10.0, with_alpha(ORANGE, 0.14));
                            p.rect_stroke(
                                card_rect,
                                10.0,
                                Stroke::new(1.0, with_alpha(ORANGE, 0.70)),
                            );
                        } else if is_h {
                            p.rect_filled(card_rect, 10.0, with_alpha(Color32::WHITE, 0.065));
                            p.rect_stroke(
                                card_rect,
                                10.0,
                                Stroke::new(1.0, with_alpha(Color32::WHITE, 0.16)),
                            );
                        } else {
                            p.rect_filled(card_rect, 10.0, with_alpha(Color32::WHITE, 0.035));
                            p.rect_stroke(
                                card_rect,
                                10.0,
                                Stroke::new(1.0, with_alpha(Color32::WHITE, 0.08)),
                            );
                        }
                        crate::ui::fx::card_hover_halo(p, card_rect, 10.0, halo_amount);

                        // Top bar inside card: Icon tile + Category Badge on left, Eye + 3-dots on right
                        let icon_tile = Rect::from_min_size(
                            pos2(card_rect.left() + 10.0, card_rect.top() + 9.0),
                            vec2(26.0, 26.0),
                        );
                        p.rect_filled(icon_tile, 6.0, with_alpha(Color32::WHITE, 0.05));
                        p.rect_stroke(
                            icon_tile,
                            6.0,
                            Stroke::new(1.0, with_alpha(Color32::WHITE, 0.08)),
                        );

                        if item.is_dir {
                            draw_folder_icon(p, icon_tile, PEACH);
                        } else {
                            draw_file_icon(p, icon_tile, Color32::from_rgb(0xD0, 0xD0, 0xD0));
                        }

                        // Category pill
                        let cat_name = item.category.display_name();
                        let (bg_accent, text_col) = category_badge_style(item.category);
                        let gal = layout(p, cat_name, PILL, text_col, None);
                        let pill_w = (gal.size().x + 14.0).clamp(46.0, 80.0);
                        let pill_r = Rect::from_min_size(
                            pos2(icon_tile.right() + 6.0, card_rect.top() + 12.0),
                            vec2(pill_w, 20.0),
                        );
                        p.rect_filled(pill_r, 10.0, with_alpha(bg_accent, 0.18));
                        p.rect_stroke(pill_r, 10.0, Stroke::new(1.0, with_alpha(bg_accent, 0.42)));
                        text_centered(p, "g_cat", cat_name, PILL, text_col, pill_r);

                        // Actions: Eye and 3-dots
                        let eye_r = Rect::from_center_size(
                            pos2(card_rect.right() - 44.0, card_rect.top() + 22.0),
                            vec2(24.0, 24.0),
                        );
                        let eye_resp =
                            ui.interact(eye_r, Id::new(format!("geye_{item_idx}")), Sense::click());
                        let eye_h = eye_resp.hovered();
                        if eye_h {
                            p.rect_filled(eye_r, 5.0, with_alpha(Color32::WHITE, 0.10));
                        }
                        draw_eye_icon(
                            p,
                            eye_r.center(),
                            if eye_h {
                                ORANGE
                            } else {
                                Color32::from_rgb(0xB0, 0xB0, 0xB0)
                            },
                        );
                        if eye_resp.clicked() {
                            state.preview_just_opened = true;
                            if item.is_file_type {
                                state.preview_file_type = Some((item.name.clone(), item.category));
                                state.preview_node = None;
                                state.preview_selected_file = None;
                            } else {
                                state.preview_node = Some(item.path.clone());
                                state.preview_file_type = None;
                                state.preview_selected_file = None;
                            }
                        }

                        let more_r = Rect::from_center_size(
                            pos2(card_rect.right() - 18.0, card_rect.top() + 22.0),
                            vec2(24.0, 24.0),
                        );
                        let more_resp = ui.interact(
                            more_r,
                            Id::new(format!("gmore_{item_idx}")),
                            Sense::click(),
                        );
                        let more_h = more_resp.hovered();
                        if more_h {
                            p.rect_filled(more_r, 5.0, with_alpha(Color32::WHITE, 0.10));
                        }
                        draw_more_dots_icon(
                            p,
                            more_r.center(),
                            if more_h {
                                Color32::WHITE
                            } else {
                                Color32::from_rgb(0xB0, 0xB0, 0xB0)
                            },
                        );
                        if more_resp.clicked() {
                            state.context_menu = Some((item.path.clone(), more_r.left_bottom()));
                            state.context_menu_just_opened = true;
                        }

                        // Name & Subtitle
                        let text_w = card_w - 20.0;
                        let name_r = Rect::from_min_size(
                            pos2(card_rect.left() + 10.0, card_rect.top() + 41.0),
                            vec2(text_w, 18.0),
                        );
                        text_row_left(
                            p,
                            "g_name",
                            &item.name,
                            ITEM,
                            Color32::WHITE,
                            card_rect.left() + 10.0,
                            name_r,
                            Some(text_w),
                        );

                        let cap_text = if item.is_dir {
                            format!("{} items", item.items_count)
                        } else {
                            item.path
                                .extension()
                                .map(|e| format!(".{} file", e.to_string_lossy()))
                                .unwrap_or_else(|| "file".to_string())
                        };
                        let cap_r = Rect::from_min_size(
                            pos2(card_rect.left() + 10.0, card_rect.top() + 60.0),
                            vec2(text_w, 15.0),
                        );
                        text_row_left(
                            p,
                            "g_cap",
                            &cap_text,
                            CAPTION,
                            Color32::from_rgb(0x9A, 0x9A, 0x9A),
                            card_rect.left() + 10.0,
                            cap_r,
                            Some(text_w),
                        );

                        // Mini relative size progress bar
                        let track_w = card_w - 20.0;
                        let track = Rect::from_min_size(
                            pos2(card_rect.left() + 10.0, card_rect.top() + 82.0),
                            vec2(track_w, 3.0),
                        );
                        let fill_fraction = (item.size as f32 / total_size as f32).clamp(0.01, 1.0);
                        let fill_w = (track_w * fill_fraction).max(2.0);
                        let fill = Rect::from_min_size(track.min, vec2(fill_w, 3.0));
                        p.rect_filled(track, 1.5, with_alpha(Color32::WHITE, 0.08));
                        p.rect_filled(fill, 1.5, with_alpha(ORANGE, 0.75));

                        // Bottom row: Size + Percentage
                        let bot_y = card_rect.top() + 92.0;
                        let size_str = fmt_size(item.size);
                        let size_r = Rect::from_min_size(
                            pos2(card_rect.left() + 10.0, bot_y),
                            vec2(100.0, 16.0),
                        );
                        text_row_left(
                            p,
                            "g_sz",
                            &size_str,
                            MONO,
                            Color32::WHITE,
                            card_rect.left() + 10.0,
                            size_r,
                            None,
                        );

                        let pct_str =
                            format!("{:.1}%", (item.size as f32 / total_size as f32) * 100.0);
                        let pct_r = Rect::from_min_size(
                            pos2(card_rect.right() - 70.0, bot_y),
                            vec2(60.0, 16.0),
                        );
                        text_row_right(
                            p,
                            "g_pct",
                            &pct_str,
                            CAPTION,
                            Color32::from_rgb(0x9A, 0x9A, 0x9A),
                            card_rect.right() - 10.0,
                            pct_r,
                        );

                        // Interactions
                        if !eye_h && !more_h {
                            if card_resp.clicked() {
                                state.selected_node = Some(item.path.clone());
                            }
                            if card_resp.double_clicked() {
                                if item.is_file_type {
                                    state.preview_just_opened = true;
                                    state.preview_file_type =
                                        Some((item.name.clone(), item.category));
                                    state.preview_node = None;
                                    state.preview_selected_file = None;
                                } else if item.is_dir {
                                    state.navigate_to(item.path.clone());
                                }
                            }
                            if card_resp.secondary_clicked() {
                                if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                                    state.context_menu = Some((item.path.clone(), pos));
                                    state.context_menu_just_opened = true;
                                }
                            }
                        }
                    }
                }
            });
    });
}

fn render_list_mode_content(
    ui: &mut Ui,
    container_rect: Rect,
    rows: &[TableRowItem],
    cols: &[Col],
    total_size: u64,
    state: &mut OverviewViewState,
) {
    let p = ui.painter();

    // Header (36px high)
    let header_rect = Rect::from_min_size(
        pos2(container_rect.left(), container_rect.top() + 6.0),
        vec2(container_rect.width(), 36.0),
    );
    p.rect_filled(header_rect, 0.0, with_alpha(Color32::WHITE, 0.035));
    p.line_segment(
        [
            pos2(header_rect.left(), header_rect.bottom()),
            pos2(header_rect.right(), header_rect.bottom()),
        ],
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.08)),
    );

    let head_cells = columns(header_rect, cols, GAP, CARD_PAD_X);
    let head_labels = [
        "Name",
        "Size",
        "Relative Size",
        "Items",
        "Modified",
        "Category",
        "Actions",
    ];

    for (ci, &label) in head_labels.iter().enumerate() {
        if ci >= head_cells.len() {
            break;
        }
        let cell = head_cells[ci];
        let sort_target = match ci {
            0 => Some(SortColumn::Name),
            1 => Some(SortColumn::Size),
            3 => Some(SortColumn::ItemCount),
            4 => Some(SortColumn::Modified),
            5 => Some(SortColumn::Type),
            _ => None,
        };

        let is_active_sort = sort_target == Some(state.sort_column);
        let resp = ui.interact(cell, Id::new(format!("th_{ci}")), Sense::click());

        let label_text = if is_active_sort {
            format!(
                "{} {}",
                label,
                if state.sort_order == SortOrder::Descending {
                    "▼"
                } else {
                    "▲"
                }
            )
        } else {
            label.to_string()
        };

        let col_text = if is_active_sort {
            ORANGE
        } else if resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0xA0, 0xA0, 0xA0)
        };
        if ci == 1 || ci == 3 {
            text_row_right(p, "th", &label_text, EYEBROW, col_text, cell.right(), cell);
        } else if ci == 6 {
            text_centered(p, "th", &label_text, EYEBROW, col_text, cell);
        } else {
            text_row_left(
                p,
                "th",
                &label_text,
                EYEBROW,
                col_text,
                cell.left(),
                cell,
                Some(cell.width()),
            );
        }

        if let Some(target) = sort_target {
            if resp.clicked() {
                if state.sort_column == target {
                    state.sort_order = if state.sort_order == SortOrder::Descending {
                        SortOrder::Ascending
                    } else {
                        SortOrder::Descending
                    };
                } else {
                    state.sort_column = target;
                    state.sort_order = SortOrder::Descending;
                }
            }
        }
    }

    // Interactive draggable column dividers (Windows Explorer style)
    for ci in 0..(head_cells.len().saturating_sub(1)) {
        let div_x = (head_cells[ci].right() + head_cells[ci + 1].left()) * 0.5;
        let div_rect = Rect::from_center_size(
            pos2(div_x, header_rect.center().y),
            vec2(8.0, header_rect.height()),
        );
        let div_resp = ui
            .interact(div_rect, Id::new(format!("th_sep_{ci}")), Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeColumn)
            .on_hover_text("Drag to resize column");
        if div_resp.dragged() {
            let delta = div_resp.drag_delta().x;
            if ci == 0 {
                // Dragging right boundary of Name column: adjust Size column inversely
                state.table_col_widths[0] = (state.table_col_widths[0] - delta).clamp(60.0, 260.0);
            } else if ci <= 5 {
                // Dragging right boundary of column ci: adjust its width directly
                state.table_col_widths[ci - 1] =
                    (state.table_col_widths[ci - 1] + delta).clamp(50.0, 300.0);
            }
        }
        let hot = div_resp.hovered() || div_resp.dragged();
        if hot {
            p.line_segment(
                [
                    pos2(div_x, header_rect.top() + 6.0),
                    pos2(div_x, header_rect.bottom() - 6.0),
                ],
                Stroke::new(2.0, ORANGE),
            );
        }
    }

    // Scrollable Rows Body
    let body_rect = Rect::from_min_max(
        pos2(container_rect.left(), header_rect.bottom() + 1.0),
        pos2(container_rect.right(), container_rect.bottom() - 6.0),
    );

    ui.allocate_ui_at_rect(body_rect, |ui| {
        if rows.is_empty() {
            render_empty_rows_state(ui, body_rect);
            return;
        }

        egui::ScrollArea::vertical()
            .id_salt("ov_table_scroll")
            .auto_shrink([false, false])
            .show_rows(ui, 58.0, rows.len(), |ui, row_range| {
                for i in row_range {
                    let item = &rows[i];
                    let (row_rect, row_resp) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
                    let p = ui.painter();

                    let is_selected = state.selected_node.as_ref() == Some(&item.path);
                    let is_h = row_resp.hovered();

                    flat_row(p, row_rect, false, if is_h { 1.0 } else { 0.0 });
                    if is_selected {
                        p.rect_filled(row_rect, 0.0, with_alpha(ORANGE, 0.12));
                    }

                    let row_cells = columns(row_rect, cols, GAP, CARD_PAD_X);

                    // Col 0: Name (Icon tile 32px + Name semibold 14 + items caption 12)
                    if let Some(&name_cell) = row_cells.get(0) {
                        let tile_r = Rect::from_center_size(
                            pos2(name_cell.left() + 16.0, name_cell.center().y),
                            Vec2::splat(32.0),
                        );
                        p.rect_filled(tile_r, 8.0, with_alpha(Color32::WHITE, 0.05));
                        p.rect_stroke(
                            tile_r,
                            8.0,
                            Stroke::new(1.0, with_alpha(Color32::WHITE, 0.08)),
                        );

                        if item.is_dir {
                            draw_folder_icon(p, tile_r, PEACH);
                        } else {
                            draw_file_icon(p, tile_r, Color32::from_rgb(0xD0, 0xD0, 0xD0));
                        }

                        let text_x = tile_r.right() + 10.0;
                        let text_w = (name_cell.right() - text_x).max(10.0);
                        let name_r = Rect::from_min_size(
                            pos2(text_x, row_rect.top() + 10.0),
                            vec2(text_w, 18.0),
                        );
                        let caption_r = Rect::from_min_size(
                            pos2(text_x, name_r.bottom() + 2.0),
                            vec2(text_w, 16.0),
                        );

                        text_row_left(
                            p,
                            "row_name",
                            &item.name,
                            ITEM,
                            Color32::WHITE,
                            text_x,
                            name_r,
                            Some(text_w),
                        );
                        let cap_text = if item.is_dir {
                            format!("{} items", item.items_count)
                        } else {
                            item.path.display().to_string()
                        };
                        text_row_left(
                            p,
                            "row_cap",
                            &cap_text,
                            CAPTION,
                            Color32::from_rgb(0x9A, 0x9A, 0x9A),
                            text_x,
                            caption_r,
                            Some(text_w),
                        );
                    }

                    // Col 1: Size (mono 13 right-aligned)
                    if let Some(&size_cell) = row_cells.get(1) {
                        let s_str = fmt_size(item.size);
                        text_row_right(
                            p,
                            "row_size",
                            &s_str,
                            MONO,
                            Color32::WHITE,
                            size_cell.right(),
                            size_cell,
                        );
                    }

                    // Col 2: Relative size (change-bar + %)
                    if let Some(&rel_cell) = row_cells.get(2) {
                        let frac = (item.size as f32 / total_size as f32).clamp(0.005, 1.0);
                        let bar_w = 64.0;
                        let bar_r = Rect::from_center_size(
                            pos2(rel_cell.left() + bar_w * 0.5, rel_cell.center().y),
                            vec2(bar_w, 6.0),
                        );
                        change_bar(p, bar_r, frac, ORANGE);

                        let pct_text = format!("{:.1}%", frac * 100.0);
                        let pct_x = bar_r.right() + 8.0;
                        let pct_r = Rect::from_min_size(
                            pos2(pct_x, rel_cell.top()),
                            vec2(rel_cell.right() - pct_x, rel_cell.height()),
                        );
                        text_row_left(
                            p,
                            "row_pct",
                            &pct_text,
                            MONO,
                            Color32::from_rgb(0xA0, 0xA0, 0xA0),
                            pct_x,
                            pct_r,
                            None,
                        );
                    }

                    // Col 3: Items (mono 12 right-aligned)
                    if let Some(&items_cell) = row_cells.get(3) {
                        let i_str = format!("{}", item.items_count);
                        text_row_right(
                            p,
                            "row_items",
                            &i_str,
                            MONO,
                            Color32::from_rgb(0xA0, 0xA0, 0xA0),
                            items_cell.right(),
                            items_cell,
                        );
                    }

                    // Col 4: Modified (regular 12 muted)
                    if let Some(&mod_cell) = row_cells.get(4) {
                        let mod_str = format_modified_time(item.modified);
                        text_row_left(
                            p,
                            "row_mod",
                            &mod_str,
                            CAPTION,
                            Color32::from_rgb(0xA0, 0xA0, 0xA0),
                            mod_cell.left(),
                            mod_cell,
                            Some(mod_cell.width()),
                        );
                    }

                    // Col 5: Category pill
                    if let Some(&cat_cell) = row_cells.get(5) {
                        let cat_name = item.category.display_name();
                        let (bg_accent, text_col) = category_badge_style(item.category);
                        let pill_w = (cat_cell.width() - 8.0).clamp(60.0, 96.0);
                        let pill_r = Rect::from_center_size(cat_cell.center(), vec2(pill_w, 22.0));
                        p.rect_filled(pill_r, 11.0, with_alpha(bg_accent, 0.18));
                        p.rect_stroke(pill_r, 11.0, Stroke::new(1.0, with_alpha(bg_accent, 0.42)));
                        text_centered(p, "row_cat", cat_name, PILL, text_col, pill_r);
                    }

                    // Col 6: Actions (Quick preview eye button + more dots)
                    let mut eye_hovered = false;
                    let mut more_hovered = false;
                    if let Some(&act_cell) = row_cells.get(6) {
                        let eye_r = Rect::from_center_size(
                            pos2(act_cell.left() + 20.0, act_cell.center().y),
                            vec2(28.0, 28.0),
                        );
                        let eye_resp =
                            ui.interact(eye_r, Id::new(format!("eye_{i}")), Sense::click());
                        eye_hovered = eye_resp.hovered();
                        p.rect_filled(
                            eye_r,
                            6.0,
                            with_alpha(Color32::WHITE, if eye_hovered { 0.08 } else { 0.0 }),
                        );
                        draw_eye_icon(
                            p,
                            eye_r.center(),
                            if eye_hovered {
                                ORANGE
                            } else {
                                Color32::from_rgb(0xD0, 0xD0, 0xD0)
                            },
                        );
                        if eye_resp.clicked() {
                            state.preview_just_opened = true;
                            if item.is_file_type {
                                state.preview_file_type = Some((item.name.clone(), item.category));
                                state.preview_node = None;
                                state.preview_selected_file = None;
                            } else {
                                state.preview_node = Some(item.path.clone());
                                state.preview_file_type = None;
                                state.preview_selected_file = None;
                            }
                        }

                        let more_r = Rect::from_center_size(
                            pos2(act_cell.left() + 56.0, act_cell.center().y),
                            vec2(28.0, 28.0),
                        );
                        let more_resp =
                            ui.interact(more_r, Id::new(format!("more_{i}")), Sense::click());
                        more_hovered = more_resp.hovered();
                        p.rect_filled(
                            more_r,
                            6.0,
                            with_alpha(Color32::WHITE, if more_hovered { 0.08 } else { 0.0 }),
                        );
                        draw_more_dots_icon(
                            p,
                            more_r.center(),
                            if more_hovered {
                                Color32::WHITE
                            } else {
                                Color32::from_rgb(0xD0, 0xD0, 0xD0)
                            },
                        );
                        if more_resp.clicked() {
                            state.context_menu = Some((item.path.clone(), more_r.left_bottom()));
                            state.context_menu_just_opened = true;
                        }
                    }

                    // Interactions
                    if !eye_hovered && !more_hovered {
                        if row_resp.clicked() {
                            state.selected_node = Some(item.path.clone());
                        }
                        if row_resp.double_clicked() {
                            if item.is_file_type {
                                state.preview_just_opened = true;
                                state.preview_file_type = Some((item.name.clone(), item.category));
                                state.preview_node = None;
                                state.preview_selected_file = None;
                            } else if item.is_dir {
                                state.navigate_to(item.path.clone());
                            }
                        }
                        if row_resp.secondary_clicked() {
                            if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                                state.context_menu = Some((item.path.clone(), pos));
                                state.context_menu_just_opened = true;
                            }
                        }
                    }
                }
            });
    });
}

// ── 5. Quick Preview Modal (720 × 540) ──────────────────────────────────────

fn render_quick_preview_modal(
    ui: &mut Ui,
    root: &FileNode,
    scoped_node: &FileNode,
    target_path: Option<&Path>,
    target_file_type: Option<(&str, FileCategory)>,
    state: &mut OverviewViewState,
    action: &mut Option<OverviewAction>,
) {
    let screen = ui.ctx().screen_rect();
    let modal_w = 760.0_f32.min((screen.width() - 40.0).max(320.0));
    let modal_h = 550.0_f32.min((screen.height() - 40.0).max(360.0));
    let modal_rect = Rect::from_center_size(screen.center(), vec2(modal_w, modal_h));

    ui.allocate_ui_at_rect(screen, |ui| {
        // 1. Paint blur backdrop across the full screen, behind the modal
        state.preview_blur.paint(ui.ctx(), ui.painter(), screen);

        // 2. Fullscreen click-catcher for outside clicks
        let resp = ui.allocate_rect(screen, Sense::click());
        let mut backdrop_clicked = resp.clicked();

        if state.preview_just_opened {
            state.preview_just_opened = false;
            backdrop_clicked = false;
        }

        let escape_pressed = ui.input(|i| i.key_pressed(Key::Escape));
        let outside_clicked = backdrop_clicked && {
            ui.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()).or_else(|| i.pointer.latest_pos()))
                .map_or(false, |pos| !modal_rect.contains(pos))
        };

        if escape_pressed || outside_clicked {
            state.preview_node = None;
            state.preview_file_type = None;
            state.preview_selected_file = None;
            return;
        }

        // 3. Modal Dialog (drawn strictly after and on top of the blur backdrop!)
        let p = ui.painter().clone();

            // Near-opaque glass modal panel (96% #151515)
            p.rect_filled(modal_rect, 20.0, Color32::from_rgb(0x15, 0x15, 0x15));
            p.rect_stroke(modal_rect, 20.0, Stroke::new(1.0, with_alpha(Color32::WHITE, 0.09)));

            // 1. Header (48px)
            let header_rect = Rect::from_min_size(modal_rect.min, vec2(modal_w, 48.0));
            p.line_segment([pos2(header_rect.left(), header_rect.bottom()), pos2(header_rect.right(), header_rect.bottom())], Stroke::new(1.0, with_alpha(Color32::WHITE, 0.08)));

            let head_pad = 20.0;
            let head_txt_r = Rect::from_min_size(pos2(header_rect.left() + head_pad, header_rect.top() + 14.0), vec2(modal_w - 140.0, 20.0));

            if let Some((ext, cat)) = target_file_type {
                text_row_left(&p, "prev_title", &format!("Quick Preview · File Type: {}", ext), TITLE, Color32::WHITE, head_txt_r.left(), head_txt_r, Some(head_txt_r.width()));

                // Category Badge in header
                let cat_name = cat.display_name();
                let (bg_accent, text_col) = category_badge_style(cat);
                let badge_w = 90.0_f32;
                let badge_r = Rect::from_min_size(pos2(header_rect.right() - 56.0 - badge_w, header_rect.top() + 13.0), vec2(badge_w, 22.0));
                p.rect_filled(badge_r, 11.0, with_alpha(bg_accent, 0.20));
                p.rect_stroke(badge_r, 11.0, Stroke::new(1.0, with_alpha(bg_accent, 0.50)));
                text_centered(&p, "prev_h_cat", cat_name, PILL, text_col, badge_r);
            } else if let Some(target_path) = target_path {
                let item_name = target_path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "/".to_string());
                text_row_left(&p, "prev_title", &format!("Quick Preview · {}", item_name), TITLE, Color32::WHITE, head_txt_r.left(), head_txt_r, Some(head_txt_r.width()));
            }

            let close_btn_r = Rect::from_center_size(pos2(header_rect.right() - 24.0, header_rect.center().y), vec2(28.0, 28.0));
            let close_resp = ui.interact(close_btn_r, Id::new("prev_close"), Sense::click());
            p.rect_filled(close_btn_r, 6.0, with_alpha(Color32::WHITE, if close_resp.hovered() { 0.08 } else { 0.0 }));
            draw_cross_glyph(&p, close_btn_r.center(), if close_resp.hovered() { ORANGE } else { Color32::from_rgb(0xA0, 0xA0, 0xA0) });
            if close_resp.clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                state.preview_node = None;
                state.preview_file_type = None;
                state.preview_selected_file = None;
                return;
            }

    // 2. Body (2 columns: resizable Left metadata, Right file list / directory contents)
    let body_h = modal_h - 48.0 - 48.0;
    let body_rect = Rect::from_min_size(pos2(modal_rect.left(), header_rect.bottom()), vec2(modal_w, body_h));

    let split_ratio = state.preview_split_ratio.clamp(0.22, 0.65);
    let left_w = (modal_w * split_ratio).clamp(200.0, modal_w - 220.0);
    let right_w = modal_w - left_w;
    let split_x = body_rect.left() + left_w;
    let left_rect = Rect::from_min_size(body_rect.min, vec2(left_w, body_h)).shrink2(vec2(16.0, 14.0));
    let right_rect = Rect::from_min_size(pos2(split_x, body_rect.top()), vec2(right_w, body_h)).shrink2(vec2(16.0, 14.0));

    // Interactive draggable splitter between Left & Right column (Windows Explorer style)
    let splitter_hit = Rect::from_center_size(pos2(split_x, body_rect.center().y), vec2(10.0, body_h));
    let splitter_resp = ui.interact(splitter_hit, Id::new("prev_modal_splitter"), Sense::drag())
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
        .on_hover_text("Drag to resize columns");
    if splitter_resp.dragged() {
        let delta = splitter_resp.drag_delta().x;
        state.preview_split_ratio = ((left_w + delta) / modal_w).clamp(0.22, 0.65);
    }
    let is_split_hot = splitter_resp.hovered() || splitter_resp.dragged();
    p.line_segment(
        [pos2(split_x, body_rect.top() + 8.0), pos2(split_x, body_rect.bottom() - 8.0)],
        Stroke::new(
            if is_split_hot { 2.0 } else { 1.0 },
            if is_split_hot { ORANGE } else { with_alpha(Color32::WHITE, 0.08) },
        ),
    );

    let mut meta_y = left_rect.top();
    let meta_item = |label: &str, val: &str, is_mono: bool, p: &Painter, y: &mut f32| {
        let l_r = Rect::from_min_size(pos2(left_rect.left(), *y), vec2(left_rect.width(), 16.0));
        text_row_left(p, "lbl", label, EYEBROW, Color32::from_rgb(0x8A, 0x8A, 0x8A), l_r.left(), l_r, None);
        *y += 18.0;
        let v_r = Rect::from_min_size(pos2(left_rect.left(), *y), vec2(left_rect.width(), 20.0));
        text_row_left(p, "val", val, if is_mono { MONO } else { BODY }, Color32::WHITE, v_r.left(), v_r, Some(v_r.width()));
        *y += 26.0;
    };

    if let Some((ext, cat)) = target_file_type {
        let matching_files = collect_files_by_extension(scoped_node, ext);
        let total_matching_size: u64 = matching_files.iter().map(|f| f.size).sum();
        let total_matching_alloc: u64 = matching_files.iter().map(|f| f.allocated_size).sum();
        let matching_count = matching_files.len();
        let largest_file = matching_files.first();

        // Default selected file to first file if unset or not in list
        if state.preview_selected_file.is_none() && !matching_files.is_empty() {
            state.preview_selected_file = Some(matching_files[0].path.clone());
        }

        // Left Column: File Type Metadata
        meta_item("FILE EXTENSION", ext, false, &p, &mut meta_y);
        meta_item("CATEGORY", cat.display_name(), false, &p, &mut meta_y);
        meta_item("MATCHING FILES", &format!("{} files", matching_count), true, &p, &mut meta_y);
        meta_item("CUMULATIVE SIZE", &fmt_size(total_matching_size), true, &p, &mut meta_y);
        meta_item("DISK ALLOCATION", &fmt_size(total_matching_alloc), true, &p, &mut meta_y);
        let largest_str = largest_file
            .map(|f| format!("{} ({})", f.name, fmt_size(f.size)))
            .unwrap_or_else(|| "None".to_string());
        meta_item("LARGEST FILE", &largest_str, true, &p, &mut meta_y);
        meta_item("SCOPED FOLDER", &scoped_node.path.display().to_string(), true, &p, &mut meta_y);

        // Right Column: Scrollable List of matching files with full paths
        ui.allocate_ui_at_rect(right_rect, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("MATCHING FILES IN SCOPED FOLDER ({})", matching_count)).font(FontId::proportional(11.0)).color(Color32::from_rgb(0xA0, 0xA0, 0xA0)));
            });
            ui.add_space(8.0);

            if matching_files.is_empty() {
                ui.label(egui::RichText::new("No matching files found under this directory.").font(FontId::proportional(13.0)).color(Color32::from_rgb(0x8A, 0x8A, 0x8A)));
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("prev_file_type_scroll")
                    .auto_shrink([false, false])
                    .show_rows(ui, 48.0, matching_files.len(), |ui, row_range| {
                        for fi in row_range {
                            let file_item = &matching_files[fi];
                            let (row_rect, row_resp) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
                            let rp = ui.painter();

                            let is_selected = state.preview_selected_file.as_ref() == Some(&file_item.path);
                            let is_h = row_resp.hovered();

                            if is_selected {
                                rp.rect_filled(row_rect, 6.0, with_alpha(ORANGE, 0.16));
                                rp.rect_stroke(row_rect, 6.0, Stroke::new(1.0, with_alpha(ORANGE, 0.50)));
                            } else if is_h {
                                rp.rect_filled(row_rect, 6.0, with_alpha(Color32::WHITE, 0.05));
                            } else if fi % 2 == 1 {
                                rp.rect_filled(row_rect, 6.0, with_alpha(Color32::WHITE, 0.02));
                            }

                            // Left: file icon tile (24×24)
                            let icon_r = Rect::from_center_size(pos2(row_rect.left() + 18.0, row_rect.center().y), Vec2::splat(24.0));
                            rp.rect_filled(icon_r, 5.0, with_alpha(Color32::WHITE, 0.04));
                            rp.rect_stroke(icon_r, 5.0, Stroke::new(1.0, with_alpha(Color32::WHITE, 0.08)));
                            draw_file_icon(rp, icon_r, if is_selected { ORANGE } else { Color32::from_rgb(0xD0, 0xD0, 0xD0) });

                            // Right area: Size + Modified (mono 12 + caption 10)
                            let right_w = 95.0;
                            let sz_rect = Rect::from_min_size(pos2(row_rect.right() - right_w - 6.0, row_rect.top() + 6.0), vec2(right_w, 16.0));
                            text_row_right(rp, "f_sz", &fmt_size(file_item.size), MONO, Color32::WHITE, sz_rect.right(), sz_rect);

                            let mod_str = format_modified_time(file_item.modified);
                            let mod_rect = Rect::from_min_size(pos2(row_rect.right() - right_w - 6.0, row_rect.top() + 25.0), vec2(right_w, 14.0));
                            text_row_right(rp, "f_mod", &mod_str, CAPTION, Color32::from_rgb(0x8A, 0x8A, 0x8A), mod_rect.right(), mod_rect);

                            // Center area: Name on top line, FULL PATH on bottom line!
                            let text_x = icon_r.right() + 10.0;
                            let text_w = (row_rect.right() - right_w - text_x - 12.0).max(10.0);

                            let name_r = Rect::from_min_size(pos2(text_x, row_rect.top() + 6.0), vec2(text_w, 17.0));
                            text_row_left(rp, "f_name", &file_item.name, ITEM, Color32::WHITE, text_x, name_r, Some(text_w));

                            let full_path_str = file_item.path.display().to_string();
                            let path_r = Rect::from_min_size(pos2(text_x, row_rect.top() + 24.0), vec2(text_w, 15.0));
                            text_row_left(rp, "f_path", &full_path_str, CAPTION, Color32::from_rgb(0x9E, 0x9E, 0x9E), text_x, path_r, Some(text_w));

                            // Interactions
                            if row_resp.clicked() {
                                state.preview_selected_file = Some(file_item.path.clone());
                            }
                            if row_resp.double_clicked() {
                                *action = Some(OverviewAction::OpenFile(file_item.path.clone()));
                            }
                            if row_resp.secondary_clicked() {
                                *action = Some(OverviewAction::CopyPath(file_item.path.clone()));
                            }
                        }
                    });
            }
        });

        // 3. Footer (48px)
        let footer_rect = Rect::from_min_size(pos2(modal_rect.left(), modal_rect.bottom() - 48.0), vec2(modal_w, 48.0));
        p.line_segment([pos2(footer_rect.left(), footer_rect.top()), pos2(footer_rect.right(), footer_rect.top())], Stroke::new(1.0, with_alpha(Color32::WHITE, 0.08)));

        let btn_y = footer_rect.center().y - 15.0;

        // Close button (Left)
        let close_btn_rect = Rect::from_min_size(pos2(footer_rect.left() + 20.0, btn_y), vec2(80.0, 30.0));
        let c_resp = ui.interact(close_btn_rect, Id::new("prev_ft_close"), Sense::click());
        p.rect_filled(close_btn_rect, 8.0, with_alpha(Color32::WHITE, if c_resp.hovered() { 0.08 } else { 0.035 }));
        p.rect_stroke(close_btn_rect, 8.0, Stroke::new(1.0, with_alpha(Color32::WHITE, 0.09)));
        button_label(&p, "c_ft_lbl", close_btn_rect, "Close", Color32::WHITE, false);
        if c_resp.clicked() {
            state.preview_file_type = None;
            state.preview_selected_file = None;
        }

        // Active file for footer actions
        let active_file = state.preview_selected_file.as_ref().and_then(|p| matching_files.iter().find(|f| &f.path == p)).or_else(|| matching_files.first());

        if let Some(target_file) = active_file {
            let target_path = target_file.path.clone();
            let target_size = target_file.size;
            let target_name = target_file.name.clone();

            // Open File
            let open_btn_rect = Rect::from_min_size(pos2(close_btn_rect.right() + 10.0, btn_y), vec2(100.0, 30.0));
            let o_resp = ui.interact(open_btn_rect, Id::new("prev_ft_open"), Sense::click());
            p.rect_filled(open_btn_rect, 8.0, with_alpha(Color32::WHITE, if o_resp.hovered() { 0.08 } else { 0.035 }));
            p.rect_stroke(open_btn_rect, 8.0, Stroke::new(1.0, with_alpha(Color32::WHITE, 0.09)));
            button_label(&p, "o_ft_lbl", open_btn_rect, "Open File", Color32::WHITE, true);
            if o_resp.clicked() {
                *action = Some(OverviewAction::OpenFile(target_path.clone()));
            }

            // Show in Files
            let show_btn_rect = Rect::from_min_size(pos2(open_btn_rect.right() + 10.0, btn_y), vec2(120.0, 30.0));
            let s_resp = ui.interact(show_btn_rect, Id::new("prev_ft_show"), Sense::click());
            p.rect_filled(show_btn_rect, 8.0, with_alpha(Color32::WHITE, if s_resp.hovered() { 0.08 } else { 0.035 }));
            p.rect_stroke(show_btn_rect, 8.0, Stroke::new(1.0, with_alpha(Color32::WHITE, 0.09)));
            button_label(&p, "s_ft_lbl", show_btn_rect, "Show in Files", Color32::WHITE, false);
            if s_resp.clicked() {
                *action = Some(OverviewAction::OpenInFileManager(target_path.clone()));
            }

            // Copy Full Path
            let cp_btn_rect = Rect::from_min_size(pos2(show_btn_rect.right() + 10.0, btn_y), vec2(115.0, 30.0));
            let cp_resp = ui.interact(cp_btn_rect, Id::new("prev_ft_cp"), Sense::click());
            p.rect_filled(cp_btn_rect, 8.0, with_alpha(Color32::WHITE, if cp_resp.hovered() { 0.08 } else { 0.035 }));
            p.rect_stroke(cp_btn_rect, 8.0, Stroke::new(1.0, with_alpha(Color32::WHITE, 0.09)));
            button_label(&p, "cp_ft_lbl", cp_btn_rect, "Copy Path", Color32::WHITE, false);
            if cp_resp.clicked() {
                *action = Some(OverviewAction::CopyPath(target_path.clone()));
            }

            // Move to Trash (Right, error tint)
            let trash_btn_rect = Rect::from_min_size(pos2(footer_rect.right() - 130.0, btn_y), vec2(110.0, 30.0));
            let t_resp = ui.interact(trash_btn_rect, Id::new("prev_ft_trash"), Sense::click());
            p.rect_filled(trash_btn_rect, 8.0, with_alpha(Color32::from_rgb(0xFF, 0x8F, 0x8A), if t_resp.hovered() { 0.22 } else { 0.12 }));
            p.rect_stroke(trash_btn_rect, 8.0, Stroke::new(1.0, with_alpha(Color32::from_rgb(0xFF, 0x8F, 0x8A), 0.45)));
            button_label(&p, "t_ft_lbl", trash_btn_rect, "Move to Trash", Color32::from_rgb(0xFF, 0xB0, 0xAC), false);
            if t_resp.clicked() {
                state.confirm_trash = Some((target_path, target_size, target_name));
                state.trash_just_opened = true;
                state.preview_file_type = None;
                state.preview_selected_file = None;
            }
        }
    } else if let Some(target_path) = target_path {
        // Target node lookup
        let target_node = root.find_node_by_path(target_path);
        let item_name = target_path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "/".to_string());
        let item_size = target_node.map(|n| n.size).unwrap_or(0);
        let is_dir = target_node.map(|n| n.is_dir).unwrap_or(target_path.is_dir());

        // Left Column: Metadata
        meta_item("NAME", &item_name, false, &p, &mut meta_y);
        meta_item("TYPE", if is_dir { "Directory / Folder" } else { "Document / File" }, false, &p, &mut meta_y);
        meta_item("LOGICAL SIZE", &fmt_size(item_size), true, &p, &mut meta_y);
        let disk_alloc = target_node.map(|n| n.allocated_size).unwrap_or(item_size);
        meta_item("DISK ALLOCATION", &fmt_size(disk_alloc), true, &p, &mut meta_y);
        meta_item("FULL PATH", &target_path.display().to_string(), true, &p, &mut meta_y);

        // Right Column: Directory Contents or File Detail
        ui.allocate_ui_at_rect(right_rect, |ui| {
            if is_dir {
                ui.label(egui::RichText::new("DIRECTORY CONTENTS").font(FontId::proportional(11.0)).color(Color32::from_rgb(0xA0, 0xA0, 0xA0)));
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .id_salt("prev_dir_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(tn) = target_node {
                            for (ci, child) in tn.children.iter().take(50).enumerate() {
                                let (c_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
                                let cp = ui.painter();
                                cp.rect_filled(c_rect, 6.0, with_alpha(Color32::WHITE, if ci % 2 == 1 { 0.02 } else { 0.0 }));

                                let icon_r = Rect::from_center_size(pos2(c_rect.left() + 12.0, c_rect.center().y), Vec2::splat(16.0));
                                if child.is_dir {
                                    draw_folder_icon(cp, icon_r, PEACH);
                                } else {
                                    draw_file_icon(cp, icon_r, Color32::from_rgb(0xA0, 0xA0, 0xA0));
                                }

                                let name_r = Rect::from_min_size(pos2(c_rect.left() + 28.0, c_rect.top() + 6.0), vec2(c_rect.width() - 110.0, 18.0));
                                text_row_left(cp, "c_name", &child.name, BODY, Color32::WHITE, name_r.left(), name_r, Some(name_r.width()));

                                let sz_r = Rect::from_min_size(pos2(c_rect.right() - 80.0, c_rect.top() + 6.0), vec2(76.0, 18.0));
                                text_row_right(cp, "c_sz", &fmt_size(child.size), MONO, Color32::from_rgb(0xD0, 0xD0, 0xD0), sz_r.right(), sz_r);
                            }
                            if tn.children.len() > 50 {
                                ui.add_space(8.0);
                                ui.label(egui::RichText::new(format!("… and {} more items", tn.children.len() - 50)).font(FontId::proportional(12.0)).color(Color32::from_rgb(0x8A, 0x8A, 0x8A)));
                            }
                        } else {
                            ui.label(egui::RichText::new("No items to preview.").font(FontId::proportional(13.0)).color(Color32::from_rgb(0x8A, 0x8A, 0x8A)));
                        }
                    });
            } else {
                ui.label(egui::RichText::new("FILE INFORMATION & BLOAT DIAGNOSTICS").font(FontId::proportional(11.0)).color(Color32::from_rgb(0xA0, 0xA0, 0xA0)));
                ui.add_space(10.0);

                // Calculate bloat context relative to parent directory
                let parent_node = target_path.parent().and_then(|p| root.find_node_by_path(p));
                let parent_name = target_path.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "/".to_string());
                let (dominance_pct, peer_ratio, rank_in_parent, sibling_count, avg_sibling_size) = if let Some(pn) = parent_node {
                    let siblings: Vec<&FileNode> = pn.children.iter().filter(|c| !c.is_dir).collect();
                    let count = siblings.len();
                    let total_sz: u64 = siblings.iter().map(|s| s.size).sum();
                    let avg = if count > 0 { total_sz / count as u64 } else { 0 };
                    let dom = if pn.size > 0 { (item_size as f64 / pn.size as f64 * 100.0).clamp(0.0, 100.0) } else { 0.0 };
                    let ratio = if avg > 0 { item_size as f64 / avg as f64 } else { 1.0 };
                    let rank = siblings.iter().filter(|s| s.size > item_size).count() + 1;
                    (dom, ratio, rank, count, avg)
                } else {
                    (0.0, 1.0, 1, 1, item_size)
                };

                let alloc_ratio = if item_size > 0 { disk_alloc as f64 / item_size as f64 } else { 1.0 };

                // 1. Directory Dominance Card
                let (card1_r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
                let p1 = ui.painter();
                p1.rect_filled(card1_r, 8.0, with_alpha(Color32::WHITE, 0.03));
                p1.rect_stroke(card1_r, 8.0, Stroke::new(1.0, with_alpha(Color32::WHITE, 0.07)));

                let c1_title = Rect::from_min_size(pos2(card1_r.left() + 12.0, card1_r.top() + 8.0), vec2(card1_r.width() - 24.0, 14.0));
                text_row_left(p1, "c1_t", "DIRECTORY DOMINANCE", EYEBROW, Color32::from_rgb(0x8A, 0x8A, 0x8A), c1_title.left(), c1_title, None);

                let c1_val = Rect::from_min_size(pos2(card1_r.left() + 12.0, card1_r.top() + 24.0), vec2(card1_r.width() - 24.0, 18.0));
                text_row_left(p1, "c1_v", &format!("{:.1}% of parent folder '{}'", dominance_pct, parent_name), BODY, Color32::WHITE, c1_val.left(), c1_val, Some(c1_val.width()));

                let bar_r = Rect::from_min_size(pos2(card1_r.left() + 12.0, card1_r.top() + 45.0), vec2(card1_r.width() - 24.0, 4.0));
                p1.rect_filled(bar_r, 2.0, with_alpha(Color32::WHITE, 0.08));
                let filled_w = (bar_r.width() * (dominance_pct as f32 / 100.0)).clamp(0.0, bar_r.width());
                let fill_r = Rect::from_min_size(bar_r.min, vec2(filled_w, bar_r.height()));
                p1.rect_filled(fill_r, 2.0, ORANGE);

                ui.add_space(8.0);

                // 2. Peer Anomaly Comparison Card
                let (card2_r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
                let p2 = ui.painter();
                p2.rect_filled(card2_r, 8.0, with_alpha(Color32::WHITE, 0.03));
                p2.rect_stroke(card2_r, 8.0, Stroke::new(1.0, with_alpha(Color32::WHITE, 0.07)));

                let c2_title = Rect::from_min_size(pos2(card2_r.left() + 12.0, card2_r.top() + 8.0), vec2(card2_r.width() - 24.0, 14.0));
                text_row_left(p2, "c2_t", "PEER FILE ANOMALY", EYEBROW, Color32::from_rgb(0x8A, 0x8A, 0x8A), c2_title.left(), c2_title, None);

                let anomaly_txt = if peer_ratio >= 2.0 {
                    format!("{:.1}x larger than folder average ({})", peer_ratio, fmt_size(avg_sibling_size))
                } else if peer_ratio <= 0.5 {
                    format!("{:.0}% smaller than folder average ({})", (1.0 - peer_ratio) * 100.0, fmt_size(avg_sibling_size))
                } else {
                    format!("Typical file size ({:.1}x average of {})", peer_ratio, fmt_size(avg_sibling_size))
                };
                let c2_val = Rect::from_min_size(pos2(card2_r.left() + 12.0, card2_r.top() + 24.0), vec2(card2_r.width() - 24.0, 18.0));
                text_row_left(p2, "c2_v", &anomaly_txt, BODY, if peer_ratio >= 3.0 { PEACH } else { Color32::WHITE }, c2_val.left(), c2_val, Some(c2_val.width()));

                ui.add_space(8.0);

                // 3. Filesystem Allocation Efficiency Card
                let (card3_r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
                let p3 = ui.painter();
                p3.rect_filled(card3_r, 8.0, with_alpha(Color32::WHITE, 0.03));
                p3.rect_stroke(card3_r, 8.0, Stroke::new(1.0, with_alpha(Color32::WHITE, 0.07)));

                let c3_title = Rect::from_min_size(pos2(card3_r.left() + 12.0, card3_r.top() + 8.0), vec2(card3_r.width() - 24.0, 14.0));
                text_row_left(p3, "c3_t", "ALLOCATION EFFICIENCY", EYEBROW, Color32::from_rgb(0x8A, 0x8A, 0x8A), c3_title.left(), c3_title, None);

                let alloc_txt = if alloc_ratio < 0.8 {
                    format!("Sparse file ({:.0}% allocated, saves {})", alloc_ratio * 100.0, fmt_size(item_size.saturating_sub(disk_alloc)))
                } else if alloc_ratio > 1.3 {
                    format!("Cluster slack overhead ({:.0}% allocated)", alloc_ratio * 100.0)
                } else {
                    format!("Standard 1:1 allocation ({:.0}%) · {} on disk", alloc_ratio * 100.0, fmt_size(disk_alloc))
                };
                let c3_val = Rect::from_min_size(pos2(card3_r.left() + 12.0, card3_r.top() + 24.0), vec2(card3_r.width() - 24.0, 18.0));
                text_row_left(p3, "c3_v", &alloc_txt, BODY, Color32::WHITE, c3_val.left(), c3_val, Some(c3_val.width()));

                ui.add_space(10.0);
                ui.label(egui::RichText::new(format!("Rank: #{} largest of {} files in folder · Extension: {}", rank_in_parent, sibling_count, target_path.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_else(|| "none".to_string()))).font(FontId::proportional(12.0)).color(Color32::from_rgb(0xD0, 0xD0, 0xD0)));
                ui.add_space(4.0);
                ui.label(egui::RichText::new("File contents are protected by privacy invariants and are only read during duplicate content hashing.").font(FontId::proportional(11.0)).color(Color32::from_rgb(0x8A, 0x8A, 0x8A)));
            }
        });

        // 3. Footer (48px)
        let footer_rect = Rect::from_min_size(pos2(modal_rect.left(), modal_rect.bottom() - 48.0), vec2(modal_w, 48.0));
        p.line_segment([pos2(footer_rect.left(), footer_rect.top()), pos2(footer_rect.right(), footer_rect.top())], Stroke::new(1.0, with_alpha(Color32::WHITE, 0.08)));

        let btn_y = footer_rect.center().y - 15.0;

        // Close button (Left)
        let close_btn_rect = Rect::from_min_size(pos2(footer_rect.left() + 20.0, btn_y), vec2(80.0, 30.0));
        let c_resp = ui.interact(close_btn_rect, Id::new("prev_f_close"), Sense::click());
        p.rect_filled(close_btn_rect, 8.0, with_alpha(Color32::WHITE, if c_resp.hovered() { 0.08 } else { 0.035 }));
        p.rect_stroke(close_btn_rect, 8.0, Stroke::new(1.0, with_alpha(Color32::WHITE, 0.09)));
        button_label(&p, "c_lbl", close_btn_rect, "Close", Color32::WHITE, false);
        if c_resp.clicked() {
            state.preview_node = None;
        }

        // Open Folder / File (Center-left)
        let open_label = if is_dir { "Open Folder" } else { "Open File" };
        let open_btn_rect = Rect::from_min_size(pos2(close_btn_rect.right() + 10.0, btn_y), vec2(110.0, 30.0));
        let o_resp = ui.interact(open_btn_rect, Id::new("prev_f_open"), Sense::click());
        p.rect_filled(open_btn_rect, 8.0, with_alpha(Color32::WHITE, if o_resp.hovered() { 0.08 } else { 0.035 }));
        p.rect_stroke(open_btn_rect, 8.0, Stroke::new(1.0, with_alpha(Color32::WHITE, 0.09)));
        button_label(&p, "o_lbl", open_btn_rect, open_label, Color32::WHITE, true);
        if o_resp.clicked() {
            if is_dir {
                state.navigate_to(target_path.to_path_buf());
                state.preview_node = None;
            } else {
                *action = Some(OverviewAction::OpenFile(target_path.to_path_buf()));
            }
        }

        // Show in Folder
        let show_btn_rect = Rect::from_min_size(pos2(open_btn_rect.right() + 10.0, btn_y), vec2(120.0, 30.0));
        let s_resp = ui.interact(show_btn_rect, Id::new("prev_f_show"), Sense::click());
        p.rect_filled(show_btn_rect, 8.0, with_alpha(Color32::WHITE, if s_resp.hovered() { 0.08 } else { 0.035 }));
        p.rect_stroke(show_btn_rect, 8.0, Stroke::new(1.0, with_alpha(Color32::WHITE, 0.09)));
        button_label(&p, "s_lbl", show_btn_rect, "Show in Files", Color32::WHITE, false);
        if s_resp.clicked() {
            *action = Some(OverviewAction::OpenInFileManager(target_path.to_path_buf()));
        }

        // Move to Trash (Right, error tint)
        let trash_btn_rect = Rect::from_min_size(pos2(footer_rect.right() - 130.0, btn_y), vec2(110.0, 30.0));
        let t_resp = ui.interact(trash_btn_rect, Id::new("prev_f_trash"), Sense::click());
        p.rect_filled(trash_btn_rect, 8.0, with_alpha(Color32::from_rgb(0xFF, 0x8F, 0x8A), if t_resp.hovered() { 0.22 } else { 0.12 }));
        p.rect_stroke(trash_btn_rect, 8.0, Stroke::new(1.0, with_alpha(Color32::from_rgb(0xFF, 0x8F, 0x8A), 0.45)));
        button_label(&p, "t_lbl", trash_btn_rect, "Move to Trash", Color32::from_rgb(0xFF, 0xB0, 0xAC), false);
        if t_resp.clicked() {
            state.confirm_trash = Some((target_path.to_path_buf(), item_size, item_name));
            state.trash_just_opened = true;
            state.preview_node = None;
        }
    }
        });
}

// ── 6. Safe Trash Confirmation Modal ───────────────────────────────────────

fn render_trash_confirmation_modal(
    ui: &mut Ui,
    target_path: &Path,
    target_size: u64,
    item_name: &str,
    state: &mut OverviewViewState,
    action: &mut Option<OverviewAction>,
) {
    let screen = ui.ctx().screen_rect();
    let modal_w = 460.0_f32;
    let modal_h = 220.0_f32;
    let modal_rect = Rect::from_center_size(screen.center(), vec2(modal_w, modal_h));

    ui.allocate_ui_at_rect(screen, |ui| {
        // 1. Paint blur backdrop across the full screen, behind the modal
        state.trash_blur.paint(ui.ctx(), ui.painter(), screen);

        // 2. Fullscreen click-catcher for outside clicks
        let resp = ui.allocate_rect(screen, Sense::click());
        let mut backdrop_clicked = resp.clicked();

        if state.trash_just_opened {
            state.trash_just_opened = false;
            backdrop_clicked = false;
        }

        let escape_pressed = ui.input(|i| i.key_pressed(Key::Escape));
        let outside_clicked = backdrop_clicked && {
            ui.input(|i| {
                i.pointer
                    .interact_pos()
                    .or_else(|| i.pointer.hover_pos())
                    .or_else(|| i.pointer.latest_pos())
            })
            .map_or(false, |pos| !modal_rect.contains(pos))
        };

        if escape_pressed || outside_clicked {
            state.confirm_trash = None;
            return;
        }

        // 3. Confirmation Dialog
        let p = ui.painter().clone();

        p.rect_filled(modal_rect, 18.0, Color32::from_rgb(0x18, 0x14, 0x14));
        p.rect_stroke(
            modal_rect,
            18.0,
            Stroke::new(1.0, with_alpha(Color32::from_rgb(0xFF, 0x8F, 0x8A), 0.35)),
        );

        // Title
        let title_r = Rect::from_min_size(
            pos2(modal_rect.left() + 24.0, modal_rect.top() + 24.0),
            vec2(modal_w - 48.0, 22.0),
        );
        text_row_left(
            &p,
            "conf_t",
            "Move Item to Trash?",
            TITLE,
            Color32::WHITE,
            title_r.left(),
            title_r,
            None,
        );

        // Message
        let msg = format!(
            "Are you sure you want to move '{}' ({}) to the system Trash?",
            item_name,
            fmt_size(target_size)
        );
        let msg_r = Rect::from_min_size(
            pos2(modal_rect.left() + 24.0, title_r.bottom() + 10.0),
            vec2(modal_w - 48.0, 48.0),
        );
        text_block(
            &p,
            "conf_msg",
            &msg,
            BODY,
            Color32::from_rgb(0xD0, 0xD0, 0xD0),
            msg_r.min,
            msg_r.width(),
        );

        // Buttons
        let btn_y = modal_rect.bottom() - 48.0;

        let cancel_r =
            Rect::from_min_size(pos2(modal_rect.right() - 220.0, btn_y), vec2(90.0, 32.0));
        let c_resp = ui.interact(cancel_r, Id::new("conf_cancel"), Sense::click());
        p.rect_filled(
            cancel_r,
            8.0,
            with_alpha(Color32::WHITE, if c_resp.hovered() { 0.08 } else { 0.04 }),
        );
        p.rect_stroke(
            cancel_r,
            8.0,
            Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12)),
        );
        button_label(&p, "c_lbl", cancel_r, "Cancel", Color32::WHITE, false);
        if c_resp.clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
            state.confirm_trash = None;
        }

        let delete_r = Rect::from_min_size(pos2(cancel_r.right() + 10.0, btn_y), vec2(110.0, 32.0));
        let d_resp = ui.interact(delete_r, Id::new("conf_delete"), Sense::click());
        p.rect_filled(
            delete_r,
            8.0,
            with_alpha(
                Color32::from_rgb(0xFF, 0x8F, 0x8A),
                if d_resp.hovered() { 0.35 } else { 0.22 },
            ),
        );
        p.rect_stroke(
            delete_r,
            8.0,
            Stroke::new(1.0, with_alpha(Color32::from_rgb(0xFF, 0x8F, 0x8A), 0.6)),
        );
        button_label(
            &p,
            "d_lbl",
            delete_r,
            "Move to Trash",
            Color32::from_rgb(0xFF, 0xD0, 0xCD),
            false,
        );
        if d_resp.clicked() {
            *action = Some(OverviewAction::MoveToTrash(
                target_path.to_path_buf(),
                target_size,
            ));
            state.confirm_trash = None;
        }
    });
}

// ── 7. Context Menu Popover ────────────────────────────────────────────────

fn render_context_menu_popover(
    ui: &mut Ui,
    root: &FileNode,
    target_path: &Path,
    menu_pos: Pos2,
    state: &mut OverviewViewState,
    action: &mut Option<OverviewAction>,
) {
    let screen = ui.ctx().screen_rect();
    let p = ui.painter().clone();

    let menu_w = 224.0_f32;
    let item_h = 32.0_f32;
    let menu_h = item_h * 6.0 + 14.0; // 4 safe actions + divider + 2 destructive/shred
    let clamped_pos = pos2(
        menu_pos
            .x
            .min(screen.right() - menu_w - 12.0)
            .max(screen.left() + 12.0),
        menu_pos
            .y
            .min(screen.bottom() - menu_h - 12.0)
            .max(screen.top() + 12.0),
    );
    let menu_rect = Rect::from_min_size(clamped_pos, vec2(menu_w, menu_h));

    // Handle dismissal safely without eating initiating click
    if state.context_menu_just_opened {
        state.context_menu_just_opened = false;
    } else {
        let pointer_clicked = ui.input(|i| i.pointer.any_click());
        let escape_pressed = ui.input(|i| i.key_pressed(Key::Escape));
        if escape_pressed {
            state.context_menu = None;
            return;
        }
        if pointer_clicked {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                if !menu_rect.contains(pos) {
                    state.context_menu = None;
                    return;
                }
            }
        }
    }

    // Ambient drop shadow
    p.rect_filled(
        menu_rect.translate(vec2(0.0, 4.0)),
        12.0,
        with_alpha(Color32::BLACK, 0.45),
    );
    // Glass panel
    p.rect_filled(menu_rect, 12.0, Color32::from_rgb(0x18, 0x18, 0x18));
    p.rect_stroke(
        menu_rect,
        12.0,
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.14)),
    );

    let mut item_y = menu_rect.top() + 6.0;

    // Action 1: Copy Path
    let r1 = Rect::from_min_size(
        pos2(menu_rect.left() + 6.0, item_y),
        vec2(menu_w - 12.0, item_h),
    );
    let resp1 = ui.interact(r1, Id::new("ctx_copy"), Sense::click());
    if resp1.hovered() {
        p.rect_filled(r1, 6.0, with_alpha(Color32::WHITE, 0.08));
    }
    text_row_left(
        &p,
        "ctx_c",
        "Copy Path",
        BODY,
        Color32::WHITE,
        r1.left() + 12.0,
        r1,
        None,
    );
    if resp1.clicked() {
        *action = Some(OverviewAction::CopyPath(target_path.to_path_buf()));
        state.context_menu = None;
    }
    item_y += item_h;

    // Action 2: Open in File Manager
    let r2 = Rect::from_min_size(
        pos2(menu_rect.left() + 6.0, item_y),
        vec2(menu_w - 12.0, item_h),
    );
    let resp2 = ui.interact(r2, Id::new("ctx_fm"), Sense::click());
    if resp2.hovered() {
        p.rect_filled(r2, 6.0, with_alpha(Color32::WHITE, 0.08));
    }
    text_row_left(
        &p,
        "ctx_fm_txt",
        "Open in Files",
        BODY,
        Color32::WHITE,
        r2.left() + 12.0,
        r2,
        None,
    );
    if resp2.clicked() {
        *action = Some(OverviewAction::OpenInFileManager(target_path.to_path_buf()));
        state.context_menu = None;
    }
    item_y += item_h;

    // Action 3: Open Terminal
    let r3 = Rect::from_min_size(
        pos2(menu_rect.left() + 6.0, item_y),
        vec2(menu_w - 12.0, item_h),
    );
    let resp3 = ui.interact(r3, Id::new("ctx_term"), Sense::click());
    if resp3.hovered() {
        p.rect_filled(r3, 6.0, with_alpha(Color32::WHITE, 0.08));
    }
    text_row_left(
        &p,
        "ctx_term_txt",
        "Open Terminal Here",
        BODY,
        Color32::WHITE,
        r3.left() + 12.0,
        r3,
        None,
    );
    if resp3.clicked() {
        *action = Some(OverviewAction::OpenTerminal(target_path.to_path_buf()));
        state.context_menu = None;
    }
    item_y += item_h;

    // Action 4: Queue to Collector
    let r_col = Rect::from_min_size(
        pos2(menu_rect.left() + 6.0, item_y),
        vec2(menu_w - 12.0, item_h),
    );
    let resp_col = ui.interact(r_col, Id::new("ctx_collector"), Sense::click());
    if resp_col.hovered() {
        p.rect_filled(r_col, 6.0, with_alpha(ORANGE, 0.15));
    }
    text_row_left(
        &p,
        "ctx_col_txt",
        "✦ Queue to Collector",
        BODY,
        ORANGE,
        r_col.left() + 12.0,
        r_col,
        None,
    );
    if resp_col.clicked() {
        let target_node = root.find_node_by_path(target_path);
        let item_size = target_node.map(|n| n.size).unwrap_or(0);
        let item_name = target_path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Item".to_string());
        let is_dir = target_node.map(|n| n.is_dir).unwrap_or(target_path.is_dir());
        let category = target_node.map(|n| n.category).unwrap_or(FileCategory::Other);
        *action = Some(OverviewAction::AddToCollector(
            target_path.to_path_buf(),
            item_name,
            item_size,
            is_dir,
            category,
        ));
        state.context_menu = None;
    }
    item_y += item_h + 3.0;

    // Divider
    p.line_segment(
        [
            pos2(menu_rect.left() + 8.0, item_y),
            pos2(menu_rect.right() - 8.0, item_y),
        ],
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.08)),
    );
    item_y += 4.0;

    // Action 5: Move to Trash (Error-tinted)
    let r4 = Rect::from_min_size(
        pos2(menu_rect.left() + 6.0, item_y),
        vec2(menu_w - 12.0, item_h),
    );
    let resp4 = ui.interact(r4, Id::new("ctx_trash"), Sense::click());
    if resp4.hovered() {
        p.rect_filled(
            r4,
            6.0,
            with_alpha(Color32::from_rgb(0xFF, 0x8F, 0x8A), 0.18),
        );
    }
    text_row_left(
        &p,
        "ctx_trash_txt",
        "Move to Trash",
        BODY,
        Color32::from_rgb(0xFF, 0x8F, 0x8A),
        r4.left() + 12.0,
        r4,
        None,
    );
    if resp4.clicked() {
        let target_node = root.find_node_by_path(target_path);
        let item_size = target_node.map(|n| n.size).unwrap_or(0);
        let item_name = target_path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Item".to_string());
        state.confirm_trash = Some((target_path.to_path_buf(), item_size, item_name));
        state.trash_just_opened = true;
        state.context_menu = None;
    }
    item_y += item_h;

    // Action 6: Secure Shred (DoD 3-Pass)
    let r5 = Rect::from_min_size(
        pos2(menu_rect.left() + 6.0, item_y),
        vec2(menu_w - 12.0, item_h),
    );
    let resp5 = ui.interact(r5, Id::new("ctx_shred"), Sense::click());
    if resp5.hovered() {
        p.rect_filled(
            r5,
            6.0,
            with_alpha(Color32::from_rgb(0xFF, 0x60, 0x60), 0.22),
        );
    }
    text_row_left(
        &p,
        "ctx_shred_txt",
        "⚡ Secure Shred (DoD 3-Pass)",
        BODY,
        Color32::from_rgb(0xFF, 0x70, 0x70),
        r5.left() + 12.0,
        r5,
        None,
    );
    if resp5.clicked() {
        let target_node = root.find_node_by_path(target_path);
        let item_size = target_node.map(|n| n.size).unwrap_or(0);
        *action = Some(OverviewAction::SecureShred(
            target_path.to_path_buf(),
            item_size,
        ));
        state.context_menu = None;
    }
}

// ── Vector Icon Helpers ────────────────────────────────────────────────────

fn draw_arrow_left(p: &Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.5, col);
    p.line_segment([c + vec2(3.0, -4.5), c + vec2(-2.5, 0.0)], st);
    p.line_segment([c + vec2(-2.5, 0.0), c + vec2(3.0, 4.5)], st);
}

fn draw_arrow_right(p: &Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.5, col);
    p.line_segment([c + vec2(-3.0, -4.5), c + vec2(2.5, 0.0)], st);
    p.line_segment([c + vec2(2.5, 0.0), c + vec2(-3.0, 4.5)], st);
}

fn draw_cross_glyph(p: &Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.5, col);
    p.line_segment([c + vec2(-4.0, -4.0), c + vec2(4.0, 4.0)], st);
    p.line_segment([c + vec2(4.0, -4.0), c + vec2(-4.0, 4.0)], st);
}

fn draw_folder_icon(p: &Painter, tile: Rect, col: Color32) {
    let st = Stroke::new(1.4, col);
    let min = tile.shrink(8.0);
    let tab_w = min.width() * 0.40;
    let tab_h = 3.5;
    p.line_segment(
        [
            min.left_top() + vec2(0.0, tab_h),
            min.left_top() + vec2(tab_w, tab_h),
        ],
        st,
    );
    p.line_segment(
        [
            min.left_top() + vec2(tab_w, tab_h),
            min.left_top() + vec2(tab_w + 3.0, 0.0),
        ],
        st,
    );
    p.line_segment(
        [min.left_top() + vec2(tab_w + 3.0, 0.0), min.right_top()],
        st,
    );
    p.rect_stroke(
        Rect::from_min_max(min.left_top() + vec2(0.0, tab_h), min.right_bottom()),
        3.0,
        st,
    );
}

fn draw_file_icon(p: &Painter, tile: Rect, col: Color32) {
    let st = Stroke::new(1.4, col);
    let min = tile.shrink(8.5);
    let fold = 4.0;
    p.line_segment([min.left_top(), min.right_top() - vec2(fold, 0.0)], st);
    p.line_segment(
        [
            min.right_top() - vec2(fold, 0.0),
            min.right_top() + vec2(0.0, fold),
        ],
        st,
    );
    p.line_segment([min.right_top() + vec2(0.0, fold), min.right_bottom()], st);
    p.line_segment([min.right_bottom(), min.left_bottom()], st);
    p.line_segment([min.left_bottom(), min.left_top()], st);
}

fn draw_eye_icon(p: &Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.4, col);
    let w = 8.0;
    let h = 4.2;
    p.add(Shape::line(
        (0..=10)
            .map(|i| {
                let t = i as f32 / 10.0;
                let x = c.x - w + 2.0 * w * t;
                let y = c.y - h * (1.0 - ((t - 0.5) * 2.0).powi(2)).max(0.0);
                pos2(x, y)
            })
            .collect(),
        st,
    ));
    p.add(Shape::line(
        (0..=10)
            .map(|i| {
                let t = i as f32 / 10.0;
                let x = c.x - w + 2.0 * w * t;
                let y = c.y + h * (1.0 - ((t - 0.5) * 2.0).powi(2)).max(0.0);
                pos2(x, y)
            })
            .collect(),
        st,
    ));
    p.circle_filled(c, 2.0, col);
}

fn draw_more_dots_icon(p: &Painter, c: Pos2, col: Color32) {
    p.circle_filled(c - vec2(0.0, 5.0), 1.4, col);
    p.circle_filled(c, 1.4, col);
    p.circle_filled(c + vec2(0.0, 5.0), 1.4, col);
}

fn draw_list_glyph(p: &Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.5, col);
    for dy in [-4.0, 0.0, 4.0] {
        p.circle_filled(c + vec2(-6.0, dy), 1.2, col);
        p.line_segment([c + vec2(-2.0, dy), c + vec2(6.0, dy)], st);
    }
}

fn draw_grid_glyph(p: &Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.3, col);
    for &(dx, dy) in &[(-5.0, -5.0), (1.0, -5.0), (-5.0, 1.0), (1.0, 1.0)] {
        p.rect_stroke(
            Rect::from_min_size(c + vec2(dx, dy), vec2(4.5, 4.5)),
            1.0,
            st,
        );
    }
}

fn draw_kpi_file_icon(p: &Painter, tile: Rect, col: Color32) {
    draw_file_icon(p, tile, col);
}

fn draw_kpi_disk_icon(p: &Painter, tile: Rect, col: Color32) {
    let st = Stroke::new(1.4, col);
    let c = tile.center();
    p.line_segment([c + vec2(-7.0, -4.0), c + vec2(-7.0, 4.0)], st);
    p.line_segment([c + vec2(7.0, -4.0), c + vec2(7.0, 4.0)], st);
    // top/bottom arcs
    p.line_segment([c + vec2(-7.0, -4.0), c + vec2(7.0, -4.0)], st);
    p.line_segment([c + vec2(-7.0, 4.0), c + vec2(7.0, 4.0)], st);
    p.circle_filled(c + vec2(4.0, 0.0), 1.2, col);
}

fn draw_kpi_items_icon(p: &Painter, tile: Rect, col: Color32) {
    let st = Stroke::new(1.4, col);
    let c = tile.center();
    for dy in [-4.0, 0.0, 4.0] {
        p.rect_stroke(
            Rect::from_center_size(c + vec2(0.0, dy), vec2(14.0, 4.0)),
            1.5,
            st,
        );
    }
}

fn draw_kpi_shield_icon(p: &Painter, tile: Rect, col: Color32) {
    let st = Stroke::new(1.4, col);
    let c = tile.center();
    let pts = [
        c + vec2(-6.0, -6.0),
        c + vec2(6.0, -6.0),
        c + vec2(6.0, 0.0),
        c + vec2(0.0, 7.0),
        c + vec2(-6.0, 0.0),
    ];
    p.add(Shape::closed_line(pts.to_vec(), st));
}

fn format_modified_time(time: Option<SystemTime>) -> String {
    if let Some(t) = time {
        if let Ok(dur) = t.duration_since(SystemTime::UNIX_EPOCH) {
            let secs = dur.as_secs();
            let days = secs / 86400;
            let year = 1970 + days / 365;
            let day_of_yr = days % 365;
            let month = (day_of_yr / 30).clamp(1, 12);
            let day = (day_of_yr % 30) + 1;
            return format!("{:04}-{:02}-{:02}", year, month, day);
        }
    }
    "—".to_string()
}

fn format_item_number(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if i > 0 && (chars.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(*c);
    }
    out
}
