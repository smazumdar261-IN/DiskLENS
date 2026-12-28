use crate::manage::{CleanupTargetCategory, StorageManager};
use crate::models::format_size;
use crate::ui::modals::ModalManager;
use crate::ui::trash::{
    build_trash_data_from_categories, is_safe_cache_path, Details, Freed, Progress, TrashData,
    TrashEvent, TrashPage,
};
use crossbeam_channel::{Receiver, Sender};
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::SystemTime;

static NEON_CLEANUP_BIN_IMAGE: OnceLock<egui::ColorImage> = OnceLock::new();

pub fn get_neon_cleanup_bin_image() -> &'static egui::ColorImage {
    NEON_CLEANUP_BIN_IMAGE.get_or_init(|| {
        let bytes = include_bytes!("../../assets/neon_cleanup_bin.png");
        let mut image =
            image::load_from_memory(bytes).expect("Failed to decode neon cleanup bin asset");
        if image.width() > 2048 || image.height() > 2048 {
            image = image.resize(2048, 2048, image::imageops::FilterType::Triangle);
        }
        let size = [image.width() as usize, image.height() as usize];
        let rgba = image.to_rgba8();
        egui::ColorImage::from_rgba_unmultiplied(size, &rgba)
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SafeTrashFilter {
    #[default]
    All,
    AppCaches,
    BuildDev,
    PackageManager,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SafeTrashSort {
    #[default]
    SizeLargest,
    SizeSmallest,
    Name,
    Age,
}

pub enum DeleteMsg {
    Progress(Progress),
    Done(Freed),
}

pub struct SafeTrashViewState {
    pub page: TrashPage,
    pub data: TrashData,
    pub categories: Vec<CleanupTargetCategory>,
    pub expanded_categories: HashSet<String>,
    pub show_all_categories: HashSet<String>,
    pub active_filter: SafeTrashFilter,
    pub search_query: String,
    pub sort_option: SafeTrashSort,
    pub is_loaded: bool,
    pub is_loading: bool,
    pub is_cleaning: bool,
    pub cleanup_completed: bool,
    pub reclaimed_bytes: u64,
    pub just_reclaimed_bytes: u64,
    pub is_dry_run: bool,
    pub discovery_rx: Option<Receiver<Vec<CleanupTargetCategory>>>,
    pub expanded_category: Option<String>,
    pub details_rx: Option<Receiver<(String, Details)>>,
    details_tx: Sender<(String, Details)>,
    pub delete_rx: Option<Receiver<DeleteMsg>>,
    pub root_rx: Option<Receiver<bool>>,
    root_tx: Sender<bool>,
    pub cancel_flag: Arc<AtomicBool>,
}

impl Default for SafeTrashViewState {
    fn default() -> Self {
        let mut expanded_categories = HashSet::new();
        expanded_categories.insert("user-cache".to_string());

        let (details_tx, details_rx) = crossbeam_channel::unbounded();
        let (root_tx, root_rx) = crossbeam_channel::unbounded();

        Self {
            page: TrashPage::new(),
            data: TrashData::default(),
            categories: Vec::new(),
            expanded_categories,
            show_all_categories: HashSet::new(),
            active_filter: SafeTrashFilter::All,
            search_query: String::new(),
            sort_option: SafeTrashSort::SizeLargest,
            is_loaded: false,
            is_loading: false,
            is_cleaning: false,
            cleanup_completed: false,
            reclaimed_bytes: 0,
            just_reclaimed_bytes: 0,
            is_dry_run: false,
            discovery_rx: None,
            expanded_category: Some("user-cache".to_string()),
            details_rx: Some(details_rx),
            details_tx,
            delete_rx: None,
            root_rx: Some(root_rx),
            root_tx,
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl SafeTrashViewState {
    pub fn ensure_loaded(&mut self) {
        if !self.is_loaded && !self.is_loading {
            self.trigger_background_discovery();
        }
    }

    pub fn trigger_background_discovery(&mut self) {
        if self.is_loading {
            return;
        }
        self.is_loading = true;
        let (tx, rx) = crossbeam_channel::unbounded();
        self.discovery_rx = Some(rx);

        std::thread::spawn(move || {
            let categories = StorageManager::discover_cleanable_targets();
            let _ = tx.send(categories);
        });
    }

    pub fn poll_discovery(&mut self) {
        if let Some(rx) = &self.discovery_rx {
            if let Ok(categories) = rx.try_recv() {
                if !categories.is_empty() {
                    self.expanded_categories.insert(categories[0].id.clone());
                    self.expanded_category = Some(categories[0].id.clone());
                }
                let mut trash_data = build_trash_data_from_categories(&categories);
                trash_data.root_granted = self.data.root_granted;
                // Preserve loaded details
                for (k, v) in self.data.details.drain() {
                    trash_data.details.insert(k, v);
                }
                self.categories = categories;
                self.data = trash_data;
                self.is_loaded = true;
                self.is_loading = false;
                self.discovery_rx = None;
            }
        }
    }

    pub fn poll(&mut self) {
        self.poll_discovery();

        // Drain details channel
        if let Some(rx) = &self.details_rx {
            while let Ok((path, dt)) = rx.try_recv() {
                self.data.details.insert(path, dt);
            }
        }

        // Drain root elevation channel
        if let Some(rx) = &self.root_rx {
            while let Ok(granted) = rx.try_recv() {
                if granted {
                    self.data.root_granted = true;
                }
            }
        }

        // Drain delete progress channel
        if let Some(rx) = &self.delete_rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    DeleteMsg::Progress(pr) => {
                        if pr.freed > self.reclaimed_bytes {
                            let delta = pr.freed - self.reclaimed_bytes;
                            self.reclaimed_bytes = pr.freed;
                            self.just_reclaimed_bytes += delta;
                        }
                        self.data.deleting = Some(pr);
                    }
                    DeleteMsg::Done(fr) => {
                        if fr.bytes > self.reclaimed_bytes {
                            let delta = fr.bytes - self.reclaimed_bytes;
                            self.just_reclaimed_bytes += delta;
                        } else if fr.bytes > 0 && self.just_reclaimed_bytes == 0 {
                            self.just_reclaimed_bytes += fr.bytes;
                        }
                        self.reclaimed_bytes = fr.bytes;
                        self.cleanup_completed = true;
                        self.is_dry_run = false;
                        self.data.result = Some(fr);
                        self.data.deleting = None;
                        self.is_cleaning = false;
                        self.delete_rx = None;
                        self.refresh();
                        break;
                    }
                }
            }
        }
    }

    pub fn refresh(&mut self) {
        self.cleanup_completed = false;
        self.trigger_background_discovery();
    }

    pub fn spawn_details(&mut self, path: &str) {
        let p = path.to_owned();
        let tx = self.details_tx.clone();
        std::thread::spawn(move || {
            let dt = compute_details(&p);
            let _ = tx.send((p, dt));
        });
    }

    pub fn request_root(&mut self, modals: &mut ModalManager) {
        if self.data.root_granted {
            return;
        }
        let tx = self.root_tx.clone();
        std::thread::spawn(move || {
            let ok = std::process::Command::new("pkexec")
                .arg("true")
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            let _ = tx.send(ok);
        });
        modals.show_toast(
            "Requesting root authorization via pkexec…".to_string(),
            false,
        );
    }

    pub fn simulate_cleanup(&mut self, paths: Vec<String>, modals: &mut ModalManager) {
        let bytes: u64 = self
            .data
            .items
            .iter()
            .filter(|i| paths.contains(&i.path))
            .map(|i| i.bytes)
            .sum();
        self.is_dry_run = true;
        self.cleanup_completed = true;
        self.reclaimed_bytes = bytes;
        self.data.result = Some(Freed {
            bytes,
            count: paths.len(),
            failed: Vec::new(),
        });
        modals.show_toast(
            format!(
                "Dry-run simulation complete: {} eligible for safe removal",
                format_size(bytes)
            ),
            false,
        );
    }

    pub fn spawn_delete(&mut self, paths: Vec<String>, modals: &mut ModalManager) {
        let valid_paths: Vec<String> = paths
            .into_iter()
            .filter(|p| is_safe_cache_path(p))
            .collect();

        if valid_paths.is_empty() {
            modals.show_toast(
                "No eligible paths to delete (safety check rejected)".to_string(),
                true,
            );
            return;
        }

        let total = valid_paths.len();
        self.data.deleting = Some(Progress {
            done: 0,
            total,
            freed: 0,
            current: String::new(),
        });
        self.is_cleaning = true;
        self.cancel_flag.store(false, Ordering::Relaxed);

        let (tx, rx) = crossbeam_channel::unbounded();
        self.delete_rx = Some(rx);

        let cancel = self.cancel_flag.clone();
        let sizes: HashMap<String, u64> = self
            .data
            .items
            .iter()
            .map(|i| (i.path.clone(), i.bytes))
            .collect();

        std::thread::spawn(move || {
            let mut freed = 0u64;
            let mut failed = Vec::new();

            for (n, p) in valid_paths.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let _ = tx.send(DeleteMsg::Progress(Progress {
                    done: n,
                    total,
                    freed,
                    current: p.clone(),
                }));

                let res = if p.starts_with("/var/cache/apt") {
                    std::process::Command::new("pkexec")
                        .args(["apt-get", "clean"])
                        .status()
                        .map_err(|e| e.to_string())
                        .and_then(|s| {
                            if s.success() {
                                Ok(())
                            } else {
                                Err("apt-get clean failed".into())
                            }
                        })
                } else if p.starts_with("/var/cache/pacman") {
                    std::process::Command::new("pkexec")
                        .args(["pacman", "-Sc", "--noconfirm"])
                        .status()
                        .map_err(|e| e.to_string())
                        .and_then(|s| {
                            if s.success() {
                                Ok(())
                            } else {
                                Err("pacman -Sc failed".into())
                            }
                        })
                } else {
                    let path_obj = std::path::Path::new(p);
                    if path_obj.is_dir() {
                        std::fs::remove_dir_all(p).map_err(|e| e.to_string())
                    } else if path_obj.is_file() {
                        std::fs::remove_file(p).map_err(|e| e.to_string())
                    } else {
                        Ok(())
                    }
                };

                match res {
                    Ok(()) => {
                        freed += sizes.get(p).copied().unwrap_or(0);
                    }
                    Err(e) => {
                        failed.push((p.clone(), e));
                    }
                }
            }

            let done_count = valid_paths.len() - failed.len();
            let _ = tx.send(DeleteMsg::Done(Freed {
                bytes: freed,
                count: done_count,
                failed,
            }));
        });
    }

    pub fn handle_event(&mut self, ev: TrashEvent, modals: &mut ModalManager, ctx: &egui::Context) {
        match ev {
            TrashEvent::Reveal(p) => {
                let _ = open::that(&p);
            }
            TrashEvent::CopyPath(p) => {
                ctx.copy_text(p);
                modals.show_toast("Path copied to clipboard".to_string(), false);
            }
            TrashEvent::OpenTerminal(p) => {
                open_terminal(&p);
            }
            TrashEvent::LoadDetails(p) => {
                self.spawn_details(&p);
            }
            TrashEvent::ExcludedChanged(v) => {
                self.page.set_excluded(v);
            }
            TrashEvent::Preview(paths) => {
                self.simulate_cleanup(paths, modals);
            }
            TrashEvent::Delete(paths) => {
                self.spawn_delete(paths, modals);
            }
            TrashEvent::CancelDelete => {
                self.cancel_flag.store(true, Ordering::Relaxed);
                modals.show_toast("Cancelling deletion…".to_string(), false);
            }
            TrashEvent::UnlockRoot => {
                self.request_root(modals);
            }
            TrashEvent::Rescan => {
                self.refresh();
                modals.show_toast(
                    "Rescanning system and application caches…".to_string(),
                    false,
                );
            }
            TrashEvent::DismissResult => {
                self.data.result = None;
                self.cleanup_completed = false;
            }
        }
    }
}

fn compute_details(path_str: &str) -> Details {
    let p = std::path::Path::new(path_str);
    if !p.exists() {
        return Details::default();
    }

    let mut files = 0u64;
    let mut newest_mtime = SystemTime::UNIX_EPOCH;

    for entry in walkdir::WalkDir::new(p)
        .max_depth(5)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() {
            files += 1;
        }
        if let Ok(meta) = entry.metadata() {
            if let Ok(m) = meta.modified() {
                if m > newest_mtime {
                    newest_mtime = m;
                }
            }
        }
    }

    let modified_days = if let Ok(elapsed) = SystemTime::now().duration_since(newest_mtime) {
        (elapsed.as_secs() / 86400) as u32
    } else {
        0
    };

    let mut top = Vec::new();
    if let Ok(entries) = std::fs::read_dir(p) {
        for entry in entries.filter_map(|e| e.ok()) {
            if let Ok(ft) = entry.file_type() {
                if ft.is_dir() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    let size = StorageManager::calculate_dir_size(&entry.path());
                    if size > 0 {
                        top.push((name, size));
                    }
                }
            }
        }
    }
    top.sort_by(|a, b| b.1.cmp(&a.1));
    top.truncate(5);

    Details {
        files,
        modified_days,
        top,
    }
}

fn open_terminal(dir_path: &str) {
    let path = std::path::Path::new(dir_path);
    let workdir = if path.is_file() {
        path.parent().unwrap_or(path)
    } else {
        path
    };

    let terminals = [
        "x-terminal-emulator",
        "gnome-terminal",
        "alacritty",
        "konsole",
        "xfce4-terminal",
        "xterm",
    ];
    for term in &terminals {
        if std::process::Command::new(term)
            .current_dir(workdir)
            .spawn()
            .is_ok()
        {
            return;
        }
    }
}

pub fn render_safe_trash_view(
    ui: &mut egui::Ui,
    state: &mut SafeTrashViewState,
    modals: &mut ModalManager,
    _dark_mode: bool,
) {
    state.poll();
    if state.data.items.is_empty() && !state.categories.is_empty() {
        state.data = build_trash_data_from_categories(&state.categories);
    }
    if let Some(ev) = state.page.ui(ui, &state.data) {
        state.handle_event(ev, modals, ui.ctx());
    }
}
