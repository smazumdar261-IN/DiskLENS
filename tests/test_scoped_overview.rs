use disk_lens::actions::MockFileSystem;
use disk_lens::app::{ActiveTab, DiskLensApp};
use disk_lens::models::FileNode;
use disk_lens::scanner::DefaultScanService;
use disk_lens::ui::overview_view::{OverviewAction, OverviewViewState};
use eframe::egui;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn test_overview_view_state_navigation_and_history() {
    let mut state = OverviewViewState::default();
    let root = PathBuf::from("/home/user");
    let pics = root.join("Pictures");
    let screenshots = pics.join("Screenshots");

    state.navigate_to(root.clone());
    assert_eq!(state.current_path, root);
    assert_eq!(state.history.len(), 1);
    assert_eq!(state.history_index, 0);

    state.navigate_to(pics.clone());
    assert_eq!(state.current_path, pics);
    assert_eq!(state.history.len(), 2);
    assert_eq!(state.history_index, 1);

    state.navigate_to(screenshots.clone());
    assert_eq!(state.current_path, screenshots);
    assert_eq!(state.history.len(), 3);
    assert_eq!(state.history_index, 2);

    // Test back navigation
    assert!(state.can_go_back());
    let prev = state.go_back();
    assert_eq!(prev, Some(pics.clone()));
    assert_eq!(state.current_path, pics);
    assert_eq!(state.history_index, 1);

    // Test forward navigation
    assert!(state.can_go_forward());
    let next = state.go_forward();
    assert_eq!(next, Some(screenshots.clone()));
    assert_eq!(state.current_path, screenshots);
    assert_eq!(state.history_index, 2);
}

#[test]
fn test_app_scoped_overview_navigation_and_rendering() {
    let mock_fs = Arc::new(MockFileSystem::new());
    let scan_service = Arc::new(DefaultScanService);
    let mut app = DiskLensApp::with_services(scan_service, mock_fs.clone());

    // Setup mock scanned root
    let root_path = PathBuf::from("/home/testuser");
    let pics_path = root_path.join("Pictures");
    let screen_path = pics_path.join("Screenshots");

    let mut root_node = FileNode::new_dir("testuser".to_string(), root_path.clone(), None);
    let mut pics_node = FileNode::new_dir("Pictures".to_string(), pics_path.clone(), None);
    let mut screen_node = FileNode::new_dir("Screenshots".to_string(), screen_path.clone(), None);

    screen_node.children.push(FileNode::new_file(
        "shot1.png".to_string(),
        screen_path.join("shot1.png"),
        500_000,
        None,
    ));
    screen_node.children.push(FileNode::new_file(
        "shot2.png".to_string(),
        screen_path.join("shot2.png"),
        1_200_000,
        None,
    ));
    screen_node.recalculate_stats();

    pics_node.children.push(screen_node);
    pics_node.recalculate_stats();

    root_node.children.push(pics_node);
    root_node.recalculate_stats();

    app.session.set_ready(Box::new(root_node));
    app.selected_tab = ActiveTab::Overview;

    // Run first frame to let egui render and initialize overview state
    let ctx = egui::Context::default();
    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::Vec2::new(1280.0, 720.0),
    ));
    let _ = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });

    // Initially scoped to root
    assert_eq!(app.overview_state.current_path, root_path);

    // Navigate to Pictures/Screenshots via OverviewAction
    app.handle_overview_action(OverviewAction::NavigateToPath(
        ActiveTab::Overview,
        screen_path.clone(),
    ));
    assert_eq!(app.overview_state.current_path, screen_path);

    // Verify open in file manager action
    app.handle_overview_action(OverviewAction::OpenInFileManager(screen_path.clone()));
    assert_eq!(
        mock_fs.opened_paths.lock().unwrap().as_slice(),
        &[screen_path.clone()]
    );

    // Render in an egui context across various resolutions to ensure stability
    for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (800.0, 600.0)] {
        let ctx = egui::Context::default();
        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::new(w, h),
        ));
        let _ = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });
    }

    // Now navigate back to root
    app.handle_overview_action(OverviewAction::NavigateToPath(
        ActiveTab::Overview,
        root_path.clone(),
    ));
    assert_eq!(app.overview_state.current_path, root_path);
}
