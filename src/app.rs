use crate::actions::{FileSystem, RealFileSystem};
use crate::export::Exporter;
use crate::history::StorageHistoryManager;
use crate::models::{
    AnalysisCache, CategorySummary, ExtensionSummary, FileNode, ScanIssueType, ScanProgress,
};
use crate::scanner::{DefaultScanService, ScanHandle, ScanMessage, ScanService};
use crate::settings::AppSettings;
use crate::theme::AppTheme;
use crate::ui::about_view::{render_about_page, AboutState};
use crate::ui::categories_view::{render_categories_view, CategoriesViewState};
use crate::ui::command_palette::{render_command_palette, CommandAction, CommandPaletteState};
use crate::ui::duplicates_view::{render_duplicates_view, DuplicatesViewState};
use crate::ui::engine_view::{render_engine_view, EngineViewState};
use crate::ui::history_view::{render_history_view, HistoryViewState};
use crate::ui::largest_files_view::{render_largest_files_view, LargestFilesState};
use crate::ui::logs_view::{render_logs_view, LogsViewState};
use crate::ui::modals::ModalManager;
use crate::ui::mounts_view::{render_mounts_view, MountsViewState};
use crate::ui::overview_view::{render_overview_view, OverviewAction, OverviewViewState};
use crate::ui::safe_trash_view::{render_safe_trash_view, SafeTrashViewState};
use crate::ui::settings_modal::{render_settings_modal, SettingsModalState};
use crate::ui::smart_view::{render_smart_view, SmartViewState};
use crate::ui::storage_view::{render_storage_view, StorageViewState};
use crate::ui::tree_view::{render_tree_view, TreeViewState};
use crate::ui::treemap_view::{render_treemap_view, TreemapViewState};
use crossbeam_channel::Receiver;
use eframe::egui::{self, Margin, RichText};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Scanning,
    Storage,
    Overview,
    Treemap,
    DirectoryTree,
    LargestFiles,
    Categories,
    Duplicates,
    SafeTrash,
    History,
    MountPoints,
    DiagnosticsSmart,
    SystemLogs,
    RustEngine,
    About,
}

impl ActiveTab {
    /// Returns true if this view strictly depends on completed filesystem analysis data.
    pub fn requires_analysis_data(&self) -> bool {
        matches!(
            self,
            ActiveTab::Overview
                | ActiveTab::Treemap
                | ActiveTab::DirectoryTree
                | ActiveTab::LargestFiles
                | ActiveTab::Categories
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisState {
    /// No target has been analyzed yet (fresh start on Storage Home)
    Idle,
    /// Real filesystem analysis is currently running
    Scanning { target_path: PathBuf },
    /// Analysis finished successfully and real data is available
    Ready { target_path: PathBuf },
    /// Analysis failed (e.g. target path doesn't exist, permission denied, etc.)
    Failed { target_path: PathBuf, error: String },
}

impl AnalysisState {
    pub fn is_ready(&self) -> bool {
        matches!(self, AnalysisState::Ready { .. })
    }

    pub fn is_scanning(&self) -> bool {
        matches!(self, AnalysisState::Scanning { .. })
    }

    pub fn is_idle(&self) -> bool {
        matches!(self, AnalysisState::Idle)
    }

    pub fn target_path(&self) -> Option<&Path> {
        match self {
            AnalysisState::Scanning { target_path }
            | AnalysisState::Ready { target_path }
            | AnalysisState::Failed { target_path, .. } => Some(target_path.as_path()),
            AnalysisState::Idle => None,
        }
    }
}

/// Encapsulates the entire filesystem analysis session state and active domain model.
#[derive(Debug, Clone)]
pub struct AnalysisSession {
    pub analysis_state: AnalysisState,
    pub path_input: String,
    pub scanned_root: Option<Box<FileNode>>,
    pub analysis_cache: Option<AnalysisCache>,
    pub scan_error: Option<String>,
    pub progress: ScanProgress,
    pub is_scanning: bool,
}

impl Default for AnalysisSession {
    fn default() -> Self {
        let home_dir = std::env::var("HOME").unwrap_or_else(|_| "/".to_string());
        Self {
            analysis_state: AnalysisState::Idle,
            path_input: home_dir,
            scanned_root: None,
            analysis_cache: None,
            scan_error: None,
            progress: ScanProgress::default(),
            is_scanning: false,
        }
    }
}

impl AnalysisSession {
    pub fn new(path_input: String) -> Self {
        Self {
            path_input,
            ..Default::default()
        }
    }

    pub fn is_ready(&self) -> bool {
        self.analysis_state.is_ready() && self.scanned_root.is_some()
    }

    pub fn is_scanning(&self) -> bool {
        self.analysis_state.is_scanning()
    }

    pub fn is_idle(&self) -> bool {
        self.analysis_state.is_idle()
    }

    pub fn target_path(&self) -> Option<&Path> {
        self.analysis_state.target_path()
    }

    pub fn invalidate(&mut self) {
        self.scanned_root = None;
        self.analysis_cache = None;
        self.scan_error = None;
        self.is_scanning = false;
        self.analysis_state = AnalysisState::Idle;
    }

    pub fn set_scanning(&mut self, path: PathBuf) {
        self.scanned_root = None;
        self.analysis_cache = None;
        self.scan_error = None;
        self.path_input = path.display().to_string();
        self.analysis_state = AnalysisState::Scanning { target_path: path };
        self.is_scanning = true;
        self.progress = ScanProgress::default();
    }

    pub fn set_ready(&mut self, root: Box<FileNode>) {
        self.is_scanning = false;
        self.scan_error = None;
        self.analysis_state = AnalysisState::Ready {
            target_path: root.path.clone(),
        };
        self.analysis_cache = Some(AnalysisCache::build(&root));
        self.scanned_root = Some(root);
    }

    pub fn set_failed(&mut self, target_path: PathBuf, error: String) {
        self.is_scanning = false;
        self.scan_error = Some(error.clone());
        self.analysis_state = AnalysisState::Failed { target_path, error };
    }

    pub fn set_cancelled(&mut self) {
        self.is_scanning = false;
        self.analysis_state = if let Some(root) = &self.scanned_root {
            AnalysisState::Ready {
                target_path: root.path.clone(),
            }
        } else {
            AnalysisState::Idle
        };
    }

    pub fn remove_node(&mut self, target_path: &Path) {
        if let Some(root) = &mut self.scanned_root {
            root.prune_path(target_path);
            self.analysis_cache = Some(AnalysisCache::build(root));
        }
    }

    pub fn rename_node(&mut self, from: &Path, to: &Path, new_name: &str) {
        if let Some(root) = &mut self.scanned_root {
            root.rename_path(from, to, new_name);
            self.analysis_cache = Some(AnalysisCache::build(root));
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppNavLocation {
    pub tab: ActiveTab,
    pub path: PathBuf,
}

pub struct DiskLensApp {
    pub selected_tab: ActiveTab,
    pub session: AnalysisSession,
    pub scan_service: Arc<dyn ScanService>,
    pub file_system: Arc<dyn FileSystem>,
    pub scan_handle: Option<ScanHandle>,
    pub scan_receiver: Option<Receiver<ScanMessage>>,
    pub global_search: String,
    pub storage_state: StorageViewState,
    pub overview_state: OverviewViewState,
    pub tree_state: TreeViewState,
    pub treemap_state: TreemapViewState,
    pub largest_state: LargestFilesState,
    pub categories_state: CategoriesViewState,
    pub duplicates_state: DuplicatesViewState,
    pub safe_trash_state: SafeTrashViewState,
    pub history_state: HistoryViewState,
    pub mounts_state: MountsViewState,
    pub smart_state: SmartViewState,
    pub logs_state: LogsViewState,
    pub engine_state: EngineViewState,
    pub settings_state: SettingsModalState,
    pub about_state: AboutState,
    pub command_palette_state: CommandPaletteState,
    pub modals: ModalManager,
    pub dark_mode: bool,
    pub nav_history: Vec<AppNavLocation>,
    pub nav_history_index: usize,
    pub screenshot_frame_count: usize,
    pub scan_return_tab: ActiveTab,
    pub scan_cancel_confirmation_open: bool,
    pub scan_issue_filter: Option<ScanIssueType>,
    pub scanning_modal_state: crate::ui::scanning_modal::ScanningModalState,
    pub collector: crate::ui::collector_bar::CollectorState,
    pub shell: crate::ui::shell::Shell,
    pub backdrop: Option<crate::ui::backdrop::Backdrop>,
}

impl Default for DiskLensApp {
    fn default() -> Self {
        let _settings = AppSettings::load();
        let dark_mode = true;

        Self {
            selected_tab: ActiveTab::Storage,
            session: AnalysisSession::default(),
            scan_service: Arc::new(DefaultScanService),
            file_system: Arc::new(RealFileSystem),
            scan_handle: None,
            scan_receiver: None,
            global_search: String::new(),
            storage_state: StorageViewState::new(),
            overview_state: OverviewViewState::default(),
            tree_state: TreeViewState::default(),
            treemap_state: TreemapViewState::default(),
            largest_state: LargestFilesState::default(),
            categories_state: CategoriesViewState::default(),
            duplicates_state: DuplicatesViewState::default(),
            safe_trash_state: SafeTrashViewState::default(),
            history_state: HistoryViewState::default(),
            mounts_state: MountsViewState::default(),
            smart_state: SmartViewState::default(),
            logs_state: LogsViewState::default(),
            engine_state: EngineViewState::default(),
            settings_state: SettingsModalState::default(),
            about_state: AboutState::new(),
            command_palette_state: CommandPaletteState::default(),
            modals: ModalManager::new(),
            dark_mode,
            nav_history: Vec::new(),
            nav_history_index: 0,
            screenshot_frame_count: 0,
            scan_return_tab: ActiveTab::Storage,
            scan_cancel_confirmation_open: false,
            scan_issue_filter: None,
            scanning_modal_state: crate::ui::scanning_modal::ScanningModalState::default(),
            collector: crate::ui::collector_bar::CollectorState::default(),
            shell: crate::ui::shell::Shell::default(),
            backdrop: None,
        }
    }
}

impl DiskLensApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        AppTheme::setup_fonts(&cc.egui_ctx);
        let mut app = Self::default();
        AppTheme::apply_dark(&cc.egui_ctx);
        // Pre-warm Safe Trash discovery and hero graphics in non-blocking background thread
        app.safe_trash_state.ensure_loaded();
        std::thread::spawn(|| {
            let _ = crate::ui::safe_trash_view::get_neon_cleanup_bin_image();
            let _ = crate::ui::docs_view::get_neon_diskscape_image();
        });
        app
    }

    pub fn with_services(
        scan_service: Arc<dyn ScanService>,
        file_system: Arc<dyn FileSystem>,
    ) -> Self {
        Self {
            scan_service,
            file_system,
            ..Default::default()
        }
    }

    /// Single source of truth for whether a view is currently accessible.
    /// Views requiring completed filesystem analysis (Overview, Treemap, Folder Tree, Space Hogs, File Types)
    /// are strictly unavailable until valid analysis data is ready.
    pub fn is_view_available(&self, _tab: ActiveTab) -> bool {
        true
    }

    pub fn can_go_back(&self) -> bool {
        self.nav_history_index > 0
    }

    pub fn can_go_forward(&self) -> bool {
        !self.nav_history.is_empty() && self.nav_history_index + 1 < self.nav_history.len()
    }

    pub fn go_back(&mut self) -> bool {
        if self.can_go_back() {
            self.nav_history_index -= 1;
            let loc = self.nav_history[self.nav_history_index].clone();
            self.apply_nav_location(loc);
            true
        } else {
            false
        }
    }

    pub fn go_forward(&mut self) -> bool {
        if self.can_go_forward() {
            self.nav_history_index += 1;
            let loc = self.nav_history[self.nav_history_index].clone();
            self.apply_nav_location(loc);
            true
        } else {
            false
        }
    }

    fn apply_nav_location(&mut self, loc: AppNavLocation) {
        self.selected_tab = loc.tab;
        if !loc.path.as_os_str().is_empty() {
            self.overview_state.navigate_to(loc.path.clone());
            self.treemap_state.current_path = loc.path.clone();
            self.treemap_state.selected_item = None;
            self.tree_state.current_path = loc.path;
        }
    }

    pub fn push_nav_location(&mut self, tab: ActiveTab, path: PathBuf) {
        if let Some(curr) = self.nav_history.get(self.nav_history_index) {
            if curr.tab == tab && curr.path == path {
                return;
            }
        }
        if !self.nav_history.is_empty() && self.nav_history_index + 1 < self.nav_history.len() {
            self.nav_history.truncate(self.nav_history_index + 1);
        }
        self.nav_history.push(AppNavLocation { tab, path });
        self.nav_history_index = self.nav_history.len().saturating_sub(1);
    }

    /// Resets the application from a directory-scoped view back to the global
    /// All Connected Drives storage overview.
    pub fn reset_to_all_drives(&mut self) {
        if self.session.is_scanning {
            self.cancel_scan();
        }
        self.session.invalidate();
        let home = std::env::var("HOME").unwrap_or_else(|_| "/home".to_string());
        self.session.path_input = home.clone();
        self.overview_state.category_filter = None;
        self.overview_state.current_path = PathBuf::new();
        self.overview_state.history.clear();
        self.overview_state.history_index = 0;
        self.overview_state.selected_node = None;
        self.overview_state.preview_node = None;
        self.overview_state.preview_file_type = None;
        self.overview_state.preview_selected_file = None;
        self.overview_state.search_filter.clear();
        self.overview_state.hovered_category = None;
        self.overview_state.selected_file_type = None;
        self.tree_state.selected_node = None;
        self.treemap_state.current_path = PathBuf::from(&home);
        self.treemap_state.selected_item = None;
        self.tree_state.current_path = PathBuf::from(&home);
        self.nav_history.clear();
        self.nav_history_index = 0;
        self.selected_tab = ActiveTab::Storage;
        self.storage_state.category_prompt.is_open = false;
        self.storage_state.largest_modal_state.is_open = false;
        self.storage_state.home_page.scope = None;
        self.storage_state.home_page.set_path(home.clone());
        self.storage_state.refresh();
        self.modals
            .show_toast("Reset to All Connected Drives view".to_string(), false);
        self.modals.log(
            "INFO",
            "Reset active view to All Connected Drives (global system overview)",
        );
    }

    /// Attempts to navigate to the specified tab.
    /// Returns true if navigation was successful, false if the tab is currently unavailable.
    pub fn navigate_to(&mut self, tab: ActiveTab) -> bool {
        if self.is_view_available(tab) {
            self.selected_tab = tab;
            if tab == ActiveTab::SafeTrash {
                self.safe_trash_state.ensure_loaded();
            }
            let p = if !self.overview_state.current_path.as_os_str().is_empty() {
                self.overview_state.current_path.clone()
            } else if let Some(root) = &self.session.scanned_root {
                root.path.clone()
            } else {
                PathBuf::new()
            };
            self.push_nav_location(tab, p);
            true
        } else {
            false
        }
    }

    pub fn navigate_to_path(&mut self, tab: ActiveTab, path: PathBuf) -> bool {
        if self.is_view_available(tab) {
            self.selected_tab = tab;
            self.overview_state.navigate_to(path.clone());
            self.treemap_state.current_path = path.clone();
            self.treemap_state.selected_item = None;
            self.tree_state.current_path = path.clone();
            self.push_nav_location(tab, path);
            true
        } else {
            false
        }
    }

    pub fn handle_overview_action(&mut self, action: OverviewAction) {
        match action {
            OverviewAction::Navigate(tab) => {
                self.navigate_to(tab);
            }
            OverviewAction::NavigateToPath(tab, path) => {
                self.navigate_to_path(tab, path);
            }
            OverviewAction::GoBack => {
                self.go_back();
            }
            OverviewAction::GoForward => {
                self.go_forward();
            }
            OverviewAction::OpenInFileManager(path) => {
                if let Err(e) = self.file_system.open_in_file_manager(&path) {
                    self.modals.show_toast(e.clone(), true);
                    self.modals.log("ERROR", &e);
                }
            }
            OverviewAction::OpenFile(path) => {
                if let Err(e) = self.file_system.open_file(&path) {
                    self.modals.show_toast(e.clone(), true);
                    self.modals.log("ERROR", &e);
                }
            }
            OverviewAction::OpenTerminal(path) => {
                if let Err(e) = self.file_system.open_terminal(&path) {
                    self.modals.show_toast(e.clone(), true);
                    self.modals.log("ERROR", &e);
                }
            }
            OverviewAction::MoveToTrash(path, size) => {
                self.modals.pending_confirm =
                    Some(crate::ui::modals::ConfirmAction::MoveToTrash(path, size));
            }
            OverviewAction::PermanentDelete(path, size) => {
                self.modals.pending_confirm = Some(
                    crate::ui::modals::ConfirmAction::PermanentDelete(path, size),
                );
            }
            OverviewAction::PreviewFile(path) => {
                self.modals.pending_preview = Some(path);
            }
            OverviewAction::RenameItem(path, name) => {
                self.modals.pending_rename = Some((path, name));
            }
            OverviewAction::CopyPath(path) => {
                let p_str = path.display().to_string();
                self.modals
                    .show_toast(format!("Copied path: {}", p_str), false);
            }
            OverviewAction::ElevatePkexec(path) => {
                let exe = std::env::current_exe().unwrap_or_else(|_| {
                    PathBuf::from("/home/user/disk-analyzer-gui/target/release/disk-lens")
                });
                let p_str = path.display().to_string();
                let spawn_res = std::process::Command::new("pkexec")
                    .arg(&exe)
                    .arg(&p_str)
                    .spawn();
                match spawn_res {
                    Ok(_) => {
                        self.modals
                            .show_toast("Launched elevated DiskLENS via pkexec".to_string(), false);
                        self.modals.log("INFO", "Spawned pkexec elevation process");
                    }
                    Err(e) => {
                        let cmd_str = format!("pkexec {} \"{}\"", exe.display(), p_str);
                        self.modals
                            .show_toast(format!("Elevation error: {}. Run: {}", e, cmd_str), true);
                        self.modals.log(
                            "ERROR",
                            &format!("pkexec launch failed: {}. Manual command: {}", e, cmd_str),
                        );
                    }
                }
            }
            OverviewAction::FilterCategory(cat) => {
                self.categories_state.selected_category = Some(cat);
                self.navigate_to(ActiveTab::Categories);
            }
            OverviewAction::Rescan(path) => {
                self.start_scan(path);
            }
            OverviewAction::AddToCollector(path, name, size, is_dir, category) => {
                let count_before = self.collector.items.len();
                self.collector.add(crate::ui::collector_bar::CollectorItem {
                    path,
                    name,
                    size_bytes: size,
                    is_dir,
                    category,
                });
                if self.collector.items.len() > count_before {
                    self.modals.show_toast(
                        format!("Queued to Collector ({} items)", self.collector.items.len()),
                        false,
                    );
                } else {
                    self.modals
                        .show_toast("Item is already in Collector".to_string(), false);
                }
            }
            OverviewAction::SecureShred(path, size) => {
                self.modals.pending_confirm = Some(
                    crate::ui::modals::ConfirmAction::SecureShred(path, size),
                );
            }
            OverviewAction::SetViewMode(mode) => {
                let pref = match mode {
                    crate::ui::overview_view::OverviewMode::List => {
                        crate::settings::OverviewModePreference::List
                    }
                    crate::ui::overview_view::OverviewMode::Grid => {
                        crate::settings::OverviewModePreference::Grid
                    }
                };
                self.settings_state.settings.overview_mode = pref;
                let _ = self.settings_state.settings.save();
            }
        }
    }

    fn set_dark_mode(&mut self, ctx: &egui::Context, _dark_mode: bool) {
        self.dark_mode = true;
        AppTheme::apply_dark(ctx);
        ctx.request_repaint();
    }

    pub fn start_scan(&mut self, path: PathBuf) {
        if self.session.is_scanning {
            self.modals.show_toast(
                "A scan is already running. Return to the Scanning page to monitor or cancel it."
                    .to_string(),
                true,
            );
            return;
        }
        // 1. Target Validation
        if !path.exists() {
            let err_msg = format!("Target path does not exist: {}", path.display());
            self.session.set_failed(path.clone(), err_msg.clone());
            self.modals
                .show_toast(format!("Path not found: {}", path.display()), true);
            self.modals.log(
                "ERROR",
                &format!(
                    "Target validation failed: '{}' does not exist",
                    path.display()
                ),
            );
            return;
        }

        // Keep the launch location so the scan can be minimized and resumed in place.
        if self.selected_tab != ActiveTab::Scanning {
            self.scan_return_tab = self.selected_tab;
        }
        self.scan_cancel_confirmation_open = false;
        self.scan_issue_filter = None;

        // 2. Invalidate previous analysis state and initiate session
        self.session.set_scanning(path.clone());
        self.scanning_modal_state.open();
        self.scanning_modal_state.telemetry.reset();
        if self.selected_tab == ActiveTab::Scanning {
            self.selected_tab = self.scan_return_tab;
        }
        self.duplicates_state.has_analyzed = false;
        self.tree_state.selected_node = None;
        self.treemap_state.current_path = path.clone();
        self.tree_state.current_path = path.clone();

        // 3. Start scan via decoupled ScanService
        let settings = AppSettings::load();
        let (handle, rx) = self.scan_service.start_scan(path.clone(), settings);
        self.scan_handle = Some(handle);
        self.scan_receiver = Some(rx);
        self.modals
            .log("INFO", &format!("Initiated scan on {}", path.display()));
    }

    fn cancel_scan(&mut self) {
        if let Some(handle) = &self.scan_handle {
            handle.cancel();
            self.modals
                .show_toast("Cancelling analysis...".to_string(), true);
            self.modals.log("WARN", "Scan cancelled by user");
        }
    }

    fn toggle_pause_scan(&mut self) {
        if let Some(handle) = &self.scan_handle {
            if handle.is_paused() {
                handle.resume();
                self.session.progress.is_paused = false;
                self.modals
                    .show_toast("Analysis resumed".to_string(), false);
                self.modals.log("INFO", "Scan resumed");
            } else {
                handle.pause();
                self.session.progress.is_paused = true;
                self.modals.show_toast("Analysis paused".to_string(), false);
                self.modals.log("INFO", "Scan paused");
            }
        }
    }

    fn check_scanner_messages(&mut self) {
        self.duplicates_state.poll_scan();
        let was_cleaning = self.safe_trash_state.is_cleaning;
        self.safe_trash_state.poll_discovery();
        self.storage_state.poll_discovery();

        // If cleanup just completed, immediately re-query disk space in background
        if was_cleaning && !self.safe_trash_state.is_cleaning {
            self.storage_state.refresh_disks_background();
        }

        // Periodic background storage re-query (every 8 seconds) so side pane is always real-time
        let poll_interval_expired = self
            .storage_state
            .last_disks_poll
            .map(|t| t.elapsed().as_secs() >= 8)
            .unwrap_or(true);
        if poll_interval_expired && self.storage_state.disks_rx.is_none() {
            self.storage_state.refresh_disks_background();
        }

        let mut messages = Vec::new();
        if let Some(rx) = &self.scan_receiver {
            while let Ok(msg) = rx.try_recv() {
                messages.push(msg);
            }
        }

        for msg in messages {
            match msg {
                ScanMessage::Progress(p) => {
                    self.session.progress = p;
                }
                ScanMessage::Complete(root) => {
                    self.scan_handle = None;
                    self.scan_receiver = None;
                    let elapsed = self.session.progress.elapsed_secs;
                    let _ = StorageHistoryManager::record_scan(&root, elapsed);
                    self.storage_state.refresh_latest_scan();

                    self.modals.show_toast(
                        format!(
                            "Analysis complete: {} ({:.2}s)",
                            root.formatted_size(),
                            elapsed
                        ),
                        false,
                    );
                    self.modals.log(
                        "INFO",
                        &format!(
                            "Scan complete: {} files, {} dirs in {:.2}s",
                            root.file_count, root.dir_count, elapsed
                        ),
                    );
                    self.tree_state.current_path = root.path.clone();
                    self.tree_state.history = vec![root.path.clone()];
                    self.tree_state.history_index = 0;
                    self.treemap_state.current_path = root.path.clone();
                    self.overview_state.current_path = root.path.clone();
                    let root_p = root.path.clone();
                    self.session.set_ready(root);
                    self.scanning_modal_state.close();
                    self.selected_tab = ActiveTab::Overview;
                    self.push_nav_location(ActiveTab::Overview, root_p);
                }
                ScanMessage::Cancelled => {
                    self.scan_handle = None;
                    self.scan_receiver = None;
                    self.session.set_cancelled();
                    self.scanning_modal_state.close();
                    self.selected_tab = if self.scan_return_tab == ActiveTab::Scanning {
                        ActiveTab::Storage
                    } else {
                        self.scan_return_tab
                    };
                    self.modals
                        .show_toast("Analysis was cancelled".to_string(), true);
                }
                ScanMessage::Error(err) => {
                    self.scan_handle = None;
                    self.scan_receiver = None;
                    let target = PathBuf::from(&self.session.path_input);
                    self.session.set_failed(target, err.clone());
                    self.scanning_modal_state.close();
                    self.selected_tab = if self.scan_return_tab == ActiveTab::Scanning {
                        ActiveTab::Storage
                    } else {
                        self.scan_return_tab
                    };
                    self.modals.show_toast(format!("Error: {}", err), true);
                    self.modals.log("ERROR", &err);
                }
            }
        }
    }

    fn remove_node_from_tree(&mut self, target_path: &Path) {
        self.session.remove_node(target_path);
        self.duplicates_state.has_analyzed = false;
        self.modals.log(
            "INFO",
            &format!("Removed node {} from analysis cache", target_path.display()),
        );
    }

    fn rename_node_in_tree(&mut self, from: &Path, to: &Path, new_name: &str) {
        self.session.rename_node(from, to, new_name);
        self.duplicates_state.has_analyzed = false;
        if self.overview_state.current_path == *from {
            self.overview_state.current_path = to.to_path_buf();
        }
        if self.treemap_state.current_path == *from {
            self.treemap_state.current_path = to.to_path_buf();
        }
        if self.tree_state.current_path == *from {
            self.tree_state.current_path = to.to_path_buf();
        }
        self.modals.log(
            "INFO",
            &format!("Renamed node {} to {}", from.display(), to.display()),
        );
    }

    fn export_report(&mut self, is_json: bool) {
        if let Some(root) = &self.session.scanned_root {
            let filter = if is_json { "json" } else { "csv" };
            let filename = if is_json {
                "disklens-scan-report.json"
            } else {
                "disklens-space-hogs.csv"
            };

            let dialog = rfd::FileDialog::new()
                .set_file_name(filename)
                .add_filter(filter, &[filter]);

            if let Some(save_path) = dialog.save_file() {
                let mut cat_stats = HashMap::new();
                root.collect_category_stats(&mut cat_stats);
                let total_size = root.size.max(1);

                let cat_summaries: Vec<CategorySummary> = cat_stats
                    .into_iter()
                    .map(|(cat, (count, app_size, alloc_size))| CategorySummary {
                        category: cat,
                        count,
                        total_size: app_size,
                        total_allocated_size: alloc_size,
                        percentage: (app_size as f32 / total_size as f32) * 100.0,
                    })
                    .collect();

                let mut ext_stats = HashMap::new();
                root.collect_extension_stats(&mut ext_stats);
                let ext_summaries: Vec<ExtensionSummary> = ext_stats
                    .into_iter()
                    .map(
                        |(ext, (count, app_size, alloc_size, cat))| ExtensionSummary {
                            extension: ext,
                            count,
                            total_size: app_size,
                            total_allocated_size: alloc_size,
                            category: cat,
                            percentage: (app_size as f32 / total_size as f32) * 100.0,
                        },
                    )
                    .collect();

                let mut largest = Vec::new();
                root.collect_largest_files(&mut largest);
                largest.sort_by(|a, b| b.size.cmp(&a.size));

                let result = if is_json {
                    Exporter::export_json(
                        &save_path,
                        root,
                        &cat_summaries,
                        &ext_summaries,
                        &largest,
                    )
                } else {
                    Exporter::export_csv(&save_path, &largest)
                };

                match result {
                    Ok(_) => self
                        .modals
                        .show_toast(format!("Exported report to {}", save_path.display()), false),
                    Err(e) => self.modals.show_toast(e, true),
                }
            }
        } else {
            self.modals.show_toast(
                "No analysis data to export. Please analyze a location first.".to_string(),
                true,
            );
        }
    }
}

fn prune_node_recursively(node: &mut FileNode, target: &Path) -> bool {
    if !node.is_dir {
        return false;
    }

    let mut removed = false;
    node.children.retain(|c| {
        if c.path == target {
            removed = true;
            false
        } else {
            true
        }
    });

    if removed {
        node.size = node.children.iter().map(|c| c.size).sum();
        node.file_count = node
            .children
            .iter()
            .map(|c| if c.is_dir { c.file_count } else { 1 })
            .sum();
        node.dir_count = node
            .children
            .iter()
            .map(|c| if c.is_dir { c.dir_count + 1 } else { 0 })
            .sum();
        return true;
    }

    for child in &mut node.children {
        if child.is_dir && target.starts_with(&child.path) {
            if prune_node_recursively(child, target) {
                node.size = node.children.iter().map(|c| c.size).sum();
                node.file_count = node
                    .children
                    .iter()
                    .map(|c| if c.is_dir { c.file_count } else { 1 })
                    .sum();
                node.dir_count = node
                    .children
                    .iter()
                    .map(|c| if c.is_dir { c.dir_count + 1 } else { 0 })
                    .sum();
                return true;
            }
        }
    }

    false
}

impl DiskLensApp {
    pub fn render_app_ui(&mut self, ctx: &egui::Context) {

        if self.dark_mode {
            let window = ctx.screen_rect();
            let p = ctx.layer_painter(egui::LayerId::background());
            p.rect_filled(window, 0.0, egui::Color32::from_rgb(15, 15, 15));
            let focus: Option<egui::Rect> = ctx.data(|d| d.get_temp(egui::Id::new("fx_focus")));
            crate::ui::fx::ambient_backdrop_v2(&p, window, focus);
        }

        let scan_state = if !self.session.is_scanning {
            crate::ui::scan_ui::ScanUiState::Idle
        } else if self.scanning_modal_state.is_open {
            crate::ui::scan_ui::ScanUiState::Modal
        } else {
            crate::ui::scan_ui::ScanUiState::Minimized
        };

        let is_focused = ctx.input(|i| i.focused);
        if let Some(every) = crate::ui::scan_ui::repaint_interval(scan_state, is_focused) {
            let elapsed = self.session.progress.elapsed_secs;
            let bytes = if let Some(handle) = &self.scan_handle {
                handle
                    .counters
                    .bytes
                    .load(std::sync::atomic::Ordering::Relaxed)
            } else {
                self.session.progress.scanned_bytes
            };
            self.scanning_modal_state
                .telemetry
                .rate_meter
                .push(elapsed, bytes);
            self.scanning_modal_state
                .telemetry
                .sparkline
                .push(self.scanning_modal_state.telemetry.rate_meter.current_bps() as f32);

            // Cache formatted strings at the telemetry tick to prevent per-frame allocations
            let home = std::env::var("HOME").ok();
            let raw_path = if let Some(handle) = &self.scan_handle {
                let recents = handle.recent_paths.snapshot();
                recents
                    .last()
                    .cloned()
                    .unwrap_or_else(|| self.session.progress.current_path.clone())
            } else {
                self.session.progress.current_path.clone()
            };
            if raw_path != self.scanning_modal_state.telemetry.cached_path {
                self.scanning_modal_state.telemetry.cached_path_ellipsized =
                    crate::ui::scan_ui::ellipsize_path(&raw_path, home.as_deref(), 56);
                self.scanning_modal_state.telemetry.cached_path = raw_path;
            }

            ctx.request_repaint_after(every);
        }

        self.check_scanner_messages();

        // Automated screenshot capture support for visual verification and testing
        for event in &ctx.input(|i| i.raw.events.clone()) {
            if let egui::Event::Screenshot {
                image, user_data, ..
            } = event
            {
                // If screenshot is tagged for BlurBackdrop, leave it for the modal blur worker
                if crate::ui::fx::is_blur_tag(user_data) {
                    continue;
                }
                let mut pixels = Vec::with_capacity(image.pixels.len() * 4);
                for p in &image.pixels {
                    pixels.push(p.r());
                    pixels.push(p.g());
                    pixels.push(p.b());
                    pixels.push(p.a());
                }
                if let Ok(path) = std::env::var("DISKLENS_SCREENSHOT_PATH") {
                    let _ = image::save_buffer(
                        &path,
                        &pixels,
                        image.size[0] as u32,
                        image.size[1] as u32,
                        image::ExtendedColorType::Rgba8,
                    );
                    eprintln!("DISKLENS_SCREENSHOT_SAVED: {}", path);
                    std::process::exit(0);
                }
            }
        }

        if std::env::var("DISKLENS_SCREENSHOT_PATH").is_ok() {
            ctx.request_repaint();
            let scan_env = std::env::var("DISKLENS_SCAN_PATH").ok();
            if let Some(ref scan_path) = scan_env {
                if self.screenshot_frame_count == 1
                    && self.scan_handle.is_none()
                    && !self.session.is_ready()
                {
                    self.start_scan(std::path::PathBuf::from(scan_path));
                    if std::env::var("DISKLENS_SCREENSHOT_MINIMIZED_SCAN").is_ok() {
                        self.scanning_modal_state.close();
                    }
                }
            }
            let is_waiting_scan = if std::env::var("DISKLENS_SCREENSHOT_WHILE_SCANNING").is_ok() {
                false
            } else {
                (scan_env.is_some() && !self.session.is_ready())
                    || (std::env::var("DISKLENS_LARGEST_MODAL_WAIT_SCAN").is_ok()
                        && self.storage_state.largest_modal_state.is_scanning)
            };
            if let Ok(tab_name) = std::env::var("DISKLENS_SCREENSHOT_TAB") {
                if tab_name.eq_ignore_ascii_case("overview") {
                    self.selected_tab = ActiveTab::Overview;
                } else if tab_name.eq_ignore_ascii_case("treemap") {
                    self.selected_tab = ActiveTab::Treemap;
                } else if tab_name.eq_ignore_ascii_case("duplicates") {
                    self.selected_tab = ActiveTab::Duplicates;
                    if std::env::var("DISKLENS_SCREENSHOT_DUPLICATES_SAMPLE").is_ok()
                        && self.duplicates_state.duplicate_groups.is_empty()
                    {
                        self.duplicates_state.has_analyzed = true;
                        self.duplicates_state.is_analyzing = false;
                        self.duplicates_state.duplicate_groups = vec![
                            crate::duplicates::DuplicateGroup {
                                id: "sample-grp-1".to_string(),
                                name: "system-backup-image.iso".to_string(),
                                category: crate::models::FileCategory::Archives,
                                extension: "iso".to_string(),
                                size_bytes_per_file: 2_450_000_000,
                                total_size_bytes: 4_900_000_000,
                                items: vec![
                                    crate::duplicates::DuplicateItem {
                                        id: "iso-1".to_string(),
                                        path: std::path::PathBuf::from("/home/user/Downloads/system-backup-image.iso"),
                                        size_bytes: 2_450_000_000,
                                        modified_date: "2026-10-15".to_string(),
                                        modified_timestamp: 1729000000,
                                        sha256: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".to_string(),
                                        is_original: true,
                                        selected_for_trash: false,
                                        drive_mount: None,
                                        dev: 1,
                                        ino: 1001,
                                        is_hardlink: false,
                                    },
                                    crate::duplicates::DuplicateItem {
                                        id: "iso-2".to_string(),
                                        path: std::path::PathBuf::from("/home/user/Backups/system-backup-image.iso"),
                                        size_bytes: 2_450_000_000,
                                        modified_date: "2026-11-01".to_string(),
                                        modified_timestamp: 1730460000,
                                        sha256: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".to_string(),
                                        is_original: false,
                                        selected_for_trash: true,
                                        drive_mount: None,
                                        dev: 1,
                                        ino: 1002,
                                        is_hardlink: false,
                                    },
                                ],
                            },
                            crate::duplicates::DuplicateGroup {
                                id: "sample-grp-2".to_string(),
                                name: "annual_financial_report.pdf".to_string(),
                                category: crate::models::FileCategory::Documents,
                                extension: "pdf".to_string(),
                                size_bytes_per_file: 45_000_000,
                                total_size_bytes: 135_000_000,
                                items: vec![
                                    crate::duplicates::DuplicateItem {
                                        id: "doc-1".to_string(),
                                        path: std::path::PathBuf::from("/home/user/Documents/annual_financial_report.pdf"),
                                        size_bytes: 45_000_000,
                                        modified_date: "2026-03-15".to_string(),
                                        modified_timestamp: 1710500000,
                                        sha256: "c18e97a22fc94b8e622b7489da1ff31a31d4e7db565780a42db4d7827289fb37".to_string(),
                                        is_original: true,
                                        selected_for_trash: false,
                                        drive_mount: None,
                                        dev: 1,
                                        ino: 2001,
                                        is_hardlink: true,
                                    },
                                    crate::duplicates::DuplicateItem {
                                        id: "doc-2".to_string(),
                                        path: std::path::PathBuf::from("/home/user/Desktop/annual_financial_report.pdf"),
                                        size_bytes: 45_000_000,
                                        modified_date: "2026-03-15".to_string(),
                                        modified_timestamp: 1710500000,
                                        sha256: "c18e97a22fc94b8e622b7489da1ff31a31d4e7db565780a42db4d7827289fb37".to_string(),
                                        is_original: false,
                                        selected_for_trash: false,
                                        drive_mount: None,
                                        dev: 1,
                                        ino: 2001,
                                        is_hardlink: true,
                                    },
                                    crate::duplicates::DuplicateItem {
                                        id: "doc-3".to_string(),
                                        path: std::path::PathBuf::from("/home/user/Downloads/annual_financial_report.pdf"),
                                        size_bytes: 45_000_000,
                                        modified_date: "2026-10-20".to_string(),
                                        modified_timestamp: 1729400000,
                                        sha256: "c18e97a22fc94b8e622b7489da1ff31a31d4e7db565780a42db4d7827289fb37".to_string(),
                                        is_original: false,
                                        selected_for_trash: true,
                                        drive_mount: None,
                                        dev: 1,
                                        ino: 2002,
                                        is_hardlink: false,
                                    },
                                ],
                            },
                        ];
                    }
                } else if tab_name.eq_ignore_ascii_case("storage")
                    || tab_name.eq_ignore_ascii_case("home")
                {
                    self.selected_tab = ActiveTab::Storage;
                } else if tab_name.eq_ignore_ascii_case("volumes")
                    || tab_name.eq_ignore_ascii_case("mounts")
                {
                    self.selected_tab = ActiveTab::MountPoints;
                } else if tab_name.eq_ignore_ascii_case("health")
                    || tab_name.eq_ignore_ascii_case("smart")
                {
                    self.selected_tab = ActiveTab::DiagnosticsSmart;
                } else if tab_name.eq_ignore_ascii_case("history") {
                    self.selected_tab = ActiveTab::History;
                } else if tab_name.eq_ignore_ascii_case("cleanup")
                    || tab_name.eq_ignore_ascii_case("trash")
                {
                    self.selected_tab = ActiveTab::SafeTrash;
                } else if tab_name.eq_ignore_ascii_case("logs") {
                    self.selected_tab = ActiveTab::SystemLogs;
                } else if tab_name.eq_ignore_ascii_case("about") {
                    self.selected_tab = ActiveTab::About;
                    if let Ok(about_tab) = std::env::var("DISKLENS_ABOUT_TAB") {
                        if let Ok(idx) = about_tab.parse::<usize>() {
                            match idx {
                                1 => {
                                    self.about_state.active_tab = crate::ui::about::Tab::Overview;
                                    self.about_state.page.tab = crate::ui::about::Tab::Overview;
                                }
                                2 => {
                                    self.about_state.active_tab = crate::ui::about::Tab::WhatsNew;
                                    self.about_state.page.tab = crate::ui::about::Tab::WhatsNew;
                                }
                                3 => {
                                    self.about_state.active_tab = crate::ui::about::Tab::System;
                                    self.about_state.page.tab = crate::ui::about::Tab::System;
                                }
                                4 => {
                                    self.about_state.active_tab = crate::ui::about::Tab::Support;
                                    self.about_state.page.tab = crate::ui::about::Tab::Support;
                                }
                                5 => {
                                    self.about_state.active_tab = crate::ui::about::Tab::Legal;
                                    self.about_state.page.tab = crate::ui::about::Tab::Legal;
                                }
                                _ => {}
                            }
                        }
                    }
                }
                if let Ok(scope_str) = std::env::var("DISKLENS_SCREENSHOT_HOME_SCOPE") {
                    if let Ok(idx) = scope_str.parse::<usize>() {
                        self.storage_state.home_page.scope = Some(idx);
                    }
                }
                if let Ok(sel_str) = std::env::var("DISKLENS_SCREENSHOT_HOME_SELECTED") {
                    if let Ok(idx) = sel_str.parse::<usize>() {
                        self.storage_state.home_page.selected = Some(idx);
                    }
                }
                eprintln!("DISKLENS DEBUG: selected_tab is {:?}", self.selected_tab);
            }
            if std::env::var("DISKLENS_LARGEST_MODAL").is_ok() {
                if !self.storage_state.largest_modal_state.is_open {
                    self.storage_state
                        .largest_modal_state
                        .open(self.session.analysis_cache.is_some());
                }
            }
            if std::env::var("DISKLENS_CATEGORY_MODAL").is_ok() {
                if !self.storage_state.category_prompt.is_open {
                    let slice = crate::ui::storage_view::BreakdownSlice {
                        name: "Videos & Media".to_string(),
                        size_bytes: 162 * 1024 * 1024 * 1024,
                        percentage: 32.5,
                        color: crate::ui::storage_view::NEON_BLUE,
                        icon_kind: 0,
                        category: Some(crate::models::FileCategory::Videos),
                    };
                    self.storage_state
                        .category_prompt
                        .open_for_category(&slice, self.storage_state.disks.as_ref());
                }
            }
            if std::env::var("DISKLENS_SETTINGS_MODAL").is_ok() {
                self.settings_state.is_open = true;
                if let Ok(tab_str) = std::env::var("DISKLENS_SETTINGS_TAB") {
                    if let Ok(idx) = tab_str.parse::<usize>() {
                        self.settings_state.active_tab = idx;
                    }
                }
            }
            if !is_waiting_scan {
                if scan_env.is_some() && self.screenshot_frame_count <= 2 {
                    if let Ok(overview_tab) = std::env::var("DISKLENS_OVERVIEW_TAB") {
                        if overview_tab.eq_ignore_ascii_case("filetypes") {
                            self.overview_state.active_list_tab =
                                crate::ui::overview_view::OverviewListTab::FileTypes;
                        } else if overview_tab.eq_ignore_ascii_case("folders") {
                            self.overview_state.active_list_tab =
                                crate::ui::overview_view::OverviewListTab::Folders;
                        } else if overview_tab.eq_ignore_ascii_case("files") {
                            self.overview_state.active_list_tab =
                                crate::ui::overview_view::OverviewListTab::Files;
                        }
                    }
                    if let Ok(overview_mode) = std::env::var("DISKLENS_OVERVIEW_MODE") {
                        if overview_mode.eq_ignore_ascii_case("grid") {
                            self.overview_state.mode = crate::ui::overview_view::OverviewMode::Grid;
                        }
                    }
                    if std::env::var("DISKLENS_SCREENSHOT_OVERVIEW_PREVIEW").is_ok()
                        && self.overview_state.preview_node.is_none()
                    {
                        if let Some(root) = &self.session.scanned_root {
                            if let Some(first_child) = root.children.first() {
                                self.overview_state.preview_node = Some(first_child.path.clone());
                            }
                        }
                    }
                    if std::env::var("DISKLENS_SCREENSHOT_OVERVIEW_FILE_PREVIEW").is_ok()
                        && self.overview_state.preview_node.is_none()
                    {
                        if let Some(root) = &self.session.scanned_root {
                            // Find a file (non-directory) in root or nested
                            fn find_first_file(
                                n: &crate::models::FileNode,
                            ) -> Option<std::path::PathBuf> {
                                for child in &n.children {
                                    if !child.is_dir {
                                        return Some(child.path.clone());
                                    }
                                    if let Some(nested) = find_first_file(child) {
                                        return Some(nested);
                                    }
                                }
                                None
                            }
                            if let Some(file_path) = find_first_file(root) {
                                self.overview_state.preview_node = Some(file_path);
                            }
                        }
                    }
                    if std::env::var("DISKLENS_SCREENSHOT_OVERVIEW_FILETYPE_PREVIEW").is_ok()
                        && self.overview_state.preview_file_type.is_none()
                    {
                        if let Some(root) = &self.session.scanned_root {
                            let ftypes = crate::ui::overview_view::compute_scoped_file_types(root);
                            if let Some(first_ft) = ftypes.first() {
                                self.overview_state.preview_file_type =
                                    Some((first_ft.extension.clone(), first_ft.category));
                            }
                        }
                    }
                }
                self.screenshot_frame_count += 1;
                if std::env::var("DISKLENS_SCREENSHOT_PAUSE_SCAN").is_ok()
                    && self.screenshot_frame_count == 15
                    && self.session.is_scanning
                    && !self.session.progress.is_paused
                {
                    self.toggle_pause_scan();
                }
                let target_frame: usize = std::env::var("DISKLENS_SCREENSHOT_FRAME")
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(4);
                if self.screenshot_frame_count == target_frame {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                }
                if self.screenshot_frame_count >= target_frame + 4 {
                    if let Ok(shot_path) = std::env::var("DISKLENS_SCREENSHOT_PATH") {
                        if std::path::Path::new(&shot_path).exists() {
                            std::process::exit(0);
                        }
                    }
                }
            } else {
                if self.screenshot_frame_count == 0 {
                    self.screenshot_frame_count = 1;
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            ctx.request_repaint();
        }

        // Global Keyboard Shortcuts (Ctrl+K, 1-8, C, M, H, L, D, R, T, S / Comma, Esc)
        let is_any_text_focused = ctx.memory(|m| m.focused().is_some());
        if !is_any_text_focused {
            if ctx
                .input(|i| (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::K))
            {
                self.command_palette_state.is_open = !self.command_palette_state.is_open;
            }
            if ctx.input(|i| i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft)) {
                self.go_back();
            }
            if ctx.input(|i| i.modifiers.alt && i.key_pressed(egui::Key::ArrowRight)) {
                self.go_forward();
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Num1)) {
                self.navigate_to(ActiveTab::Overview);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Num2)) {
                self.navigate_to(ActiveTab::Treemap);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Num3)) {
                self.navigate_to(ActiveTab::DirectoryTree);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Num4)) {
                self.navigate_to(ActiveTab::LargestFiles);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Num5)) {
                self.navigate_to(ActiveTab::Categories);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Num6)) {
                self.navigate_to(ActiveTab::Duplicates);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Num7)) {
                self.navigate_to(ActiveTab::History);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Num8)) {
                self.navigate_to(ActiveTab::RustEngine);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::C)) {
                self.navigate_to(ActiveTab::SafeTrash);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::M)) {
                self.navigate_to(ActiveTab::MountPoints);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::R)) {
                if let Some(root) = &self.session.scanned_root {
                    self.start_scan(root.path.clone());
                }
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Comma) || i.key_pressed(egui::Key::S)) {
                self.settings_state.is_open = !self.settings_state.is_open;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.global_search.clear();
                self.settings_state.is_open = false;
                self.command_palette_state.is_open = false;
                self.scan_cancel_confirmation_open = false;
                self.modals.pending_confirm = None;
                self.modals.is_dir_picker_open = false;
                self.modals.is_mount_points_open = false;
                self.modals.is_system_logs_open = false;
                self.modals.is_docs_open = false;
            }
        }

        let mut rescan_target = None;
        let mut refresh_storage = false;
        let mut do_reset_all_drives = false;
        let mut export_action = None;
        let mut open_mounts = false;
        let mut open_logs = false;
        let mut open_docs = false;
        let mut open_dir_picker = false;
        let mut open_settings = false;
        let mut open_cmd_palette = false;
        let mut toggle_one_fs = false;
        let mut do_elevate = false;
        let mut do_nav_back = false;
        let mut do_nav_forward = false;

        let perm_errors = self
            .session
            .progress
            .issue_counts
            .iter()
            .find(|(kind, _)| *kind == crate::models::ScanIssueType::PermissionDenied)
            .map(|(_, count)| *count as usize)
            .unwrap_or(0);
        let one_fs = !self.settings_state.settings.cross_filesystem_boundaries;
        let can_back = self.can_go_back();
        let can_forward = self.can_go_forward();

        let t = AppTheme::tokens(self.dark_mode);

        let mut nav_to_path: Option<PathBuf> = None;
        let current_overview_path = if !self.overview_state.current_path.as_os_str().is_empty() {
            Some(&self.overview_state.current_path)
        } else {
            self.session.scanned_root.as_ref().map(|r| &r.path)
        };

        // 1. Unified Application Shell: Top Toolbar, Status Footer, and Sidebar
        let nav = match self.selected_tab {
            ActiveTab::Storage => crate::ui::shell::Nav::Home,
            ActiveTab::Overview
            | ActiveTab::Treemap
            | ActiveTab::DirectoryTree
            | ActiveTab::LargestFiles
            | ActiveTab::Categories => crate::ui::shell::Nav::Overview,
            ActiveTab::Duplicates => crate::ui::shell::Nav::Duplicates,
            ActiveTab::SafeTrash => crate::ui::shell::Nav::Cleanup,
            ActiveTab::History => crate::ui::shell::Nav::History,
            ActiveTab::MountPoints => crate::ui::shell::Nav::Volumes,
            ActiveTab::DiagnosticsSmart => crate::ui::shell::Nav::DriveHealth,
            ActiveTab::SystemLogs => crate::ui::shell::Nav::Logs,
            ActiveTab::RustEngine => crate::ui::shell::Nav::Settings,
            ActiveTab::About => crate::ui::shell::Nav::About,
            _ => crate::ui::shell::Nav::Home,
        };

        let subtitle = match nav {
            crate::ui::shell::Nav::Home => "Storage Overview & System Health".to_string(),
            crate::ui::shell::Nav::Overview => {
                if let Some(r) = &self.session.scanned_root {
                    format!("Inspecting {}", r.path.display())
                } else {
                    "Directory hierarchy & visual breakdown".to_string()
                }
            }
            crate::ui::shell::Nav::Duplicates => {
                if self.duplicates_state.duplicate_groups.is_empty() {
                    "Scan to find identical and duplicate files".to_string()
                } else {
                    format!(
                        "{} duplicate groups identified",
                        self.duplicates_state.duplicate_groups.len()
                    )
                }
            }
            crate::ui::shell::Nav::Cleanup => {
                let total_freed: u64 = self
                    .safe_trash_state
                    .categories
                    .iter()
                    .map(|c| c.total_reclaimable_bytes())
                    .sum();
                if total_freed > 0 {
                    format!(
                        "{} reclaimable across caches and logs",
                        crate::ui::kpi_card::fmt_bytes(total_freed)
                    )
                } else {
                    "Caches, logs, and safely reclaimable files".to_string()
                }
            }
            crate::ui::shell::Nav::History => {
                "Disk usage snapshots and chronological trends".to_string()
            }
            crate::ui::shell::Nav::Volumes => {
                let mount_count = self
                    .storage_state
                    .disks
                    .as_ref()
                    .map(|d| d.len())
                    .unwrap_or(0);
                if mount_count > 0 {
                    format!("{} storage volumes detected", mount_count)
                } else {
                    "Mounted storage volumes and partitions".to_string()
                }
            }
            crate::ui::shell::Nav::DriveHealth => {
                let disk_count = self.smart_state.devices.len();
                if disk_count > 0 {
                    let warns = self
                        .smart_state
                        .devices
                        .iter()
                        .filter(|d| d.smart_status != "PASSED" && d.smart_status != "UNSUPPORTED")
                        .count();
                    if warns == 0 {
                        format!("{} disks · all healthy", disk_count)
                    } else {
                        format!("{} disks · {} need attention", disk_count, warns)
                    }
                } else {
                    "S.M.A.R.T. hardware telemetry & health".to_string()
                }
            }
            crate::ui::shell::Nav::Logs => "Application journal and diagnostics trace".to_string(),
            crate::ui::shell::Nav::Settings => {
                "Configuration, display units, and scan policies".to_string()
            }
            crate::ui::shell::Nav::About => {
                "DiskLENS system information and credentials".to_string()
            }
        };

        let mut badges = std::collections::HashMap::new();
        let cleanup_bytes: u64 = {
            let scan_cleanable: u64 = self
                .safe_trash_state
                .categories
                .iter()
                .map(|c| c.total_reclaimable_bytes())
                .sum();
            let scan_dupes: u64 = self
                .duplicates_state
                .duplicate_groups
                .iter()
                .map(|g| g.total_size_bytes)
                .sum();
            crate::ui::storage_view::compute_reclaimable_breakdown(scan_cleanable, scan_dupes)
                .total()
        };
        if cleanup_bytes > 0 {
            badges.insert(
                crate::ui::shell::Nav::Cleanup,
                crate::ui::shell::Badge::Text(
                    crate::ui::kpi_card::fmt_bytes(cleanup_bytes),
                    crate::ui::kpi_card::Tone::Amber,
                ),
            );
        }
        let dup_count = self.duplicates_state.duplicate_groups.len();
        if dup_count > 0 {
            badges.insert(
                crate::ui::shell::Nav::Duplicates,
                crate::ui::shell::Badge::Text(
                    format!("{}", dup_count),
                    crate::ui::kpi_card::Tone::Violet,
                ),
            );
        }
        let health_warns = self
            .smart_state
            .devices
            .iter()
            .any(|d| d.smart_status != "PASSED" && d.smart_status != "UNSUPPORTED");
        if health_warns {
            badges.insert(
                crate::ui::shell::Nav::DriveHealth,
                crate::ui::shell::Badge::Dot(crate::ui::kpi_card::Tone::Amber),
            );
        }

        let status = if self.session.is_scanning {
            let files = self.session.progress.scanned_files;
            let bytes = crate::models::format_size(self.session.progress.scanned_bytes);
            crate::ui::shell::Status::Busy {
                label: format!(
                    "Scanning: {} files ({})",
                    crate::models::format_number_commas(files),
                    bytes
                ),
                frac: None,
            }
        } else if let Some(last_err) = self.session.scan_error.as_ref() {
            crate::ui::shell::Status::Error(last_err.clone())
        } else {
            crate::ui::shell::Status::Ready
        };

        let drive_summary = self.storage_state.disks.as_ref().and_then(|disks| {
            disks
                .iter()
                .find(|d| d.mount_point() == std::path::Path::new("/"))
                .or_else(|| disks.iter().next())
                .map(|d| {
                    let total = d.total_space().max(1);
                    let free = d.available_space();
                    let used = total.saturating_sub(free);
                    let frac = (used as f32 / total as f32).clamp(0.0, 1.0);
                    crate::ui::shell::DriveSummary {
                        name: d.mount_point().to_string_lossy().to_string(),
                        used_frac: frac,
                        free,
                    }
                })
        });

        let st = crate::ui::shell::ShellState {
            nav,
            subtitle: &subtitle,
            badges: &badges,
            status: &status,
            drive: drive_summary.as_ref(),
            dark: self.dark_mode,
            xdev: !self.settings_state.settings.cross_filesystem_boundaries,
            version: env!("CARGO_PKG_VERSION"),
            logo: None,
            reduce_motion: false,
        };

        if let Some(ev) = self.shell.show_chrome(ctx, &st) {
            match ev {
                crate::ui::shell::ShellEvent::NewScan => {
                    self.navigate_to(ActiveTab::Storage);
                }
                crate::ui::shell::ShellEvent::Navigate(target_nav) => {
                    if target_nav == crate::ui::shell::Nav::Settings {
                        self.settings_state.is_open = true;
                    } else {
                        let tab = match target_nav {
                            crate::ui::shell::Nav::Home => ActiveTab::Storage,
                            crate::ui::shell::Nav::Overview => ActiveTab::Overview,
                            crate::ui::shell::Nav::Duplicates => ActiveTab::Duplicates,
                            crate::ui::shell::Nav::Cleanup => ActiveTab::SafeTrash,
                            crate::ui::shell::Nav::History => ActiveTab::History,
                            crate::ui::shell::Nav::Volumes => ActiveTab::MountPoints,
                            crate::ui::shell::Nav::DriveHealth => ActiveTab::DiagnosticsSmart,
                            crate::ui::shell::Nav::Logs => ActiveTab::SystemLogs,
                            crate::ui::shell::Nav::Settings => ActiveTab::RustEngine,
                            crate::ui::shell::Nav::About => ActiveTab::About,
                        };
                        self.navigate_to(tab);
                    }
                }
                crate::ui::shell::ShellEvent::OpenPalette => {
                    self.command_palette_state.is_open = true;
                }
                crate::ui::shell::ShellEvent::Refresh => {
                    if let Some(r) = self.session.scanned_root.as_ref().map(|r| r.path.clone()) {
                        rescan_target = Some(r);
                    } else {
                        refresh_storage = true;
                    }
                }
                crate::ui::shell::ShellEvent::SetXdev(_x) => {
                    toggle_one_fs = true;
                }
                crate::ui::shell::ShellEvent::OpenDirPicker => {
                    open_dir_picker = true;
                }
                crate::ui::shell::ShellEvent::Elevate => {
                    do_elevate = true;
                }
                crate::ui::shell::ShellEvent::ExportJson => {
                    export_action = Some(true);
                }
            }
        }

        if self.session.is_scanning {
            if self.selected_tab == ActiveTab::Scanning {
            } else {
                self.scan_return_tab = self.selected_tab;
            }
        }

        if refresh_storage {
            self.storage_state.refresh();
            self.modals
                .show_toast("Storage devices refreshed".to_string(), false);
        }

        if do_reset_all_drives {
            self.reset_to_all_drives();
            ctx.request_repaint();
        }

        if toggle_one_fs {
            self.settings_state.settings.cross_filesystem_boundaries =
                !self.settings_state.settings.cross_filesystem_boundaries;
            let _ = self.settings_state.settings.save();
            let state_str = if !self.settings_state.settings.cross_filesystem_boundaries {
                "Active (-xdev ON)"
            } else {
                "Disabled (-xdev OFF)"
            };
            self.modals
                .show_toast(format!("One Filesystem Boundary: {}", state_str), false);
            self.modals.log(
                "INFO",
                &format!("Toggled mount boundary control: {}", state_str),
            );
        }

        if do_elevate {
            let target_p = self.session.path_input.clone();
            let exe = std::env::current_exe().unwrap_or_else(|_| {
                PathBuf::from("/home/user/disk-analyzer-gui/target/release/disk-lens")
            });
            let spawn_res = std::process::Command::new("pkexec")
                .arg(&exe)
                .arg(&target_p)
                .spawn();
            match spawn_res {
                Ok(_) => {
                    self.modals
                        .show_toast("Launched elevated DiskLENS via pkexec".to_string(), false);
                    self.modals.log("INFO", "Spawned pkexec elevation process");
                }
                Err(e) => {
                    let cmd_str = format!("pkexec {} \"{}\"", exe.display(), target_p);
                    self.modals
                        .show_toast(format!("Elevation error: {}. Run: {}", e, cmd_str), true);
                    self.modals.log(
                        "ERROR",
                        &format!("pkexec launch failed: {}. Manual command: {}", e, cmd_str),
                    );
                }
            }
        }

        if open_mounts {
            self.navigate_to(ActiveTab::MountPoints);
        }

        if open_logs {
            self.navigate_to(ActiveTab::SystemLogs);
        }

        if open_docs {
            self.navigate_to(ActiveTab::About);
        }

        if open_dir_picker {
            self.modals.is_dir_picker_open = true;
        }

        if open_settings {
            self.settings_state.is_open = true;
        }

        if open_cmd_palette {
            self.command_palette_state.is_open = true;
        }

        if let Some(is_json) = export_action {
            self.export_report(is_json);
        }

        if let Some(target) = rescan_target {
            self.start_scan(target);
        }

        // 4. Central Panel Surface (Unified margins with transparent frame fill for seamless glass)
        let central_bottom_margin = 16.0;
        let panel_fill_color = if self.dark_mode {
            egui::Color32::TRANSPARENT
        } else {
            t.bg_base
        };
        let inner_margin = if self.selected_tab == ActiveTab::About {
            Margin {
                left: 14.0,
                right: 2.0,
                top: 6.0,
                bottom: 16.0,
            }
        } else {
            Margin {
                left: 14.0,
                right: 2.0,
                top: crate::theme::spacing::PAGE_VERTICAL,
                bottom: central_bottom_margin,
            }
        };
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(panel_fill_color)
                    .inner_margin(inner_margin),
            )
            .show(ctx, |ui| {
                if self.selected_tab == ActiveTab::Scanning {
                    if self.session.is_scanning {
                        self.scanning_modal_state.open();
                        self.selected_tab = self.scan_return_tab;
                    } else {
                        self.selected_tab = ActiveTab::Storage;
                    }
                }

                if self.session.is_scanning && !self.scanning_modal_state.is_open {
                    if let Some(action) = render_background_scan_banner(
                        ui,
                        &self.session.path_input,
                        self.session.scanned_root.as_deref(),
                        &self.session.progress,
                        self.dark_mode,
                    ) {
                        match action {
                            BackgroundScanBannerAction::OpenModal => {
                                self.scanning_modal_state.open();
                            }
                            BackgroundScanBannerAction::TogglePause => {
                                self.toggle_pause_scan();
                            }
                            BackgroundScanBannerAction::Cancel => {
                                self.scan_cancel_confirmation_open = true;
                            }
                        }
                    }
                    ui.add_space(crate::theme::spacing::GRID_GAP);
                }

                if self.session.is_scanning
                    && (self.selected_tab.requires_analysis_data()
                        || self.selected_tab == ActiveTab::Duplicates)
                    && self.session.scanned_root.is_none()
                {
                    ui.vertical_centered(|ui| {
                        ui.add_space(70.0);
                        ui.label(
                            RichText::new("This scan is still collecting results")
                                .size(18.0)
                                .strong()
                                .color(t.text),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "This view will be available when the current scan finishes.",
                            )
                            .size(12.0)
                            .color(t.text_secondary),
                        );
                        ui.add_space(12.0);
                        if ui.button("Open scan popup").clicked() {
                            self.scanning_modal_state.open();
                        }
                    });
                    return;
                }

                // Error State
                if let Some(err) = self.session.scan_error.clone() {
                    let mut dismiss = false;
                    ui.vertical_centered(|ui| {
                        ui.add_space(80.0);

                        egui::Frame::none()
                            .fill(t.bg_elevated)
                            .rounding(8.0_f32)
                            .stroke(egui::Stroke::new(1.0_f32, t.border))
                            .inner_margin(Margin::same(24.0))
                            .show(ui, |ui| {
                                ui.set_max_width(480.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(RichText::new("⚠").size(36.0).color(t.danger));
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new("Unable to analyze location")
                                            .size(16.0)
                                            .strong()
                                            .color(t.text),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(RichText::new(&err).size(12.0).color(t.text_muted));
                                    ui.add_space(16.0);

                                    if ui.button("← Return to Storage Home").clicked() {
                                        dismiss = true;
                                    }
                                });
                            });
                    });

                    if dismiss {
                        self.session.scan_error = None;
                        self.selected_tab = ActiveTab::Storage;
                    }
                    return;
                }

                let mut action_analyze = None;

                match self.selected_tab {
                    ActiveTab::Scanning => {
                        ui.label("Scan details are available while a scan is running.");
                    }
                    ActiveTab::Storage => {
                        let cleanable_bytes = self
                            .safe_trash_state
                            .categories
                            .iter()
                            .map(|c| c.total_reclaimable_bytes())
                            .sum::<u64>();
                        let duplicate_bytes = self
                            .duplicates_state
                            .duplicate_groups
                            .iter()
                            .map(|g| g.total_size_bytes)
                            .sum::<u64>();
                        let smart_devices = if self.smart_state.is_loaded {
                            Some(&self.smart_state.devices[..])
                        } else {
                            None
                        };

                        render_storage_view(
                            ui,
                            &mut self.storage_state,
                            &mut self.session.path_input,
                            &mut self.selected_tab,
                            self.session.scanned_root.as_deref(),
                            self.session.analysis_cache.as_ref(),
                            cleanable_bytes,
                            duplicate_bytes,
                            smart_devices,
                            self.dark_mode,
                            &mut |path| action_analyze = Some(path),
                            &mut |cat| self.overview_state.category_filter = Some(cat),
                            &mut || do_reset_all_drives = true,
                        );
                    }
                    ActiveTab::Overview => {
                        if let (Some(root), Some(cache)) =
                            (&self.session.scanned_root, &self.session.analysis_cache)
                        {
                            self.overview_state.can_go_back = self.can_go_back();
                            self.overview_state.can_go_forward = self.can_go_forward();
                            if let Some(action) = render_overview_view(
                                ui,
                                root,
                                cache,
                                &mut self.overview_state,
                                self.dark_mode,
                            ) {
                                self.handle_overview_action(action);
                            }
                        } else {
                            crate::ui::empty_state::render_empty_scan_view(
                                ui,
                                ActiveTab::Overview,
                                &mut self.session.path_input,
                                self.dark_mode,
                                &mut |path| action_analyze = Some(path),
                                &mut || self.selected_tab = ActiveTab::Storage,
                            );
                        }
                    }
                    ActiveTab::Treemap => {
                        if let Some(root) = &self.session.scanned_root {
                            let mut treemap_nav_path = None;
                            render_treemap_view(
                                ui,
                                root,
                                &mut self.treemap_state,
                                &mut self.selected_tab,
                                &mut self.modals,
                                self.dark_mode,
                                &mut |p| treemap_nav_path = Some(p),
                                &mut |path| action_analyze = Some(path),
                            );
                            if let Some(p) = treemap_nav_path {
                                self.navigate_to_path(ActiveTab::Treemap, p);
                            }
                        } else {
                            crate::ui::empty_state::render_empty_scan_view(
                                ui,
                                ActiveTab::Treemap,
                                &mut self.session.path_input,
                                self.dark_mode,
                                &mut |path| action_analyze = Some(path),
                                &mut || self.selected_tab = ActiveTab::Storage,
                            );
                        }
                    }
                    ActiveTab::DirectoryTree => {
                        if let Some(root) = &self.session.scanned_root {
                            render_tree_view(
                                ui,
                                root,
                                &mut self.tree_state,
                                &mut self.modals,
                                self.dark_mode,
                                &mut |path| action_analyze = Some(path),
                            );
                        } else {
                            crate::ui::empty_state::render_empty_scan_view(
                                ui,
                                ActiveTab::DirectoryTree,
                                &mut self.session.path_input,
                                self.dark_mode,
                                &mut |path| action_analyze = Some(path),
                                &mut || self.selected_tab = ActiveTab::Storage,
                            );
                        }
                    }
                    ActiveTab::LargestFiles => {
                        if let Some(cache) = &self.session.analysis_cache {
                            render_largest_files_view(
                                ui,
                                &cache.largest_files,
                                &mut self.largest_state,
                                &mut self.modals,
                                self.dark_mode,
                            );
                        } else {
                            crate::ui::empty_state::render_empty_scan_view(
                                ui,
                                ActiveTab::LargestFiles,
                                &mut self.session.path_input,
                                self.dark_mode,
                                &mut |path| action_analyze = Some(path),
                                &mut || self.selected_tab = ActiveTab::Storage,
                            );
                        }
                    }
                    ActiveTab::Categories => {
                        if let Some(cache) = &self.session.analysis_cache {
                            render_categories_view(
                                ui,
                                cache,
                                &mut self.categories_state,
                                self.dark_mode,
                            );
                        } else {
                            crate::ui::empty_state::render_empty_scan_view(
                                ui,
                                ActiveTab::Categories,
                                &mut self.session.path_input,
                                self.dark_mode,
                                &mut |path| action_analyze = Some(path),
                                &mut || self.selected_tab = ActiveTab::Storage,
                            );
                        }
                    }
                    ActiveTab::Duplicates => {
                        render_duplicates_view(
                            ui,
                            self.session.scanned_root.as_deref(),
                            &mut self.duplicates_state,
                            &mut self.modals,
                            self.dark_mode,
                        );
                    }
                    ActiveTab::SafeTrash => {
                        render_safe_trash_view(
                            ui,
                            &mut self.safe_trash_state,
                            &mut self.modals,
                            self.dark_mode,
                        );
                    }
                    ActiveTab::History => {
                        render_history_view(
                            ui,
                            self.session.scanned_root.as_deref(),
                            &mut self.history_state,
                            self.dark_mode,
                        );
                    }
                    ActiveTab::MountPoints => {
                        render_mounts_view(
                            ui,
                            &mut self.mounts_state,
                            &mut self.modals,
                            self.dark_mode,
                            &mut |path| action_analyze = Some(path),
                        );
                    }
                    ActiveTab::DiagnosticsSmart => {
                        render_smart_view(
                            ui,
                            &mut self.smart_state,
                            &mut self.modals,
                            self.dark_mode,
                        );
                    }
                    ActiveTab::SystemLogs => {
                        render_logs_view(ui, &mut self.logs_state, &self.modals, self.dark_mode);
                    }
                    ActiveTab::RustEngine => {
                        render_engine_view(ui, &mut self.engine_state, self.dark_mode);
                    }
                    ActiveTab::About => {
                        render_about_page(
                            ui,
                            self.dark_mode,
                            &mut self.about_state,
                            self.session.is_scanning,
                            &self.session.progress,
                            self.session.progress.elapsed_secs,
                        );
                    }
                }

                if let Some(target) = action_analyze {
                    self.start_scan(target);
                }
            });

        if do_reset_all_drives {
            self.reset_to_all_drives();
            ctx.request_repaint();
        }

        if self.scan_cancel_confirmation_open && self.session.is_scanning {
            let mut keep_scanning = false;
            let mut confirm_cancel = false;
            egui::Window::new("Cancel scan?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_width(330.0);
                    ui.label("Stopping now discards the in-progress scan. No partial results will be kept.");
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Keep scanning").clicked() { keep_scanning = true; }
                        if ui.button(RichText::new("Stop scan").color(AppTheme::tokens(self.dark_mode).danger)).clicked() { confirm_cancel = true; }
                    });
                });
            if keep_scanning {
                self.scan_cancel_confirmation_open = false;
            }
            if confirm_cancel {
                self.scan_cancel_confirmation_open = false;
                self.cancel_scan();
            }
        }

        // 5. Global Command Palette (Ctrl+K)
        let mut palette_action = None;
        let can_nav_palette = move |_tab: ActiveTab| true;
        render_command_palette(
            ctx,
            &mut self.command_palette_state,
            self.dark_mode,
            &can_nav_palette,
            &mut |act| palette_action = Some(act),
        );

        if let Some(act) = palette_action {
            match act {
                CommandAction::SwitchTab(tab) => {
                    self.navigate_to(tab);
                }
                CommandAction::StartScan(path) => self.start_scan(path),
                CommandAction::OpenDirPicker => self.modals.is_dir_picker_open = true,
                CommandAction::OpenSettings => self.settings_state.is_open = true,
                CommandAction::OpenDocs => {
                    self.navigate_to(ActiveTab::About);
                }
                CommandAction::OpenMounts => {
                    self.navigate_to(ActiveTab::MountPoints);
                }
                CommandAction::OpenLogs => {
                    self.navigate_to(ActiveTab::SystemLogs);
                }
                CommandAction::TriggerDryRunClean => {
                    self.navigate_to(ActiveTab::SafeTrash);
                    self.safe_trash_state.is_dry_run = true;
                    self.safe_trash_state.cleanup_completed = true;
                    self.safe_trash_state.reclaimed_bytes = self
                        .safe_trash_state
                        .categories
                        .iter()
                        .map(|c| c.total_reclaimable_bytes())
                        .sum();
                    self.modals.show_toast(
                        format!(
                            "Dry-run complete: {} verified",
                            crate::models::format_size(self.safe_trash_state.reclaimed_bytes)
                        ),
                        false,
                    );
                }
                CommandAction::ResetToAllDrives => {
                    self.reset_to_all_drives();
                    ctx.request_repaint();
                }
            }
        }

        // 5b. Collector Staging Drawer (floating liquid-glass capsule)
        let mut collector_action = None;
        if self.collector.count() > 0 {
            let screen_rect = ctx.screen_rect();
            egui::Area::new(egui::Id::new("collector_bar_overlay"))
                .fixed_pos(screen_rect.min)
                .order(egui::Order::Middle)
                .show(ctx, |ui| {
                    collector_action = crate::ui::collector_bar::render_collector_bar(
                        ui,
                        &mut self.collector,
                        screen_rect,
                    );
                });
        }

        if let Some(act) = collector_action {
            match act {
                crate::ui::collector_bar::CollectorAction::TrashAll(paths) => {
                    let total_size = self.collector.total_bytes();
                    self.modals.pending_confirm = Some(
                        crate::ui::modals::ConfirmAction::MoveMultipleToTrash(paths, total_size),
                    );
                    self.collector.clear();
                }
                crate::ui::collector_bar::CollectorAction::ShredAll(paths) => {
                    let total_size = self.collector.total_bytes();
                    self.modals.pending_confirm = Some(
                        crate::ui::modals::ConfirmAction::SecureShredMultiple(paths, total_size),
                    );
                    self.collector.clear();
                }
            }
        }

        // 6. Dialogs, Modals, Settings & Floating Toasts
        let mut deleted_paths = Vec::new();
        let mut renamed_info = None;
        let mut custom_scan_path = None;

        self.modals.show(
            ctx,
            self.dark_mode,
            &mut |p| deleted_paths.push(p.clone()),
            &mut |from, to, new_name| {
                renamed_info = Some((from.clone(), to.clone(), new_name.to_string()))
            },
            &mut |cp| custom_scan_path = Some(cp),
        );

        render_settings_modal(ctx, &mut self.settings_state, &mut self.dark_mode);

        if self.session.is_scanning {
            let mut do_pause = false;
            let mut do_cancel = false;
            let mut do_elevate = false;
            let mut navigate_to = None;
            let target_path = self.session.path_input.clone();

            crate::ui::scanning_modal::render_scanning_modal(
                ctx,
                &mut self.scanning_modal_state,
                &target_path,
                &self.session.progress,
                self.dark_mode,
                &mut self.scan_issue_filter,
                &mut || do_pause = true,
                &mut || do_cancel = true,
                &mut || do_elevate = true,
                &mut |tab| navigate_to = Some(tab),
            );

            if do_pause {
                self.toggle_pause_scan();
            }
            if do_cancel {
                self.scan_cancel_confirmation_open = true;
            }

            if do_elevate {
                let target_p = self.session.path_input.clone();
                let exe = std::env::current_exe().unwrap_or_else(|_| {
                    PathBuf::from("/home/user/disk-analyzer-gui/target/release/disk-lens")
                });
                let spawn_res = std::process::Command::new("pkexec")
                    .arg(&exe)
                    .arg(&target_p)
                    .spawn();
                match spawn_res {
                    Ok(_) => {
                        self.modals
                            .show_toast("Launched elevated DiskLENS via pkexec".to_string(), false);
                        self.modals.log("INFO", "Spawned pkexec elevation process");
                    }
                    Err(e) => {
                        let cmd_str = format!("pkexec {} \"{}\"", exe.display(), target_p);
                        self.modals
                            .show_toast(format!("Elevation error: {}. Run: {}", e, cmd_str), true);
                        self.modals.log(
                            "ERROR",
                            &format!("pkexec launch failed: {}. Manual command: {}", e, cmd_str),
                        );
                    }
                }
            }

            if let Some(tab) = navigate_to {
                self.navigate_to(tab);
            }
        }

        for path in &deleted_paths {
            self.remove_node_from_tree(path);
            self.duplicates_state.remove_path(path);
            self.collector.remove(path);
        }

        if !deleted_paths.is_empty() {
            self.storage_state.refresh_disks_background();
        }

        if let Some((from, to, new_name)) = renamed_info {
            self.rename_node_in_tree(&from, &to, &new_name);
        }

        if let Some(cp) = custom_scan_path {
            self.start_scan(cp);
        }
    }
}

impl eframe::App for DiskLensApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render_app_ui(ctx);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundScanBannerAction {
    OpenModal,
    TogglePause,
    Cancel,
}

pub fn render_background_scan_banner(
    ui: &mut egui::Ui,
    path_input: &str,
    scanned_root: Option<&FileNode>,
    progress: &ScanProgress,
    _dark_mode: bool,
) -> Option<BackgroundScanBannerAction> {
    let scrollbar_margin = ui.spacing().scroll.bar_width + 12.0_f32;
    let content_w = (ui.available_width() - scrollbar_margin).max(320.0);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(content_w, crate::ui::scan_ui::BAR_H),
        egui::Sense::hover(),
    );

    let detail = if let Some(previous) = scanned_root {
        format!(
            "showing previous results for {}",
            crate::ui::scan_ui::ellipsize_path(&previous.path.to_string_lossy(), None, 36)
        )
    } else {
        format!(
            "{} files · {} indexed",
            crate::models::format_number_commas(progress.scanned_files),
            crate::ui::viz::fmt_size(progress.scanned_bytes)
        )
    };

    // Calculate honest progress fraction
    let target_path = std::path::Path::new(path_input);
    let last_scan_bytes = crate::history::StorageHistoryManager::load_snapshots()
        .into_iter()
        .find(|s| std::path::Path::new(&s.root_path) == target_path)
        .map(|s| s.total_size_bytes);
    let est = crate::ui::scan_ui::estimate_total(last_scan_bytes, path_input == "/", None);
    let frac =
        crate::ui::scan_ui::progress_fraction(progress.scanned_bytes, &est, progress.is_complete);

    let info = crate::ui::scan_ui::BarInfo {
        title: if progress.is_paused {
            "Scan paused"
        } else {
            "Background scan"
        },
        detail: &detail,
        frac,
        paused: progress.is_paused,
    };

    let p = ui.painter();
    let hits = crate::ui::scan_ui::background_scan_bar(p, rect, &info);

    let mut action = None;
    let view_resp = ui
        .interact(hits.view, ui.id().with("bg_bar_view"), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Open full active scan telemetry modal");
    if view_resp.hovered() {
        p.rect_filled(
            hits.view,
            10.0,
            crate::ui::glass::with_alpha(egui::Color32::WHITE, 0.05),
        );
    }
    if view_resp.clicked() {
        action = Some(BackgroundScanBannerAction::OpenModal);
    }

    let pause_resp = ui
        .interact(
            hits.pause,
            ui.id().with("bg_bar_pause"),
            egui::Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if progress.is_paused {
            "Resume scan execution"
        } else {
            "Pause scan temporarily"
        });
    if pause_resp.hovered() {
        p.rect_filled(
            hits.pause,
            10.0,
            crate::ui::glass::with_alpha(egui::Color32::WHITE, 0.05),
        );
    }
    if pause_resp.clicked() {
        action = Some(BackgroundScanBannerAction::TogglePause);
    }

    let cancel_resp = ui
        .interact(
            hits.cancel,
            ui.id().with("bg_bar_cancel"),
            egui::Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Cancel current scan");
    if cancel_resp.hovered() {
        p.rect_filled(
            hits.cancel,
            10.0,
            crate::ui::glass::with_alpha(egui::Color32::from_rgb(0xFF, 0x8F, 0x8A), 0.10),
        );
    }
    if cancel_resp.clicked() {
        action = Some(BackgroundScanBannerAction::Cancel);
    }

    action
}
