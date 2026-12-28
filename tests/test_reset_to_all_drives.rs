use disk_lens::app::{ActiveTab, DiskLensApp};
use disk_lens::models::FileNode;
use eframe::egui;
use std::path::PathBuf;

#[test]
fn test_reset_to_all_drives_method_clears_all_scoped_state() {
    let mut app = DiskLensApp::default();

    // 1. Setup a directory-scoped state (e.g. after scanning ~/Videos)
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home".to_string());
    let videos_path = PathBuf::from(format!("{}/Videos", home));
    let mut root_node = FileNode::new_dir("Videos".to_string(), videos_path.clone(), None);
    root_node.children.push(FileNode::new_file(
        "screencast.mp4".to_string(),
        videos_path.join("screencast.mp4"),
        28_000_000,
        None,
    ));
    root_node.recalculate_stats();

    app.session.set_ready(Box::new(root_node));
    app.session.path_input = videos_path.display().to_string();
    app.overview_state.category_filter = Some(disk_lens::models::FileCategory::Videos);
    app.overview_state.current_path = videos_path.clone();
    app.selected_tab = ActiveTab::Storage;

    assert!(app.session.scanned_root.is_some());
    assert!(app.session.analysis_cache.is_some());
    assert_eq!(app.session.path_input, videos_path.display().to_string());
    assert_eq!(
        app.overview_state.category_filter,
        Some(disk_lens::models::FileCategory::Videos)
    );

    // 2. Trigger reset_to_all_drives
    app.reset_to_all_drives();

    // 3. Verify that all scoped state is cleared
    assert!(app.session.scanned_root.is_none());
    assert!(app.session.analysis_cache.is_none());
    assert!(app.session.is_idle());
    assert_eq!(app.session.path_input, home);
    assert_eq!(app.overview_state.category_filter, None);
    assert_eq!(app.overview_state.current_path, PathBuf::new());
    assert_eq!(app.selected_tab, ActiveTab::Storage);
    assert!(!app.storage_state.category_prompt.is_open);
}

#[test]
fn test_reset_to_all_drives_via_ui_render_cycle() {
    let mut app = DiskLensApp::default();

    let home = std::env::var("HOME").unwrap_or_else(|_| "/home".to_string());
    let videos_path = PathBuf::from(format!("{}/Videos", home));
    let mut root_node = FileNode::new_dir("Videos".to_string(), videos_path.clone(), None);
    root_node.children.push(FileNode::new_file(
        "clip.mp4".to_string(),
        videos_path.join("clip.mp4"),
        50_000_000,
        None,
    ));
    root_node.recalculate_stats();

    app.session.set_ready(Box::new(root_node));
    app.session.path_input = videos_path.display().to_string();
    app.selected_tab = ActiveTab::Storage;

    // Render frame with egui
    let ctx = egui::Context::default();
    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::Vec2::new(1280.0, 720.0),
    ));

    let _ = ctx.run(raw_input.clone(), |ctx| {
        app.render_app_ui(ctx);
    });

    // Scanned root is active
    assert!(app.session.scanned_root.is_some());

    // Call reset
    app.reset_to_all_drives();

    // Render next frame
    let _ = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });

    // Scanned root must now be None and view is in global mode
    assert!(app.session.scanned_root.is_none());
    assert_eq!(app.session.path_input, home);
}
