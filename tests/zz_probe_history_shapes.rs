// TEMPORARY DIAGNOSTIC — identifies which painted shape reaches the window's right edge
// while the History view is rendered. Delete after use.
use disk_lens::app::{ActiveTab, DiskLensApp};
use disk_lens::models::{AnalysisCache, FileNode};
use eframe::egui::{Pos2, Rect, Vec2};
use std::path::PathBuf;

fn node(name: &str, size: u64) -> FileNode {
    FileNode::new_file(
        name.to_string(),
        PathBuf::from(format!("/home/user/{name}")),
        size,
        None,
    )
}

#[test]
fn probe_history_shapes() {
    let ctx = eframe::egui::Context::default();
    let w = 1920.0;

    let mut root = node("large.dat", 10 * 1024 * 1024 * 1024);
    root.size = 10 * 1024 * 1024 * 1024;
    let cache = AnalysisCache::build(&root);

    let mut app = DiskLensApp::default();
    app.session.scanned_root = Some(Box::new(root));
    app.session.analysis_cache = Some(cache);
    app.selected_tab = ActiveTab::History;

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 900.0));
    let mut raw_input = eframe::egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let out = ctx.run(raw_input, |ctx| app.render_app_ui(ctx));

    println!("--- qualifying shapes (min.x>=200, w>100, h>=30) ---");
    for (i, s) in out.shapes.iter().enumerate() {
        let r = s.shape.visual_bounding_rect();
        if r.min.x >= 200.0 && r.width() > 100.0 && r.height() >= 30.0 {
            println!(
                "#{i:04} min=({:.1},{:.1}) max=({:.1},{:.1}) size=({:.1}x{:.1}) margin={:.1} kind={:?}",
                r.min.x, r.min.y, r.max.x, r.max.y, r.width(), r.height(),
                w - r.max.x,
                std::mem::discriminant(&s.shape)
            );
        }
    }
}
