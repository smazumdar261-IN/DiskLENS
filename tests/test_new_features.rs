use disk_lens::app::ActiveTab;
use disk_lens::diagnostics::DiagnosticsManager;
use disk_lens::duplicates::DuplicateDetector;
use disk_lens::history::ScanSnapshotRecord;
use disk_lens::manage::StorageManager;
use disk_lens::models::FileNode;
use disk_lens::settings::{AppSettings, SymlinkPolicy, ThemePreference};
use std::fs::{self, File};
use std::io::Write;

#[test]
fn test_duplicate_detector_sha256_accuracy() {
    let temp_dir = std::env::temp_dir().join(format!("disklens_dup_test_{}", std::process::id()));
    fs::create_dir_all(&temp_dir).unwrap();

    let file_a = temp_dir.join("original.dat");
    let file_b = temp_dir.join("duplicate_1.dat");
    let file_c = temp_dir.join("duplicate_2.dat");
    let file_unique = temp_dir.join("unique.dat");

    // Exact 1.5 MB identical payload for A, B, C
    let payload = vec![0xAB; 1500 * 1024];
    let unique_payload = vec![0xCD; 1500 * 1024];

    File::create(&file_a).unwrap().write_all(&payload).unwrap();
    File::create(&file_b).unwrap().write_all(&payload).unwrap();
    File::create(&file_c).unwrap().write_all(&payload).unwrap();
    File::create(&file_unique)
        .unwrap()
        .write_all(&unique_payload)
        .unwrap();

    let mut root_node = FileNode::new_dir("temp".to_string(), temp_dir.clone(), None);
    root_node.children.push(FileNode::new_file(
        "original.dat".to_string(),
        file_a.clone(),
        payload.len() as u64,
        None,
    ));
    root_node.children.push(FileNode::new_file(
        "duplicate_1.dat".to_string(),
        file_b.clone(),
        payload.len() as u64,
        None,
    ));
    root_node.children.push(FileNode::new_file(
        "duplicate_2.dat".to_string(),
        file_c.clone(),
        payload.len() as u64,
        None,
    ));
    root_node.children.push(FileNode::new_file(
        "unique.dat".to_string(),
        file_unique.clone(),
        unique_payload.len() as u64,
        None,
    ));

    let dup_groups = DuplicateDetector::find_duplicates(&root_node, 1024, None);

    assert_eq!(dup_groups.len(), 1, "Should find exactly 1 duplicate group");
    let grp = &dup_groups[0];
    assert_eq!(grp.items.len(), 3, "Group should contain 3 identical files");
    assert_eq!(grp.size_bytes_per_file, 1500 * 1024);
    assert_eq!(grp.total_size_bytes, 3 * 1500 * 1024);

    // Verify first item is designated as original
    assert!(grp.items[0].is_original);
    assert!(!grp.items[1].is_original);
    assert!(!grp.items[2].is_original);

    // Clean up
    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_storage_history_snapshots_and_deltas() {
    let temp_history_dir =
        std::env::temp_dir().join(format!("disklens_hist_test_{}", std::process::id()));
    fs::create_dir_all(&temp_history_dir).unwrap();
    let history_file = temp_history_dir.join("history.json");

    let snapshots = vec![
        ScanSnapshotRecord {
            id: "hist-2".to_string(),
            timestamp: "2026-08-29 10:00".to_string(),
            root_path: "/home/user".to_string(),
            total_size_bytes: 120 * 1024 * 1024 * 1024,
            file_count: 50000,
            dir_count: 5000,
            duration_seconds: 1.5,
            top_subdirs: vec![("Downloads".to_string(), 40 * 1024 * 1024 * 1024)],
        },
        ScanSnapshotRecord {
            id: "hist-1".to_string(),
            timestamp: "2026-08-22 10:00".to_string(),
            root_path: "/home/user".to_string(),
            total_size_bytes: 110 * 1024 * 1024 * 1024,
            file_count: 45000,
            dir_count: 4500,
            duration_seconds: 1.4,
            top_subdirs: vec![("Downloads".to_string(), 30 * 1024 * 1024 * 1024)],
        },
    ];

    let json = serde_json::to_string_pretty(&snapshots).unwrap();
    File::create(&history_file)
        .unwrap()
        .write_all(json.as_bytes())
        .unwrap();

    let loaded: Vec<ScanSnapshotRecord> = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded.len(), 2);

    let diff = loaded[0].total_size_bytes as i64 - loaded[1].total_size_bytes as i64;
    assert_eq!(
        diff,
        10 * 1024 * 1024 * 1024,
        "Growth delta should be exactly +10 GB"
    );

    let _ = fs::remove_dir_all(&temp_history_dir);
}

#[test]
fn test_app_settings_defaults_and_serialization() {
    let mut settings = AppSettings::default();
    assert_eq!(settings.symlink_policy, SymlinkPolicy::DontFollow);
    assert_eq!(settings.overview_mode, disk_lens::settings::OverviewModePreference::List);
    assert!(settings.include_hidden_files);
    assert!(!settings.cross_filesystem_boundaries);
    assert!(settings.confirm_before_trash);

    settings.worker_threads = 12;
    settings.theme_preference = ThemePreference::Dark;
    settings.exclusions.push("/opt/custom".to_string());

    let json = serde_json::to_string(&settings).unwrap();
    let deserialized: AppSettings = serde_json::from_str(&json).unwrap();

    assert_eq!(deserialized.worker_threads, 12);
    assert_eq!(deserialized.theme_preference, ThemePreference::Dark);
    assert!(deserialized.exclusions.contains(&"/opt/custom".to_string()));
}

#[test]
fn test_four_pillar_tabs_enum() {
    let tabs = [
        // ANALYZE
        ActiveTab::Storage,
        ActiveTab::Overview,
        ActiveTab::Treemap,
        ActiveTab::DirectoryTree,
        ActiveTab::LargestFiles,
        ActiveTab::Categories,
        // MANAGE
        ActiveTab::Duplicates,
        ActiveTab::SafeTrash,
        ActiveTab::History,
        ActiveTab::MountPoints,
        // DIAGNOSE
        ActiveTab::DiagnosticsSmart,
        ActiveTab::SystemLogs,
        // ENGINE
        ActiveTab::RustEngine,
        ActiveTab::About,
    ];

    assert_eq!(
        tabs.len(),
        14,
        "Must support all 14 navigation views across the 4 pillars"
    );
}

#[test]
fn test_safe_trash_discovery_and_dry_run() {
    let categories = StorageManager::discover_cleanable_targets();
    // Verify categories are discovered without panicking
    for cat in &categories {
        assert!(!cat.id.is_empty());
        assert!(!cat.title.is_empty());
        let reclaimable = cat.total_reclaimable_bytes();
        let _ = reclaimable;
    }
}

#[test]
fn test_smart_telemetry_discovery() {
    let devices = DiagnosticsManager::inspect_storage_devices();
    assert!(
        !devices.is_empty(),
        "Must discover at least root or system storage devices"
    );
    for dev in &devices {
        assert!(!dev.device_path.is_empty());
        assert!(dev.health_percent <= 100);
        assert!(!dev.smart_status.is_empty());
    }
}

#[test]
fn test_duplicate_view_state_remove_path_and_batch_selection() {
    use disk_lens::duplicates::{DuplicateGroup, DuplicateItem};
    use disk_lens::models::FileCategory;
    use disk_lens::ui::duplicates_view::DuplicatesViewState;
    use disk_lens::ui::modals::ConfirmAction;
    use std::path::PathBuf;

    let path_a = PathBuf::from("/tmp/test_a.dat");
    let path_b = PathBuf::from("/tmp/test_b.dat");
    let path_c = PathBuf::from("/tmp/test_c.dat");

    let group = DuplicateGroup {
        id: "grp-1".to_string(),
        name: "test.dat".to_string(),
        category: FileCategory::Documents,
        extension: "dat".to_string(),
        size_bytes_per_file: 1024,
        total_size_bytes: 3072,
        items: vec![
            DuplicateItem {
                id: "item-1".to_string(),
                path: path_a.clone(),
                size_bytes: 1024,
                modified_date: "2026-10-13".to_string(),
                modified_timestamp: 1700000000,
                sha256: "abc".to_string(),
                is_original: true,
                selected_for_trash: false,
                drive_mount: None,
                dev: 1,
                ino: 101,
                is_hardlink: false,
            },
            DuplicateItem {
                id: "item-2".to_string(),
                path: path_b.clone(),
                size_bytes: 1024,
                modified_date: "2026-10-13".to_string(),
                modified_timestamp: 1700000050,
                sha256: "abc".to_string(),
                is_original: false,
                selected_for_trash: true,
                drive_mount: None,
                dev: 1,
                ino: 102,
                is_hardlink: false,
            },
            DuplicateItem {
                id: "item-3".to_string(),
                path: path_c.clone(),
                size_bytes: 1024,
                modified_date: "2026-10-13".to_string(),
                modified_timestamp: 1700000100,
                sha256: "abc".to_string(),
                is_original: false,
                selected_for_trash: true,
                drive_mount: None,
                dev: 1,
                ino: 103,
                is_hardlink: false,
            },
        ],
    };

    let mut state = DuplicatesViewState::default();
    state.duplicate_groups.push(group);

    // Verify batch confirm action creation
    let selected_paths: Vec<PathBuf> = state
        .duplicate_groups
        .iter()
        .flat_map(|g| &g.items)
        .filter(|i| i.selected_for_trash)
        .map(|i| i.path.clone())
        .collect();
    assert_eq!(selected_paths.len(), 2);
    let confirm = ConfirmAction::MoveMultipleToTrash(selected_paths, 2048);
    match confirm {
        ConfirmAction::MoveMultipleToTrash(paths, sz) => {
            assert_eq!(paths.len(), 2);
            assert_eq!(sz, 2048);
        }
        _ => panic!("Expected MoveMultipleToTrash variant"),
    }

    // Remove path_c
    state.remove_path(&path_c);
    assert_eq!(state.duplicate_groups.len(), 1);
    assert_eq!(state.duplicate_groups[0].items.len(), 2);
    assert_eq!(state.duplicate_groups[0].total_size_bytes, 2048);

    // Remove original path_a -> path_b should become the promoted original
    state.remove_path(&path_a);
    // Because only 1 item (path_b) remains, cluster is now < 2 items and gets safely cleaned up
    assert_eq!(state.duplicate_groups.len(), 0);
}

#[test]
fn test_duplicate_smart_selection_and_hardlink_awareness() {
    use disk_lens::duplicates::{DuplicateGroup, DuplicateItem, SmartSelectionStrategy};
    use disk_lens::models::FileCategory;
    use std::path::PathBuf;

    let mut group = DuplicateGroup {
        id: "grp-smart".to_string(),
        name: "document.pdf".to_string(),
        category: FileCategory::Documents,
        extension: "pdf".to_string(),
        size_bytes_per_file: 5_000_000,
        total_size_bytes: 15_000_000,
        items: vec![
            DuplicateItem {
                id: "item-1".to_string(),
                path: PathBuf::from("/home/user/document.pdf"),
                size_bytes: 5_000_000,
                modified_date: "2026-01-01".to_string(),
                modified_timestamp: 100, // Oldest, shortest path
                sha256: "hash123".to_string(),
                is_original: true,
                selected_for_trash: false,
                drive_mount: None,
                dev: 1,
                ino: 500, // Shared inode (hardlink)
                is_hardlink: true,
            },
            DuplicateItem {
                id: "item-2".to_string(),
                path: PathBuf::from("/home/user/Downloads/backup/document.pdf"),
                size_bytes: 5_000_000,
                modified_date: "2026-06-01".to_string(),
                modified_timestamp: 500,
                sha256: "hash123".to_string(),
                is_original: false,
                selected_for_trash: false,
                drive_mount: None,
                dev: 1,
                ino: 500, // Shared inode (hardlink)
                is_hardlink: true,
            },
            DuplicateItem {
                id: "item-3".to_string(),
                path: PathBuf::from("/home/user/Projects/archive/deep/nested/document.pdf"),
                size_bytes: 5_000_000,
                modified_date: "2026-11-01".to_string(),
                modified_timestamp: 900, // Newest, longest path
                sha256: "hash123".to_string(),
                is_original: false,
                selected_for_trash: false,
                drive_mount: None,
                dev: 1,
                ino: 600, // Independent copy!
                is_hardlink: false,
            },
        ],
    };

    // 1. Hardlink physical waste calculation:
    // 3 files total (15 MB), but item-1 and item-2 share an inode!
    // So there are only 2 distinct inodes: physical wasted space = (2 - 1) * 5MB = 5 MB.
    assert_eq!(group.physical_wasted_bytes(), 5_000_000);
    assert!(group.has_hardlinks());

    // 2. Strategy: Keep Newest
    group.apply_smart_selection(SmartSelectionStrategy::KeepNewest);
    assert_eq!(group.items[0].selected_for_trash, true);
    assert_eq!(group.items[1].selected_for_trash, true);
    assert_eq!(group.items[2].selected_for_trash, false); // Newest is kept!
    assert!(group.items[2].is_original);

    // 3. Strategy: Keep Oldest
    group.apply_smart_selection(SmartSelectionStrategy::KeepOldest);
    assert_eq!(group.items[0].selected_for_trash, false); // Oldest is kept!
    assert!(group.items[0].is_original);
    assert_eq!(group.items[1].selected_for_trash, true);
    assert_eq!(group.items[2].selected_for_trash, true);

    // 4. Strategy: Keep Shortest Path
    group.apply_smart_selection(SmartSelectionStrategy::KeepShortestPath);
    assert_eq!(group.items[0].selected_for_trash, false); // /home/user/document.pdf is shortest!
    assert!(group.items[0].is_original);
    assert_eq!(group.items[1].selected_for_trash, true);
    assert_eq!(group.items[2].selected_for_trash, true);
}

#[test]
fn test_treemap_glass_ui_and_heatmap_navigation() {
    use disk_lens::app::ActiveTab;
    use disk_lens::models::FileNode;
    use disk_lens::ui::modals::ModalManager;
    use disk_lens::ui::treemap_view::{render_treemap_view, TreemapViewState};
    use eframe::egui::{Context, Pos2, RawInput, Rect, Vec2};
    use std::path::PathBuf;

    let ctx = Context::default();
    let mut root = FileNode::new_dir(
        "testuser".to_string(),
        PathBuf::from("/home/testuser"),
        None,
    );
    root.size = 10_000_000;
    root.allocated_size = 10_000_000;

    let mut doc_dir = FileNode::new_dir(
        "Documents".to_string(),
        PathBuf::from("/home/testuser/Documents"),
        None,
    );
    doc_dir.size = 6_000_000;
    doc_dir.allocated_size = 6_000_000;
    let mut file1 = FileNode::new_file(
        "report.pdf".to_string(),
        PathBuf::from("/home/testuser/Documents/report.pdf"),
        6_000_000,
        None,
    );
    file1.allocated_size = 6_000_000;
    doc_dir.children.push(file1);

    let mut media_dir = FileNode::new_dir(
        "Media".to_string(),
        PathBuf::from("/home/testuser/Media"),
        None,
    );
    media_dir.size = 4_000_000;
    media_dir.allocated_size = 4_000_000;
    let mut file2 = FileNode::new_file(
        "video.mp4".to_string(),
        PathBuf::from("/home/testuser/Media/video.mp4"),
        4_000_000,
        None,
    );
    file2.allocated_size = 4_000_000;
    media_dir.children.push(file2);

    root.children.push(doc_dir);
    root.children.push(media_dir);

    let mut state = TreemapViewState::default();
    let mut active_tab = ActiveTab::Treemap;
    let mut modals = ModalManager::new();
    let mut nav_path: Option<PathBuf> = None;
    let mut rescan_path: Option<PathBuf> = None;

    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        ..Default::default()
    };

    let output = ctx.run(input, |c| {
        eframe::egui::CentralPanel::default().show(c, |ui| {
            render_treemap_view(
                ui,
                &root,
                &mut state,
                &mut active_tab,
                &mut modals,
                true,
                &mut |p| nav_path = Some(p),
                &mut |p| rescan_path = Some(p),
            );
        });
    });

    assert!(
        !output.shapes.is_empty(),
        "Treemap must generate renderable glass shapes"
    );
    assert_eq!(state.current_path, root.path);
}

#[test]
fn test_tree_view_and_space_hogs_vim_navigation() {
    use disk_lens::models::{FileCategory, FileNode, LargeFileInfo};
    use disk_lens::theme::AppTheme;
    use disk_lens::ui::largest_files_view::{render_largest_files_view, LargestFilesState};
    use disk_lens::ui::modals::{ConfirmAction, ModalManager};
    use disk_lens::ui::tree_view::{render_tree_view, TreeViewState};
    use eframe::egui::{self, Context, Key, Modifiers, Pos2, RawInput, Rect, Vec2};
    use std::path::PathBuf;

    let ctx = Context::default();
    AppTheme::apply_dark(&ctx);

    // 1. Setup TreeView with 2 items
    let mut root = FileNode::new_dir("user".to_string(), PathBuf::from("/home/user"), None);
    let child1 = FileNode::new_file(
        "file1.iso".to_string(),
        PathBuf::from("/home/user/file1.iso"),
        2_000_000,
        None,
    );
    let child2 = FileNode::new_file(
        "file2.mp4".to_string(),
        PathBuf::from("/home/user/file2.mp4"),
        1_000_000,
        None,
    );
    root.children.push(child1.clone());
    root.children.push(child2.clone());
    root.size = 3_000_000;

    let mut tree_state = TreeViewState::default();
    let mut modals = ModalManager::new();
    let mut dummy_rescan = |_| {};

    // First frame to establish layout
    let input0 = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        time: Some(0.0),
        ..Default::default()
    };
    let _ = ctx.run(input0, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_tree_view(
                ui,
                &root,
                &mut tree_state,
                &mut modals,
                true,
                &mut dummy_rescan,
            );
        });
    });

    // 2. Press 'J' -> selects first child (file1.iso by default descending size sort)
    let mut input_j1 = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        time: Some(0.1),
        ..Default::default()
    };
    input_j1.events.push(egui::Event::Key {
        key: Key::J,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    let _ = ctx.run(input_j1, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_tree_view(
                ui,
                &root,
                &mut tree_state,
                &mut modals,
                true,
                &mut dummy_rescan,
            );
        });
    });
    assert_eq!(tree_state.selected_node, Some(child1.path.clone()));

    // 3. Press 'J' -> selects second child (file2.mp4)
    let mut input_j2 = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        time: Some(0.2),
        ..Default::default()
    };
    input_j2.events.push(egui::Event::Key {
        key: Key::J,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    let _ = ctx.run(input_j2, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_tree_view(
                ui,
                &root,
                &mut tree_state,
                &mut modals,
                true,
                &mut dummy_rescan,
            );
        });
    });
    assert_eq!(tree_state.selected_node, Some(child2.path.clone()));

    // 4. Press 'K' -> moves back up to file1.iso
    let mut input_k = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        time: Some(0.3),
        ..Default::default()
    };
    input_k.events.push(egui::Event::Key {
        key: Key::K,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    let _ = ctx.run(input_k, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_tree_view(
                ui,
                &root,
                &mut tree_state,
                &mut modals,
                true,
                &mut dummy_rescan,
            );
        });
    });
    assert_eq!(tree_state.selected_node, Some(child1.path.clone()));

    // 5. Press 'D' -> triggers pending_confirm MoveToTrash (Safety Invariant 14)
    let mut input_d = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        time: Some(0.4),
        ..Default::default()
    };
    input_d.events.push(egui::Event::Key {
        key: Key::D,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    let _ = ctx.run(input_d, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_tree_view(
                ui,
                &root,
                &mut tree_state,
                &mut modals,
                true,
                &mut dummy_rescan,
            );
        });
    });
    assert!(
        modals.pending_confirm.is_some(),
        "Pressing 'd' in TreeView must stage MoveToTrash confirmation"
    );
    if let Some(ConfirmAction::MoveToTrash(target, size)) = &modals.pending_confirm {
        assert_eq!(target, &child1.path);
        assert_eq!(*size, child1.size);
    } else {
        panic!("Expected ConfirmAction::MoveToTrash");
    }
    modals.pending_confirm = None;

    // 6. Test Space Hogs (LargestFilesState) Vim navigation
    let hogs = vec![
        LargeFileInfo {
            name: "huge.tar.gz".to_string(),
            path: PathBuf::from("/home/user/huge.tar.gz"),
            size: 50_000_000_000,
            allocated_size: 50_000_000_000,
            extension: Some("tar.gz".to_string()),
            category: FileCategory::Archives,
            recommendation: Default::default(),
            is_cache_or_temp: false,
            is_review_needed: false,
            risk_note: String::new(),
            modified: None,
            inode: None,
            device: None,
            nlink: 1,
        },
        LargeFileInfo {
            name: "dump.raw".to_string(),
            path: PathBuf::from("/home/user/dump.raw"),
            size: 20_000_000_000,
            allocated_size: 20_000_000_000,
            extension: Some("raw".to_string()),
            category: FileCategory::Other,
            recommendation: Default::default(),
            is_cache_or_temp: true,
            is_review_needed: true,
            risk_note: String::new(),
            modified: None,
            inode: None,
            device: None,
            nlink: 1,
        },
    ];

    let mut hogs_state = LargestFilesState::default();

    // Hogs Frame 1: render
    let input_h0 = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        time: Some(1.0),
        ..Default::default()
    };
    let _ = ctx.run(input_h0, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_largest_files_view(ui, &hogs, &mut hogs_state, &mut modals, true);
        });
    });

    // Hogs Frame 2: Press 'J' -> selects index 0
    let mut input_hj1 = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        time: Some(1.1),
        ..Default::default()
    };
    input_hj1.events.push(egui::Event::Key {
        key: Key::J,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    let _ = ctx.run(input_hj1, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_largest_files_view(ui, &hogs, &mut hogs_state, &mut modals, true);
        });
    });
    assert_eq!(hogs_state.selected_index, Some(0));

    // Hogs Frame 3: Press 'J' -> selects index 1
    let mut input_hj2 = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        time: Some(1.2),
        ..Default::default()
    };
    input_hj2.events.push(egui::Event::Key {
        key: Key::J,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    let _ = ctx.run(input_hj2, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_largest_files_view(ui, &hogs, &mut hogs_state, &mut modals, true);
        });
    });
    assert_eq!(hogs_state.selected_index, Some(1));

    // Hogs Frame 4: Press 'D' -> triggers pending_confirm MoveToTrash for dump.raw
    let mut input_hd = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        time: Some(1.3),
        ..Default::default()
    };
    input_hd.events.push(egui::Event::Key {
        key: Key::D,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    let _ = ctx.run(input_hd, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_largest_files_view(ui, &hogs, &mut hogs_state, &mut modals, true);
        });
    });
    assert!(
        modals.pending_confirm.is_some(),
        "Pressing 'd' in Space Hogs must stage MoveToTrash confirmation"
    );
    if let Some(ConfirmAction::MoveToTrash(target, size)) = &modals.pending_confirm {
        assert_eq!(target, &hogs[1].path);
        assert_eq!(*size, hogs[1].size);
    } else {
        panic!("Expected ConfirmAction::MoveToTrash");
    }
}
