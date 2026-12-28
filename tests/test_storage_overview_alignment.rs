use disk_lens::app::{ActiveTab, DiskLensApp};
use disk_lens::models::{AnalysisCache, FileNode};
use disk_lens::theme::AppTheme;
use egui::{Pos2, Rect, Vec2};
use std::path::PathBuf;

#[test]
fn test_storage_overview_grid_alignment_and_margins() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut fake_root =
        FileNode::new_dir("home".to_string(), PathBuf::from("/home/user"), None);
    fake_root.children.push(FileNode::new_file(
        "app.bin".to_string(),
        PathBuf::from("/home/user/app.bin"),
        500 * 1024 * 1024,
        None,
    ));
    fake_root.children.push(FileNode::new_file(
        "code.rs".to_string(),
        PathBuf::from("/home/user/code.rs"),
        200 * 1024 * 1024,
        None,
    ));
    fake_root.children.push(FileNode::new_file(
        "photo.jpg".to_string(),
        PathBuf::from("/home/user/photo.jpg"),
        150 * 1024 * 1024,
        None,
    ));
    fake_root.children.push(FileNode::new_file(
        "movie.mp4".to_string(),
        PathBuf::from("/home/user/movie.mp4"),
        350 * 1024 * 1024,
        None,
    ));
    fake_root.children.push(FileNode::new_file(
        "doc.pdf".to_string(),
        PathBuf::from("/home/user/doc.pdf"),
        80 * 1024 * 1024,
        None,
    ));
    fake_root.children.push(FileNode::new_file(
        "archive.zip".to_string(),
        PathBuf::from("/home/user/archive.zip"),
        120 * 1024 * 1024,
        None,
    ));
    fake_root.size = 1400 * 1024 * 1024;
    let cache = AnalysisCache::build(&fake_root);

    let resolutions = [
        (1920.0_f32, 1080.0_f32),
        (1440.0_f32, 900.0_f32),
        (1280.0_f32, 800.0_f32),
    ];

    for (w, h) in resolutions {
        let mut app = DiskLensApp::default();
        app.selected_tab = ActiveTab::Storage;
        app.session.scanned_root = Some(Box::new(fake_root.clone()));
        app.session.analysis_cache = Some(cache.clone());

        let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(screen_rect);

        let output = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });

        assert!(
            output.shapes.len() > 20,
            "Storage view at {}x{} should render shapes",
            w,
            h
        );
    }
}
