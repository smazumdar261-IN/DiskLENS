use disk_lens::app::DiskLensApp;
use disk_lens::models::{FileCategory, ScanIssue, ScanIssueType, ScanProgress};
use disk_lens::theme::AppTheme;
use egui::{Pos2, Rect, Vec2};
use std::path::PathBuf;

#[test]
fn test_modal_redesign_layout_audit_across_resolutions() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    for width in [1100.0_f32, 1280.0, 1600.0, 1920.0] {
        let mut app = DiskLensApp::default();
        app.session.is_scanning = true;
        app.session.path_input = "/home/user".to_string();
        app.scanning_modal_state.open();

        app.session.progress = ScanProgress {
            scanned_files: 687_960,
            scanned_dirs: 32_100,
            scanned_bytes: 41_970_000_000,
            elapsed_secs: 42.0,
            is_paused: false,
            total_issues: 0,
            category_bytes: vec![
                (FileCategory::Documents, 15_000_000_000),
                (FileCategory::Videos, 12_000_000_000),
                (FileCategory::Code, 8_000_000_000),
                (FileCategory::Audio, 4_000_000_000),
                (FileCategory::Images, 2_000_000_000),
                (FileCategory::Archives, 970_000_000),
            ],
            recent_paths: vec![
                ("/home/user/projects/disk-lens/src".to_string(), 1.0),
                ("/home/user/Downloads/iso".to_string(), 2.0),
            ],
            top_dirs: vec![
                ("/home/user/.local/share".to_string(), 18_000_000_000),
                ("/home/user/Downloads".to_string(), 12_000_000_000),
            ],
            ..Default::default()
        };

        let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 1000.0));
        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(screen_rect);

        let output = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });

        assert!(
            output.shapes.len() > 60,
            "Width {width}: modal should render rich dashboard shapes"
        );
    }
}

#[test]
fn test_modal_redesign_completion_and_actions() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut app = DiskLensApp::default();
    app.session.is_scanning = true;
    app.session.path_input = "/home/user".to_string();
    app.scanning_modal_state.open();

    app.session.progress = ScanProgress {
        scanned_files: 1_234_567,
        scanned_dirs: 54_321,
        scanned_bytes: 64_600_000_000,
        elapsed_secs: 94.0,
        is_complete: true,
        ..Default::default()
    };

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 1000.0));
    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });

    assert!(
        output.shapes.len() > 60,
        "Complete modal should render full summary"
    );
}

#[test]
fn test_modal_redesign_with_issues_and_elevation() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut app = DiskLensApp::default();
    app.session.is_scanning = true;
    app.session.path_input = "/home/user".to_string();
    app.scanning_modal_state.open();

    app.session.progress = ScanProgress {
        scanned_files: 50_000,
        scanned_dirs: 2_000,
        scanned_bytes: 5_000_000_000,
        elapsed_secs: 10.0,
        total_issues: 3,
        issues: vec![ScanIssue {
            id: "issue_1".to_string(),
            path: PathBuf::from("/etc/sudoers.d"),
            issue_type: ScanIssueType::PermissionDenied,
            severity: "error",
            timestamp: "00:00:02".to_string(),
        }],
        ..Default::default()
    };

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 900.0));
    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });

    assert!(
        output.shapes.len() > 60,
        "Modal with issues should render issues and elevation action"
    );
}
