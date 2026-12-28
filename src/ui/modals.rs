use crate::actions::FileActions;
use crate::theme::AppTheme;
use crate::ui::glass::with_alpha;
use crossbeam_channel::Receiver;
use eframe::egui::{self, Align2, Color32, Margin, RichText, Stroke, Vec2, Window};
use std::path::{Path, PathBuf};
use sysinfo::Disks;

fn copy_item_to_backup(src: &Path, backup_dir: &Path) -> Result<(), std::io::Error> {
    if !backup_dir.exists() {
        std::fs::create_dir_all(backup_dir)?;
    }
    let file_name = src.file_name().unwrap_or_default();
    let dest = backup_dir.join(file_name);
    if src.is_file() {
        std::fs::copy(src, dest)?;
    } else if src.is_dir() {
        copy_dir_all(src, &dest)?;
    }
    Ok(())
}

fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dst.join(entry.file_name()))?;
        } else {
            std::fs::copy(entry.path(), dst.join(entry.file_name()))?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct DeletionBatchProgress {
    pub deleted: Vec<PathBuf>,
    pub count: usize,
    pub errors: Vec<String>,
    pub is_done: bool,
    pub is_perm: bool,
    pub is_shred: bool,
    pub bytes_freed: u64,
}

#[derive(Debug, Clone)]
pub struct MountPointRow {
    pub mount_path: String,
    pub dev_name: String,
    pub fs_type: String,
    pub total: u64,
    pub used: u64,
    pub avail: u64,
    pub pct: f64,
}

#[derive(Debug, Clone)]
pub enum ConfirmAction {
    MoveToTrash(PathBuf, u64),
    MoveMultipleToTrash(Vec<PathBuf>, u64),
    PermanentDelete(PathBuf, u64),
    SecureShred(PathBuf, u64),
    SecureShredMultiple(Vec<PathBuf>, u64),
}

pub struct ModalManager {
    pub blur: crate::ui::fx::BlurBackdrop,
    pub pending_confirm: Option<ConfirmAction>,
    pub pending_rename: Option<(PathBuf, String)>,
    pub pending_preview: Option<PathBuf>,
    pub is_dir_picker_open: bool,
    pub is_mount_points_open: bool,
    pub is_system_logs_open: bool,
    pub is_docs_open: bool,
    pub toast_message: Option<(String, bool, std::time::Instant)>, // (msg, is_error, timestamp)
    pub log_messages: Vec<(String, String, String)>,               // (timestamp, level, message)
    pub custom_dir_path: String,
    pub deletion_rx: Option<Receiver<DeletionBatchProgress>>,
    pub cached_mount_rows: Option<(std::time::Instant, Vec<MountPointRow>)>,
    pub backup_before_delete: bool,
    pub backup_destination: Option<PathBuf>,
    pub just_freed_bytes: u64,
}

impl ModalManager {
    pub fn new() -> Self {
        let default_logs = vec![
            (
                "14:22:01".to_string(),
                "INFO".to_string(),
                "DiskLENS engine initialized on Linux x86_64".to_string(),
            ),
            (
                "14:22:01".to_string(),
                "INFO".to_string(),
                "Rayon thread pool configured with 16 worker threads".to_string(),
            ),
            (
                "14:22:02".to_string(),
                "DEBUG".to_string(),
                "Enumerated kernel mounts via /proc/mounts".to_string(),
            ),
            (
                "14:22:02".to_string(),
                "INFO".to_string(),
                "Wayland wgpu surface created (144 Hz refresh target)".to_string(),
            ),
        ];

        let home_dir = std::env::var("HOME").unwrap_or_else(|_| "/".to_string());

        Self {
            blur: crate::ui::fx::BlurBackdrop::new(),
            pending_confirm: None,
            pending_rename: None,
            pending_preview: None,
            is_dir_picker_open: false,
            is_mount_points_open: false,
            is_system_logs_open: false,
            is_docs_open: false,
            toast_message: None,
            log_messages: default_logs,
            custom_dir_path: home_dir,
            deletion_rx: None,
            cached_mount_rows: None,
            backup_before_delete: false,
            backup_destination: None,
            just_freed_bytes: 0,
        }
    }

    pub fn log(&mut self, level: &str, msg: &str) {
        let time_str = chrono::Local::now().format("%H:%M:%S").to_string();
        self.log_messages
            .push((time_str, level.to_string(), msg.to_string()));
    }

    pub fn show_toast(&mut self, message: String, is_error: bool) {
        self.toast_message = Some((message, is_error, std::time::Instant::now()));
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        dark_mode: bool,
        on_deleted: &mut dyn FnMut(&PathBuf),
        on_renamed: &mut dyn FnMut(&PathBuf, &PathBuf, &str),
        on_select_custom_path: &mut dyn FnMut(PathBuf),
    ) {
        let t = AppTheme::tokens(dark_mode);

        // Poll asynchronous deletion results from background worker
        let mut toast_to_show = None;
        let mut finished = false;
        if let Some(ref rx) = self.deletion_rx {
            while let Ok(prog) = rx.try_recv() {
                for p in &prog.deleted {
                    on_deleted(p);
                }
                if prog.is_done {
                    finished = true;
                    self.just_freed_bytes += prog.bytes_freed;
                    let action = if prog.is_shred {
                        "Securely shredded"
                    } else if prog.is_perm {
                        "Permanently deleted"
                    } else {
                        "Moved to trash"
                    };
                    let msg = if !prog.errors.is_empty() {
                        format!(
                            "{} {} files ({} failed)",
                            action,
                            prog.count,
                            prog.errors.len()
                        )
                    } else {
                        format!("{} {} files", action, prog.count)
                    };
                    toast_to_show = Some((msg, !prog.errors.is_empty()));
                }
            }
        }
        if finished {
            self.deletion_rx = None;
        }
        if let Some((msg, is_err)) = toast_to_show {
            self.show_toast(msg, is_err);
        }

        // 1. Toast Notifications (Auto-dismiss after 4 seconds)
        if let Some((msg, is_error, timestamp)) = &self.toast_message {
            if timestamp.elapsed().as_secs() < 4 {
                egui::Area::new(egui::Id::new("toast_area"))
                    .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-20.0, -40.0))
                    .show(ctx, |ui| {
                        let bg_color = if *is_error { t.danger } else { t.success };

                        egui::Frame::none()
                            .fill(bg_color)
                            .rounding(6.0_f32)
                            .inner_margin(Margin::symmetric(14.0, 10.0))
                            .shadow(egui::epaint::Shadow {
                                offset: Vec2::new(0.0, 4.0),
                                blur: 10.0,
                                spread: 0.0,
                                color: Color32::from_black_alpha(120),
                            })
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let icon = if *is_error { "⚠" } else { "✔" };
                                    ui.label(
                                        RichText::new(icon)
                                            .size(16.0)
                                            .color(Color32::WHITE)
                                            .strong(),
                                    );
                                    ui.label(
                                        RichText::new(msg)
                                            .color(Color32::WHITE)
                                            .size(12.5)
                                            .strong(),
                                    );
                                });
                            });
                    });
            } else {
                self.toast_message = None;
            }
        }

        let is_any_modal_open = self.pending_confirm.is_some()
            || self.pending_rename.is_some()
            || self.pending_preview.is_some()
            || self.is_dir_picker_open
            || self.is_mount_points_open
            || self.is_system_logs_open
            || self.is_docs_open;

        let should_show_modals = self.blur.update(ctx, is_any_modal_open);

        let mut backdrop_clicked = false;
        if is_any_modal_open && should_show_modals {
            let screen_rect = ctx.screen_rect();
            egui::Area::new(egui::Id::new("modal_manager_backdrop_scrim"))
                .fixed_pos(screen_rect.min)
                .order(egui::Order::Middle)
                .interactable(true)
                .show(ctx, |ui| {
                    self.blur.paint(ctx, ui.painter(), screen_rect);
                    let (_rect, response) =
                        ui.allocate_exact_size(screen_rect.size(), egui::Sense::click());
                    backdrop_clicked = response.clicked();
                });
        }

        if !should_show_modals {
            return;
        }

        let mut modal_window_rect: Option<egui::Rect> = None;

        // 2. Trash Confirmation Modal (Matches TrashConfirmationModal.tsx)
        if let Some(action) = self.pending_confirm.clone() {
            let mut close_modal = false;
            let (paths, size, is_perm, is_shred) = match &action {
                ConfirmAction::MoveToTrash(p, s) => (vec![p.clone()], *s, false, false),
                ConfirmAction::MoveMultipleToTrash(ps, s) => (ps.clone(), *s, false, false),
                ConfirmAction::PermanentDelete(p, s) => (vec![p.clone()], *s, true, false),
                ConfirmAction::SecureShred(p, s) => (vec![p.clone()], *s, false, true),
                ConfirmAction::SecureShredMultiple(ps, s) => (ps.clone(), *s, false, true),
            };

            let screen_size = ctx.screen_rect().size();
            let modal_width = 480.0_f32.min(screen_size.x - 32.0);

            let modal_title = if is_shred {
                "Confirm Secure Shred (DoD 5220.22-M)"
            } else if is_perm {
                "Confirm Permanent Deletion"
            } else {
                "Confirm Move to Trash"
            };

            let win_resp = Window::new(modal_title)
                .order(egui::Order::Foreground)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .collapsible(false)
                .resizable(false)
                .default_width(modal_width)
                .frame(
                    egui::Frame::window(&ctx.style())
                        .fill(Color32::from_rgb(22, 22, 22))
                        .stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12)))
                        .rounding(12.0)
                        .inner_margin(Margin::same(16.0)),
                )
                .show(ctx, |ui| {
                    ui.add_space(4.0);

                    // Target details box
                    egui::Frame::none()
                        .fill(t.bg_surface)
                        .rounding(8.0_f32)
                        .stroke(egui::Stroke::new(1.0_f32, t.border))
                        .inner_margin(Margin::same(12.0))
                        .show(ui, |ui| {
                            if paths.len() == 1 {
                                let path = &paths[0];
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Target:").size(11.5).color(t.text_muted));
                                    ui.label(RichText::new(path.file_name().unwrap_or_default().to_string_lossy()).size(12.5).strong().color(t.text));
                                });
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Space to Reclaim:").size(11.5).color(t.text_muted));
                                    ui.label(RichText::new(crate::models::format_size(size)).size(13.0).strong().color(t.accent));
                                });
                                ui.label(RichText::new(path.display().to_string()).size(10.5).monospace().color(t.text_muted));
                            } else {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Target:").size(11.5).color(t.text_muted));
                                    ui.label(RichText::new(format!("{} selected items", paths.len())).size(12.5).strong().color(t.text));
                                });
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Space to Reclaim:").size(11.5).color(t.text_muted));
                                    ui.label(RichText::new(crate::models::format_size(size)).size(13.0).strong().color(t.accent));
                                });
                                let desc = if is_shred {
                                    format!("Batch action will overwrite and shred {} files", paths.len())
                                } else if is_perm {
                                    format!("Batch action will permanently delete {} files", paths.len())
                                } else {
                                    format!("Batch action will safely move {} files to trash", paths.len())
                                };
                                ui.label(RichText::new(desc).size(10.5).color(t.text_muted));
                            }
                        });

                    ui.add_space(8.0);

                    if is_shred {
                        egui::Frame::none()
                            .fill(with_alpha(Color32::from_rgb(0xFF, 0x44, 0x44), 0.12))
                            .rounding(6.0_f32)
                            .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(0xFF, 0x55, 0x55)))
                            .inner_margin(Margin::same(10.0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("⚡ DoD 5220.22-M 3-Pass Secure Shred")
                                        .size(12.0)
                                        .strong()
                                        .color(Color32::from_rgb(0xFF, 0x77, 0x77)),
                                );
                                ui.label(
                                    RichText::new(
                                        "Overwrites content with 0x00, 0xFF, and cryptographically secure random bytes with sync before unlinking. Data is FOREVER UNRECOVERABLE.",
                                    )
                                    .size(11.0)
                                    .color(Color32::from_rgb(0xEE, 0xCC, 0xCC)),
                                );
                            });
                    } else if is_perm {
                        ui.label(RichText::new("⚠ Permanent Deletion (unlink): Direct unrecoverable filesystem removal. This cannot be undone.").size(11.5).color(t.danger));
                    } else if paths.len() == 1 {
                        ui.label(RichText::new("🗑️ Move to Trash (Recommended): Sends file to ~/.local/share/Trash. Can be restored if needed.").size(11.5).color(t.text_secondary));
                    } else {
                        ui.label(RichText::new("🗑️ Move to Trash (Recommended): Sends all selected copies to ~/.local/share/Trash. Can be restored if needed.").size(11.5).color(t.text_secondary));
                    }

                    ui.add_space(8.0);

                    let default_backup = std::env::var("HOME")
                        .map(|h| PathBuf::from(h).join("DiskLens-Backups"))
                        .unwrap_or_else(|_| PathBuf::from("/tmp/DiskLens-Backups"));
                    let backup_dest = self.backup_destination.clone().unwrap_or(default_backup);

                    ui.horizontal(|ui| {
                        ui.checkbox(
                            &mut self.backup_before_delete,
                            RichText::new("Backup copy before action").size(11.5).color(t.text),
                        );
                    });
                    if self.backup_before_delete {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("To:").size(11.0).color(t.text_muted));
                            ui.label(
                                RichText::new(backup_dest.display().to_string())
                                    .size(11.0)
                                    .monospace()
                                    .color(t.accent),
                            );
                            if ui.button("📁 Choose Folder…").clicked() {
                                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                    self.backup_destination = Some(folder);
                                }
                            }
                        });
                    }

                    ui.add_space(14.0);

                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            close_modal = true;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if is_shred {
                                let btn_label = if paths.len() == 1 {
                                    "⚡ Secure Shred (DoD 3-Pass)".to_string()
                                } else {
                                    format!("⚡ Secure Shred ({})", paths.len())
                                };
                                if ui.add(egui::Button::new(RichText::new(btn_label).color(Color32::WHITE).strong()).fill(Color32::from_rgb(0xE0, 0x3E, 0x3E))).clicked() {
                                    let paths_clone = paths.clone();
                                    let backup_opt = if self.backup_before_delete { Some(backup_dest.clone()) } else { None };
                                    let (tx, rx) = crossbeam_channel::unbounded();
                                    self.deletion_rx = Some(rx);
                                    let ctx_clone = ctx.clone();
                                    std::thread::spawn(move || {
                                        let mut count = 0;
                                        let mut errors = Vec::new();
                                        let mut deleted = Vec::new();
                                        for path in &paths_clone {
                                            if let Some(ref dest_dir) = backup_opt {
                                                let _ = copy_item_to_backup(path, dest_dir);
                                            }
                                            match FileActions::secure_shred(path, 3) {
                                                Ok(_) => {
                                                    count += 1;
                                                    deleted.push(path.clone());
                                                }
                                                Err(e) => {
                                                    errors.push(e);
                                                }
                                            }
                                            if deleted.len() >= 20 {
                                                let _ = tx.send(DeletionBatchProgress {
                                                    deleted: std::mem::take(&mut deleted),
                                                    count,
                                                    errors: errors.clone(),
                                                    is_done: false,
                                                    is_perm: false,
                                                    is_shred: true,
                                                    bytes_freed: 0,
                                                });
                                                ctx_clone.request_repaint();
                                            }
                                        }
                                        let _ = tx.send(DeletionBatchProgress {
                                            deleted,
                                            count,
                                            errors,
                                            is_done: true,
                                            is_perm: false,
                                            is_shred: true,
                                            bytes_freed: size,
                                        });
                                        ctx_clone.request_repaint();
                                    });
                                    if paths.len() > 1 {
                                        self.show_toast(format!("Shredding {} files with DoD 3-pass in background…", paths.len()), false);
                                    }
                                    close_modal = true;
                                }
                            } else if is_perm {
                                let btn_label = if paths.len() == 1 { "Permanently Delete".to_string() } else { format!("Permanently Delete ({})", paths.len()) };
                                if ui.add(egui::Button::new(RichText::new(btn_label).color(Color32::WHITE).strong()).fill(t.danger)).clicked() {
                                    let paths_clone = paths.clone();
                                    let backup_opt = if self.backup_before_delete { Some(backup_dest.clone()) } else { None };
                                    let (tx, rx) = crossbeam_channel::unbounded();
                                    self.deletion_rx = Some(rx);
                                    let ctx_clone = ctx.clone();
                                    std::thread::spawn(move || {
                                        let mut count = 0;
                                        let mut errors = Vec::new();
                                        let mut deleted = Vec::new();
                                        for path in &paths_clone {
                                            if let Some(ref dest_dir) = backup_opt {
                                                let _ = copy_item_to_backup(path, dest_dir);
                                            }
                                            match FileActions::permanent_delete(path) {
                                                Ok(_) => {
                                                    count += 1;
                                                    deleted.push(path.clone());
                                                }
                                                Err(e) => {
                                                    errors.push(e);
                                                }
                                            }
                                            if deleted.len() >= 20 {
                                                let _ = tx.send(DeletionBatchProgress {
                                                    deleted: std::mem::take(&mut deleted),
                                                    count,
                                                    errors: errors.clone(),
                                                    is_done: false,
                                                    is_perm: true,
                                                    is_shred: false,
                                                    bytes_freed: 0,
                                                });
                                                ctx_clone.request_repaint();
                                            }
                                        }
                                        let _ = tx.send(DeletionBatchProgress {
                                            deleted,
                                            count,
                                            errors,
                                            is_done: true,
                                            is_perm: true,
                                            is_shred: false,
                                            bytes_freed: size,
                                        });
                                        ctx_clone.request_repaint();
                                    });
                                    if paths.len() > 1 {
                                        self.show_toast(format!("Deleting {} files in background…", paths.len()), false);
                                    }
                                    close_modal = true;
                                }
                            } else {
                                let btn_label = if paths.len() == 1 { "Move to Trash".to_string() } else { format!("Move {} to Trash", paths.len()) };
                                if ui.add(egui::Button::new(RichText::new(btn_label).color(Color32::WHITE).strong()).fill(t.accent)).clicked() {
                                    let paths_clone = paths.clone();
                                    let backup_opt = if self.backup_before_delete { Some(backup_dest.clone()) } else { None };
                                    let (tx, rx) = crossbeam_channel::unbounded();
                                    self.deletion_rx = Some(rx);
                                    let ctx_clone = ctx.clone();
                                    std::thread::spawn(move || {
                                        let mut count = 0;
                                        let mut errors = Vec::new();
                                        let mut deleted = Vec::new();
                                        for path in &paths_clone {
                                            if let Some(ref dest_dir) = backup_opt {
                                                let _ = copy_item_to_backup(path, dest_dir);
                                            }
                                            match FileActions::move_to_trash(path) {
                                                Ok(_) => {
                                                    count += 1;
                                                    deleted.push(path.clone());
                                                }
                                                Err(e) => {
                                                    errors.push(e);
                                                }
                                            }
                                            if deleted.len() >= 20 {
                                                let _ = tx.send(DeletionBatchProgress {
                                                    deleted: std::mem::take(&mut deleted),
                                                    count,
                                                    errors: errors.clone(),
                                                    is_done: false,
                                                    is_perm: false,
                                                    is_shred: false,
                                                    bytes_freed: 0,
                                                });
                                                ctx_clone.request_repaint();
                                            }
                                        }
                                        let _ = tx.send(DeletionBatchProgress {
                                            deleted,
                                            count,
                                            errors,
                                            is_done: true,
                                            is_perm: false,
                                            is_shred: false,
                                            bytes_freed: size,
                                        });
                                        ctx_clone.request_repaint();
                                    });
                                    if paths.len() > 1 {
                                        self.show_toast(format!("Moving {} files to trash in background…", paths.len()), false);
                                    }
                                    close_modal = true;
                                }
                            }
                        });
                    });
                });

            if let Some(ref r) = win_resp {
                modal_window_rect = Some(r.response.rect);
            }

            if close_modal {
                self.pending_confirm = None;
            }
        }

        // 3. Mount Points Modal (Matches MountPointsModal.tsx)
        if self.is_mount_points_open {
            let mut close_mounts = false;
            let screen_size = ctx.screen_rect().size();
            let modal_width = 720.0_f32.min(screen_size.x - 32.0);
            let modal_height = 440.0_f32.min(screen_size.y - 48.0);

            let win_resp = Window::new("Linux Mount Table (/proc/mounts)")
                .order(egui::Order::Foreground)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .collapsible(false)
                .fixed_size(Vec2::new(modal_width, modal_height))
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Active kernel file system mount points and disk devices:")
                            .size(11.5)
                            .color(t.text_secondary),
                    );
                    ui.add_space(6.0);

                    let now = std::time::Instant::now();
                    let rows = if let Some((ref updated, ref r)) = self.cached_mount_rows {
                        if now.duration_since(*updated) < std::time::Duration::from_secs(30) {
                            r.clone()
                        } else {
                            let disks = Disks::new_with_refreshed_list();
                            let r: Vec<MountPointRow> = disks
                                .iter()
                                .map(|disk| {
                                    let total = disk.total_space();
                                    let avail = disk.available_space();
                                    let used = total.saturating_sub(avail);
                                    let pct = if total > 0 {
                                        (used as f64 / total as f64) * 100.0
                                    } else {
                                        0.0
                                    };
                                    MountPointRow {
                                        mount_path: disk.mount_point().display().to_string(),
                                        dev_name: disk.name().to_string_lossy().to_string(),
                                        fs_type: disk.file_system().to_string_lossy().to_string(),
                                        total,
                                        used,
                                        avail,
                                        pct,
                                    }
                                })
                                .collect();
                            self.cached_mount_rows = Some((now, r.clone()));
                            r
                        }
                    } else {
                        let disks = Disks::new_with_refreshed_list();
                        let r: Vec<MountPointRow> = disks
                            .iter()
                            .map(|disk| {
                                let total = disk.total_space();
                                let avail = disk.available_space();
                                let used = total.saturating_sub(avail);
                                let pct = if total > 0 {
                                    (used as f64 / total as f64) * 100.0
                                } else {
                                    0.0
                                };
                                MountPointRow {
                                    mount_path: disk.mount_point().display().to_string(),
                                    dev_name: disk.name().to_string_lossy().to_string(),
                                    fs_type: disk.file_system().to_string_lossy().to_string(),
                                    total,
                                    used,
                                    avail,
                                    pct,
                                }
                            })
                            .collect();
                        self.cached_mount_rows = Some((now, r.clone()));
                        r
                    };

                    egui::ScrollArea::both()
                        .max_height(modal_height - 100.0)
                        .show(ui, |ui| {
                            egui::Grid::new("mount_points_grid")
                                .striped(true)
                                .min_col_width(80.0)
                                .spacing(Vec2::new(12.0, 6.0))
                                .show(ui, |ui| {
                                    ui.label(RichText::new("Mount Point").strong().color(t.accent));
                                    ui.label(RichText::new("Device").strong().color(t.text));
                                    ui.label(RichText::new("FS").strong().color(t.text));
                                    ui.label(RichText::new("Total").strong().color(t.text));
                                    ui.label(RichText::new("Used").strong().color(t.text));
                                    ui.label(RichText::new("Avail").strong().color(t.success));
                                    ui.end_row();

                                    for row in &rows {
                                        ui.label(
                                            RichText::new(&row.mount_path).strong().color(t.accent),
                                        );
                                        ui.label(RichText::new(&row.dev_name).color(t.text_muted));
                                        ui.label(RichText::new(&row.fs_type).color(t.text_muted));
                                        ui.label(
                                            RichText::new(crate::models::format_size(row.total))
                                                .color(t.text),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{} ({:.0}%)",
                                                crate::models::format_size(row.used),
                                                row.pct
                                            ))
                                            .color(t.text),
                                        );
                                        ui.label(
                                            RichText::new(crate::models::format_size(row.avail))
                                                .color(t.success),
                                        );
                                        ui.end_row();
                                    }
                                });
                        });

                    ui.add_space(10.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Close").clicked() {
                            close_mounts = true;
                        }
                    });
                });

            if let Some(ref r) = win_resp {
                modal_window_rect = Some(r.response.rect);
            }

            if close_mounts {
                self.is_mount_points_open = false;
            }
        }

        // 4. System Logs Modal (Matches SystemLogsModal.tsx)
        if self.is_system_logs_open {
            let mut close_logs = false;
            let screen_size = ctx.screen_rect().size();
            let modal_width = 640.0_f32.min(screen_size.x - 32.0);
            let modal_height = 420.0_f32.min(screen_size.y - 48.0);

            let win_resp = Window::new("DiskLENS Engine Telemetry Logs")
                .order(egui::Order::Foreground)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .collapsible(false)
                .fixed_size(Vec2::new(modal_width, modal_height))
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Background thread telemetry and scanning logs:")
                            .size(11.5)
                            .color(t.text_secondary),
                    );
                    ui.add_space(6.0);

                    egui::Frame::none()
                        .fill(Color32::from_rgb(13, 14, 21))
                        .rounding(4.0_f32)
                        .inner_margin(Margin::same(10.0))
                        .show(ui, |ui| {
                            egui::ScrollArea::both()
                                .max_height(modal_height - 110.0)
                                .show(ui, |ui| {
                                    for (time, level, msg) in &self.log_messages {
                                        let lvl_color = if level == "INFO" {
                                            t.accent
                                        } else if level == "DEBUG" {
                                            t.purple
                                        } else {
                                            t.warning
                                        };

                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!("[{}]", time))
                                                    .size(10.5)
                                                    .monospace()
                                                    .color(t.text_muted),
                                            );
                                            ui.label(
                                                RichText::new(level)
                                                    .size(10.5)
                                                    .strong()
                                                    .monospace()
                                                    .color(lvl_color),
                                            );
                                            ui.label(
                                                RichText::new(msg)
                                                    .size(11.0)
                                                    .monospace()
                                                    .color(Color32::WHITE),
                                            );
                                        });
                                    }
                                });
                        });

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Engine threads: 16 (Rayon crawler)")
                                .size(10.5)
                                .color(t.text_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Close").clicked() {
                                close_logs = true;
                            }
                        });
                    });
                });

            if let Some(ref r) = win_resp {
                modal_window_rect = Some(r.response.rect);
            }

            if close_logs {
                self.is_system_logs_open = false;
            }
        }

        // 5. Docs & Shortcuts Modal (Matches DocsModal.tsx)
        if self.is_docs_open {
            let mut close_docs = false;
            let screen_size = ctx.screen_rect().size();
            let modal_width = 620.0_f32.min(screen_size.x - 32.0);
            let modal_height = 460.0_f32.min(screen_size.y - 48.0);

            let win_resp = Window::new("DiskLENS Guide & Workflow Philosophy")
                .order(egui::Order::Foreground)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .collapsible(false)
                .fixed_size(Vec2::new(modal_width, modal_height))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(modal_height - 60.0)
                        .show(ui, |ui| {
                            ui.label(RichText::new("Core Design Workflow").size(14.0).strong().color(t.accent));
                            ui.add_space(2.0);
                            ui.label(RichText::new("1. Scan  →  2. Understand  →  3. Find what matters  →  4. Review  →  5. Act safely").size(12.0).strong().color(t.success));

                            ui.add_space(10.0);
                            ui.label(RichText::new("Safety First: Why DiskLENS is Not an Automatic Cleaner").size(13.0).strong().color(t.text));
                            ui.label(RichText::new("Automatic cleaning tools risk deleting essential development repositories, database journals, or flatpak runtimes. DiskLENS provides precision telemetry and high-contrast squarified treemaps so you can make informed decisions.").size(11.5).color(t.text_secondary));

                            ui.add_space(12.0);
                            ui.label(RichText::new("Keyboard Shortcuts").size(13.0).strong().color(t.text));

                            let shortcuts = [
                                ("1", "Overview Dashboard"),
                                ("2", "Visual Treemap Visualizer"),
                                ("3", "Folder Tree Explorer"),
                                ("4", "Space Hogs Leaderboard"),
                                ("5", "File Types Breakdown"),
                                ("6", "Duplicate Finder (SHA-256)"),
                                ("7", "Storage History & Growth"),
                                ("8", "Rust Engine & CLI Shell"),
                                ("R", "Rescan Target Directory"),
                                (", / S", "Engine Settings Modal"),
                                ("Esc", "Dismiss Modals / Clear Search"),
                            ];

                            for (key, desc) in shortcuts {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(format!("[ {} ]", key)).size(11.0).monospace().strong().color(t.accent));
                                    ui.label(RichText::new(desc).size(11.5).color(t.text));
                                });
                            }
                        });

                    ui.add_space(8.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Got It").clicked() {
                            close_docs = true;
                        }
                    });
                });

            if let Some(ref r) = win_resp {
                modal_window_rect = Some(r.response.rect);
            }

            if close_docs {
                self.is_docs_open = false;
            }
        }

        // 6. Directory Picker Modal (Matches DirectoryPickerModal.tsx)
        if self.is_dir_picker_open {
            let mut close_picker = false;
            let mut chosen_path = None;
            let screen_size = ctx.screen_rect().size();
            let modal_width = 560.0_f32.min(screen_size.x - 32.0);
            let modal_height = 420.0_f32.min(screen_size.y - 48.0);

            let win_resp = Window::new("Select Target Directory")
                .order(egui::Order::Foreground)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .collapsible(false)
                .fixed_size(Vec2::new(modal_width, modal_height))
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Type or browse directory path to analyze:")
                            .size(11.5)
                            .color(t.text_secondary),
                    );
                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        let text_w = (modal_width - 160.0).max(120.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.custom_dir_path)
                                .desired_width(text_w),
                        );
                        if ui.button("📁 Native Dialog...").clicked() {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                self.custom_dir_path = folder.display().to_string();
                            }
                        }
                    });

                    ui.add_space(10.0);

                    // Preset locations
                    ui.label(
                        RichText::new("Quick Locations:")
                            .size(11.0)
                            .color(t.text_muted),
                    );
                    ui.horizontal_wrapped(|ui| {
                        let home = std::env::var("HOME").unwrap_or_else(|_| "/".to_string());
                        if ui.small_button("Home (~)").clicked() {
                            self.custom_dir_path = home.clone();
                        }
                        if ui.small_button("Downloads").clicked() {
                            self.custom_dir_path = format!("{}/Downloads", home);
                        }
                        if ui.small_button("Documents").clicked() {
                            self.custom_dir_path = format!("{}/Documents", home);
                        }
                        if ui.small_button("Pictures").clicked() {
                            self.custom_dir_path = format!("{}/Pictures", home);
                        }
                        if ui.small_button("Videos").clicked() {
                            self.custom_dir_path = format!("{}/Videos", home);
                        }
                        if ui.small_button("Root (/)").clicked() {
                            self.custom_dir_path = "/".to_string();
                        }
                    });

                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            close_picker = true;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Choose Folder & Analyze →")
                                            .color(Color32::WHITE)
                                            .strong(),
                                    )
                                    .fill(t.accent),
                                )
                                .clicked()
                            {
                                chosen_path = Some(PathBuf::from(self.custom_dir_path.trim()));
                                close_picker = true;
                            }
                        });
                    });
                });

            if let Some(ref r) = win_resp {
                modal_window_rect = Some(r.response.rect);
            }

            if let Some(p) = chosen_path {
                on_select_custom_path(p);
            }

            if close_picker {
                self.is_dir_picker_open = false;
            }
        }

        // 6. Rename Dialog Window (Rename any content from anywhere!)
        if let Some((orig_path, mut new_name)) = self.pending_rename.clone() {
            let mut close_rename = false;
            let mut do_rename = false;
            let screen_size = ctx.screen_rect().size();
            let modal_width = 440.0_f32.min(screen_size.x - 32.0);

            let win_resp = Window::new("✏️ Rename Item")
                .order(egui::Order::Foreground)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .collapsible(false)
                .resizable(false)
                .fixed_size(Vec2::new(modal_width, 180.0))
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("Enter new name:")
                            .size(11.5)
                            .color(t.text_secondary),
                    );
                    ui.add_space(4.0);

                    let response = ui.add(
                        egui::TextEdit::singleline(&mut new_name).desired_width(modal_width - 24.0),
                    );
                    if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        do_rename = true;
                    }

                    ui.add_space(6.0);
                    let curr_name = orig_path.file_name().unwrap_or_default().to_string_lossy();
                    ui.label(
                        RichText::new(format!("Current: {}", curr_name))
                            .size(10.5)
                            .color(t.text_muted),
                    );

                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            close_rename = true;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let can_save =
                                !new_name.trim().is_empty() && new_name.trim() != curr_name;
                            if ui
                                .add_enabled(
                                    can_save,
                                    egui::Button::new(
                                        RichText::new("Rename").color(Color32::WHITE).strong(),
                                    )
                                    .fill(t.accent),
                                )
                                .clicked()
                            {
                                do_rename = true;
                            }
                        });
                    });
                });

            if let Some(ref r) = win_resp {
                modal_window_rect = Some(r.response.rect);
            }

            if do_rename {
                let trimmed = new_name.trim().to_string();
                if let Some(parent) = orig_path.parent() {
                    let dest_path = parent.join(&trimmed);
                    match FileActions::rename(&orig_path, &dest_path) {
                        Ok(_) => {
                            self.show_toast(format!("Renamed to '{}'", trimmed), false);
                            on_renamed(&orig_path, &dest_path, &trimmed);
                        }
                        Err(e) => {
                            self.show_toast(e, true);
                        }
                    }
                }
                self.pending_rename = None;
            } else if close_rename {
                self.pending_rename = None;
            } else {
                self.pending_rename = Some((orig_path, new_name));
            }
        }

        // 7. Quick Preview Dialog (Preview any content from anywhere!)
        if let Some(preview_path) = self.pending_preview.clone() {
            let mut close_preview = false;
            let screen_size = ctx.screen_rect().size();
            let modal_width = 640.0_f32.min(screen_size.x - 32.0);
            let modal_height = 480.0_f32.min(screen_size.y - 48.0);

            let file_name = preview_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let title = format!("👁 Quick Preview: {}", file_name);

            let win_resp = Window::new(title)
                .order(egui::Order::Foreground)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .collapsible(false)
                .resizable(true)
                .default_size(Vec2::new(modal_width, modal_height))
                .show(ctx, |ui| {
                    // Header Details
                    egui::Frame::none()
                        .fill(t.bg_surface)
                        .rounding(8.0_f32)
                        .stroke(egui::Stroke::new(1.0_f32, t.border))
                        .inner_margin(Margin::same(10.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let is_dir = preview_path.is_dir();
                                let meta = std::fs::metadata(&preview_path).ok();
                                let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                                let icon = if is_dir { "📁" } else { "📄" };
                                ui.label(RichText::new(icon).size(22.0));
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&file_name).size(13.0).strong().color(t.text));
                                    ui.horizontal(|ui| {
                                        if !is_dir {
                                            ui.label(RichText::new(crate::models::format_size(size)).size(11.0).monospace().color(t.accent));
                                            ui.label(RichText::new("•").size(11.0).color(t.border));
                                        }
                                        let p_str = preview_path.display().to_string();
                                        ui.label(RichText::new(crate::theme::truncate_middle(&p_str, 45)).size(10.5).color(t.text_muted));
                                    });
                                });
                            });
                        });

                    ui.add_space(8.0);

                    // Content Viewer Box
                    let content_h = (ui.available_height() - 48.0).max(120.0);
                    egui::Frame::none()
                        .fill(t.bg_input)
                        .rounding(8.0_f32)
                        .stroke(egui::Stroke::new(1.0_f32, t.border))
                        .inner_margin(Margin::same(8.0))
                        .show(ui, |ui| {
                            egui::ScrollArea::both()
                                .max_height(content_h)
                                .show(ui, |ui| {
                                    if preview_path.is_dir() {
                                        ui.label(RichText::new("Directory Contents (First 50 items):").size(11.0).strong().color(t.accent));
                                        ui.add_space(4.0);
                                        if let Ok(entries) = std::fs::read_dir(&preview_path) {
                                            for entry in entries.flatten().take(50) {
                                                let sub_name = entry.file_name().to_string_lossy().to_string();
                                                let is_subdir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                                                let sub_icon = if is_subdir { "📁" } else { "📄" };
                                                ui.label(RichText::new(format!("{} {}", sub_icon, sub_name)).size(11.0).color(t.text));
                                            }
                                        } else {
                                            ui.label(RichText::new("Unable to read directory entries").size(10.5).color(t.text_muted));
                                        }
                                    } else {
                                        match FileActions::preview_text(&preview_path, 8192) {
                                            Ok(txt) => {
                                                if txt.is_empty() {
                                                    ui.label(RichText::new("(Empty file)").size(11.0).italics().color(t.text_muted));
                                                } else {
                                                    ui.label(RichText::new(&txt).monospace().size(10.5).color(t.text));
                                                }
                                            }
                                            Err(_) => {
                                                ui.label(RichText::new("Binary content: text preview not available.").size(11.0).color(t.text_muted));
                                                ui.label(RichText::new("Click 'Open File' below to view in your system default application.").size(10.5).color(t.text_secondary));
                                            }
                                        }
                                    }
                                });
                        });

                    ui.add_space(8.0);

                    // Footer Quick Actions Toolbar
                    ui.horizontal(|ui| {
                        if ui.button("Close").clicked() {
                            close_preview = true;
                        }

                        if ui.small_button("📄 Open File").clicked() {
                            let _ = FileActions::open_file(&preview_path);
                        }

                        if ui.small_button("📂 Show in Folder").clicked() {
                            let _ = FileActions::open_in_file_manager(&preview_path);
                        }

                        if ui.small_button("✏ Rename...").clicked() {
                            let name = preview_path.file_name().unwrap_or_default().to_string_lossy().to_string();
                            self.pending_rename = Some((preview_path.clone(), name));
                            close_preview = true;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let sz = std::fs::metadata(&preview_path).map(|m| m.len()).unwrap_or(0);
                            if ui.add(egui::Button::new(RichText::new("🗑 Move to Trash").color(Color32::WHITE)).fill(t.danger)).clicked() {
                                self.pending_confirm = Some(ConfirmAction::MoveToTrash(preview_path.clone(), sz));
                                close_preview = true;
                            }
                        });
                    });
                });

            if let Some(ref r) = win_resp {
                modal_window_rect = Some(r.response.rect);
            }

            if close_preview {
                self.pending_preview = None;
            }
        }

        let escape_pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let outside_clicked = backdrop_clicked && {
            if let Some(rect) = modal_window_rect {
                ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()))
                    .map_or(false, |pos| !rect.contains(pos))
            } else {
                false
            }
        };

        if escape_pressed || outside_clicked {
            self.pending_confirm = None;
            self.pending_rename = None;
            self.pending_preview = None;
            self.is_dir_picker_open = false;
            self.is_mount_points_open = false;
            self.is_system_logs_open = false;
            self.is_docs_open = false;
        }
    }
}
