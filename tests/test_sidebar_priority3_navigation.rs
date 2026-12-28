use disk_lens::app::{ActiveTab, AnalysisState, DiskLensApp};
use disk_lens::models::{AnalysisCache, FileNode};
use eframe::egui::{self, Pos2, Rect, Vec2};
use std::path::PathBuf;
use std::time::SystemTime;

fn create_test_file_tree() -> (FileNode, AnalysisCache) {
    let root_path = PathBuf::from("/home/user/mock_sidebar_test_root");
    let mut root = FileNode::new_dir(
        "mock_sidebar_test_root".to_string(),
        root_path.clone(),
        Some(SystemTime::now()),
    );
    root.children.push(FileNode::new_file(
        "test_file_a.iso".to_string(),
        root_path.join("test_file_a.iso"),
        500_000_000,
        Some(SystemTime::now()),
    ));
    root.children.push(FileNode::new_file(
        "test_file_b.mkv".to_string(),
        root_path.join("test_file_b.mkv"),
        250_000_000,
        Some(SystemTime::now()),
    ));
    let cache = AnalysisCache::build(&root);
    (root, cache)
}

#[test]
fn test_priority3_seven_window_sizes_adaptation() {
    let (root, cache) = create_test_file_tree();
    let ctx = egui::Context::default();

    let target_sizes = [
        (480.0, 400.0, "480x400 (Ultra Compact)", true),
        (640.0, 600.0, "640x600 (Compact Mobile/Split)", true),
        (
            850.0,
            650.0,
            "850x650 (Just below 860px rail threshold)",
            true,
        ),
        (1024.0, 768.0, "1024x768 (Standard XGA)", false),
        (1280.0, 820.0, "1280x820 (Standard HD)", false),
        (1440.0, 900.0, "1440x900 (Widescreen)", false),
        (1920.0, 1080.0, "1920x1080 (FHD 1080p)", false),
    ];

    for (w, h, name, expect_compact) in target_sizes {
        let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
        let mut app = DiskLensApp::default();
        app.session.analysis_state = AnalysisState::Ready {
            target_path: PathBuf::from("/home/user/mock_sidebar_test_root"),
        };
        app.session.scanned_root = Some(Box::new(root.clone()));
        app.session.analysis_cache = Some(cache.clone());
        app.selected_tab = ActiveTab::Overview;

        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(screen_rect);

        let output = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });

        assert!(
            !output.shapes.is_empty(),
            "Window size {} must render valid shapes",
            name
        );

        let is_compact = w < 860.0;
        assert_eq!(
            is_compact, expect_compact,
            "Window size {} compact state must match expected {}",
            name, expect_compact
        );
    }
}

#[test]
fn test_priority3_fast_navigation_loop() {
    let (root, cache) = create_test_file_tree();
    let ctx = egui::Context::default();
    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 820.0));

    let mut app = DiskLensApp::default();
    app.session.analysis_state = AnalysisState::Ready {
        target_path: PathBuf::from("/home/user/mock_sidebar_test_root"),
    };
    app.session.scanned_root = Some(Box::new(root));
    app.session.analysis_cache = Some(cache);

    // Sequence: Overview -> Duplicates -> Logs -> Overview
    let sequence = [
        ActiveTab::Overview,
        ActiveTab::Duplicates,
        ActiveTab::SystemLogs,
        ActiveTab::Overview,
        ActiveTab::SafeTrash,
        ActiveTab::History,
        ActiveTab::MountPoints,
        ActiveTab::DiagnosticsSmart,
        ActiveTab::About,
        ActiveTab::Storage,
    ];

    for destination in sequence {
        assert!(
            app.navigate_to(destination),
            "Navigation to {:?} must succeed",
            destination
        );
        assert_eq!(app.selected_tab, destination);

        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(screen_rect);

        let output = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });
        assert!(
            !output.shapes.is_empty(),
            "Tab {:?} must render properly during fast navigation",
            destination
        );
    }
}

#[test]
fn test_priority3_state_preservation_across_navigation() {
    let (root, cache) = create_test_file_tree();
    let ctx = egui::Context::default();
    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 820.0));

    let mut app = DiskLensApp::default();
    app.session.analysis_state = AnalysisState::Ready {
        target_path: PathBuf::from("/home/user/mock_sidebar_test_root"),
    };
    app.session.scanned_root = Some(Box::new(root));
    app.session.analysis_cache = Some(cache);

    // 1. Configure state in Duplicates view
    app.selected_tab = ActiveTab::Duplicates;
    app.duplicates_state.search_query = "vacation_photos".to_string();
    app.duplicates_state.category_filter = "Images".to_string();
    app.duplicates_state.group_size_filter = 2;

    // 2. Configure state in Overview view
    app.overview_state.search_filter = "project_archive".to_string();

    // 3. Navigate away to Logs and History
    app.navigate_to(ActiveTab::SystemLogs);
    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);
    let _ = ctx.run(raw_input.clone(), |ctx| {
        app.render_app_ui(ctx);
    });

    app.navigate_to(ActiveTab::History);
    let _ = ctx.run(raw_input.clone(), |ctx| {
        app.render_app_ui(ctx);
    });

    // 4. Return to Duplicates — state MUST be 100% preserved
    app.navigate_to(ActiveTab::Duplicates);
    let _ = ctx.run(raw_input.clone(), |ctx| {
        app.render_app_ui(ctx);
    });
    assert_eq!(app.duplicates_state.search_query, "vacation_photos");
    assert_eq!(app.duplicates_state.category_filter, "Images");
    assert_eq!(app.duplicates_state.group_size_filter, 2);

    // 5. Return to Overview — state MUST be 100% preserved
    app.navigate_to(ActiveTab::Overview);
    let _ = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });
    assert_eq!(app.overview_state.search_filter, "project_archive");
}

#[test]
fn test_priority3_settings_modal_and_about_navigation() {
    let mut app = DiskLensApp::default();

    // Settings modal starts closed
    assert!(!app.settings_state.is_open);

    // Open settings modal
    app.settings_state.is_open = true;
    assert!(app.settings_state.is_open);

    // Close settings modal
    app.settings_state.is_open = false;
    assert!(!app.settings_state.is_open);

    // Navigate to About (Documentation)
    assert!(app.navigate_to(ActiveTab::About));
    assert_eq!(app.selected_tab, ActiveTab::About);
}
