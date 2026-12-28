use disk_lens::app::{ActiveTab, DiskLensApp};
use disk_lens::theme::AppTheme;
use disk_lens::ui::home::sample;
use eframe::egui::{self, Pos2, Rect, Vec2};

#[test]
fn test_home_page_data_model() {
    let d = sample();
    assert!(!d.drive_name.is_empty(), "Drive name must not be empty");
    assert!(d.total > 0, "Total capacity must be > 0");
    assert!(d.used > 0, "Used bytes must be > 0");
    assert!(
        d.total_all_drives > 0,
        "Total capacity across all drives must be > 0"
    );
    assert!(
        d.used_all_drives > 0,
        "Used bytes across all drives must be > 0"
    );
    assert_eq!(d.cleanup.len(), 3, "Must have 3 cleanup opportunity items");
    assert_eq!(
        d.quick.len(),
        7,
        "Must have 7 quick targets (including Root (/))"
    );
    assert_eq!(d.quick[0].name, "Root (/)");
    assert_eq!(d.quick[0].path, "/");
    assert_eq!(d.largest.len(), 5, "Must have 5 largest files");
    assert!(!d.categories.is_empty(), "Must have categories");
}

#[test]
fn test_app_renders_redesigned_home_page() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut app = DiskLensApp::default();
    app.selected_tab = ActiveTab::Storage;

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 900.0));
    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });

    let mut texts: Vec<String> = Vec::new();
    for s in &output.shapes {
        if let egui::epaint::Shape::Text(t) = &s.shape {
            texts.push(t.galley.text().to_string());
        }
    }

    assert!(
        texts.iter().any(|t| t.contains("Main Drive")),
        "Must render Main Drive section in Home tab"
    );
    assert!(
        texts.iter().any(|t| t.contains("Storage breakdown")),
        "Must render Storage breakdown card"
    );
    assert!(
        texts.iter().any(|t| t.contains("Cleanup opportunities")),
        "Must render Cleanup opportunities card"
    );
    assert!(
        texts.iter().any(|t| t.contains("Largest files")),
        "Must render Largest files card"
    );
    assert!(
        texts
            .iter()
            .any(|t| t == "Scan" || t.contains("Start scan")),
        "Must render Scan block"
    );
    assert!(
        texts.iter().any(|t| t.contains("QUICK TARGETS")),
        "Must render QUICK TARGETS block"
    );
}

#[test]
fn test_home_page_right_margin_symmetry_with_other_views() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    for w in [800.0, 1024.0, 1280.0, 1472.0, 1600.0, 1920.0] {
        let mut app = DiskLensApp::default();
        app.selected_tab = ActiveTab::Storage;

        let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 900.0));
        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(screen_rect);

        let output = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });

        let mut right_edges: Vec<f32> = Vec::new();
        for s in &output.shapes {
            let rect = s.shape.visual_bounding_rect();
            // Look for major cards/panels in content area (beyond compact or expanded sidebar)
            if rect.min.x >= 50.0 && rect.width() > 200.0 && rect.height() >= 30.0 && rect.max.x < w
            {
                right_edges.push(rect.max.x);
            }
        }

        let max_right = right_edges.iter().copied().fold(0.0_f32, f32::max);
        let right_margin = w - max_right;

        // The right margin must be strictly ~24px (24.0 ± 2.0), exactly matching Volumes & History
        assert!(
            (right_margin - 24.0).abs() <= 2.0,
            "Home page right margin must be ~24px (found {:.1}px, max_right: {:.1}) at width {}",
            right_margin,
            max_right,
            w
        );
    }
}

#[test]
fn test_home_page_no_vertical_card_overlaps() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    for w in [1024.0, 1280.0, 1472.0, 1920.0] {
        let mut app = DiskLensApp::default();
        app.selected_tab = ActiveTab::Storage;

        let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 1080.0));
        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(screen_rect);

        let output = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });

        let mut scan_header_y = 0.0_f32;
        let mut storage_breakdown_y = 0.0_f32;
        let mut cleanup_opps_y = 0.0_f32;
        let mut largest_files_y = 0.0_f32;
        let mut scan_strip_y = 0.0_f32;

        for s in &output.shapes {
            if let egui::epaint::Shape::Text(t) = &s.shape {
                let text = t.galley.text();
                let y = t.pos.y;
                if text == "Scan" {
                    scan_header_y = y;
                } else if text == "Storage breakdown" {
                    storage_breakdown_y = y;
                } else if text == "Cleanup opportunities" {
                    cleanup_opps_y = y;
                } else if text == "Largest files" {
                    largest_files_y = y;
                } else if text.contains("Scanned")
                    || text.contains("Last scan")
                    || text.contains("Never scanned")
                {
                    // Check if it's the scan strip near the bottom
                    if y > scan_strip_y {
                        scan_strip_y = y;
                    }
                }
            }
        }

        // Hero's "Scan" header must be ABOVE "Storage breakdown"
        assert!(
            scan_header_y < storage_breakdown_y,
            "Hero 'Scan' (y={:.1}) must be above 'Storage breakdown' (y={:.1}) at width {}",
            scan_header_y,
            storage_breakdown_y,
            w
        );

        // "Storage breakdown" must be ABOVE "Last scan" status strip
        assert!(
            storage_breakdown_y < scan_strip_y,
            "'Storage breakdown' (y={:.1}) must be above Scan strip (y={:.1}) at width {}",
            storage_breakdown_y,
            scan_strip_y,
            w
        );

        // "Cleanup opportunities" must be ABOVE "Largest files"
        assert!(
            cleanup_opps_y < largest_files_y,
            "'Cleanup opportunities' (y={:.1}) must be above 'Largest files' (y={:.1}) at width {}",
            cleanup_opps_y,
            largest_files_y,
            w
        );

        // "Largest files" must be ABOVE "Last scan" status strip
        assert!(
            largest_files_y < scan_strip_y,
            "'Largest files' (y={:.1}) must be above Scan strip (y={:.1}) at width {}",
            largest_files_y,
            scan_strip_y,
            w
        );

        // Scan strip must be at least 200px below Hero
        assert!(
            scan_strip_y - scan_header_y > 400.0,
            "Scan strip (y={:.1}) must be well below hero (y={:.1}) at width {}",
            scan_strip_y,
            scan_header_y,
            w
        );
    }
}

#[test]
fn test_home_layout_audit_across_resolutions() {
    use disk_lens::ui::home::{sample, HomePage};
    use disk_lens::ui::layout_kit;
    use eframe::egui::{Context, Pos2, RawInput, Rect, Vec2};

    let ctx = Context::default();
    let home_data = sample();

    for w in [1100.0, 1280.0, 1600.0, 1920.0] {
        let mut home_page = HomePage::default();

        layout_kit::audit::begin();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 1013.0)));
        let _ = ctx.run(input, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                home_page.ui(ui, &home_data);
            });
        });
        let problems = layout_kit::audit::end();
        assert!(
            problems.is_empty(),
            "Home layout audit failed at width {w}: {problems:#?}"
        );
    }
}
