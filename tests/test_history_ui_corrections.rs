use disk_lens::app::{ActiveTab, DiskLensApp};
use disk_lens::models::{AnalysisCache, FileNode};
use eframe::egui::{self, Pos2, Rect, Vec2};
use std::path::PathBuf;

#[test]
fn test_history_ui_corrections_layout() {
    let ctx = egui::Context::default();
    let mut fake_root = FileNode::new_dir(
        "user".to_string(),
        PathBuf::from("/home/user"),
        None,
    );
    fake_root.children.push(FileNode::new_file(
        "large.dat".to_string(),
        PathBuf::from("/home/user/large.dat"),
        10 * 1024 * 1024 * 1024,
        None,
    ));
    fake_root.size = 10 * 1024 * 1024 * 1024;
    let cache = AnalysisCache::build(&fake_root);

    for (w, h) in [(1920.0, 1080.0), (1280.0, 720.0), (800.0, 600.0)] {
        let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));

        let mut app = DiskLensApp::default();
        app.session.scanned_root = Some(Box::new(fake_root.clone()));
        app.session.analysis_cache = Some(cache.clone());
        app.selected_tab = ActiveTab::History;

        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(screen_rect);

        let output = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });

        assert!(
            !output.shapes.is_empty(),
            "History view must render shapes at {}x{}",
            w,
            h
        );

        for kind in [
            "trend-chart",
            "expanding-dirs",
            "shrinking-areas",
            "compare-scans",
            "snapshots",
            "storage-history",
        ] {
            let texture_id = egui::Id::new(("history_icon_texture", kind));
            let has_texture = ctx.data(|d| d.get_temp::<egui::TextureHandle>(texture_id).is_some());
            assert!(
                has_texture,
                "Texture for History icon '{}' must be cached in egui context at {}x{}",
                kind, w, h
            );
        }
    }
}

#[test]
fn test_history_svg_icons_load() {
    let icons: &[(&str, &[u8])] = &[
        (
            "total-scans",
            include_bytes!("../assets/history-icons/total-scans.svg"),
        ),
        (
            "net-change",
            include_bytes!("../assets/history-icons/net-change.svg"),
        ),
        (
            "daily-growth",
            include_bytes!("../assets/history-icons/daily-growth.svg"),
        ),
        (
            "largest-increase",
            include_bytes!("../assets/history-icons/largest-increase.svg"),
        ),
        (
            "largest-decrease",
            include_bytes!("../assets/history-icons/largest-decrease.svg"),
        ),
        (
            "current-usage",
            include_bytes!("../assets/history-icons/current-usage.svg"),
        ),
        (
            "trend-chart",
            include_bytes!("../assets/history-icons/trend-chart.svg"),
        ),
        (
            "expanding-dirs",
            include_bytes!("../assets/history-icons/expanding-dirs.svg"),
        ),
        (
            "shrinking-areas",
            include_bytes!("../assets/history-icons/shrinking-areas.svg"),
        ),
        (
            "compare-scans",
            include_bytes!("../assets/history-icons/compare-scans.svg"),
        ),
        (
            "snapshots",
            include_bytes!("../assets/history-icons/snapshots.svg"),
        ),
        (
            "storage-history",
            include_bytes!("../assets/history-icons/storage-history.svg"),
        ),
    ];

    assert_eq!(icons.len(), 12, "Must have exactly 12 History SVG icons");

    for (name, bytes) in icons {
        let res = egui_extras::image::load_svg_bytes_with_size(
            bytes,
            Some(eframe::egui::SizeHint::Size(64, 64)),
        );
        assert!(
            res.is_ok(),
            "Failed to load SVG for {}: {:?}",
            name,
            res.err()
        );
    }
}

#[test]
fn test_history_svg_contrast_and_colors() {
    let net_change = include_str!("../assets/history-icons/net-change.svg");
    assert!(
        net_change.contains("#FF6B6B") || net_change.contains("#FFA8A8"),
        "net-change must use bright coral/neon red"
    );

    let largest_increase = include_str!("../assets/history-icons/largest-increase.svg");
    assert!(
        largest_increase.contains("#F0ABFC") || largest_increase.contains("#FFFFFF"),
        "largest-increase must use bright neon purple/magenta"
    );

    let trend_chart = include_str!("../assets/history-icons/trend-chart.svg");
    assert!(
        trend_chart.contains("#38BDF8"),
        "trend-chart must use bright cyan"
    );

    let compare_scans = include_str!("../assets/history-icons/compare-scans.svg");
    assert!(
        compare_scans.contains("#A78BFA"),
        "compare-scans must use bright violet/indigo"
    );

    let expanding_dirs = include_str!("../assets/history-icons/expanding-dirs.svg");
    assert!(
        expanding_dirs.contains("expBg") && expanding_dirs.contains("#fb7185"),
        "expanding-dirs must contain exact custom red/rose gradient definition"
    );

    let shrinking_areas = include_str!("../assets/history-icons/shrinking-areas.svg");
    assert!(
        shrinking_areas.contains("shkBg") && shrinking_areas.contains("#2dd4bf"),
        "shrinking-areas must contain exact custom teal/emerald gradient definition"
    );

    let storage_history = include_str!("../assets/history-icons/storage-history.svg");
    assert!(
        storage_history.contains("histBg")
            && storage_history.contains("histBlue")
            && storage_history.contains("histCyan")
            && storage_history.contains("width=\"32\"")
            && storage_history.contains("height=\"32\"")
            && storage_history.contains("#1e3a8a")
            && storage_history.contains("#0f172a")
            && storage_history.contains("#60a5fa")
            && storage_history.contains("#2563eb")
            && storage_history.contains("#38bdf8")
            && storage_history.contains("#0284c7")
            && storage_history.contains("rx=\"7\"")
            && !storage_history.contains("<circle cx=\"16\""),
        "storage-history must preserve exact dimensions and custom gradients in a pure square with rounded corners"
    );
}

#[test]
fn test_history_table_alignment_exact_bounds() {
    let ctx = egui::Context::default();
    let mut fake_root = FileNode::new_dir(
        "user".to_string(),
        PathBuf::from("/home/user"),
        None,
    );
    fake_root.children.push(FileNode::new_file(
        "large.dat".to_string(),
        PathBuf::from("/home/user/large.dat"),
        10 * 1024 * 1024 * 1024,
        None,
    ));
    fake_root.size = 10 * 1024 * 1024 * 1024;
    let cache = AnalysisCache::build(&fake_root);

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1732.0, 2400.0));
    let mut app = DiskLensApp::default();
    app.session.scanned_root = Some(Box::new(fake_root.clone()));
    app.session.analysis_cache = Some(cache.clone());
    app.selected_tab = ActiveTab::History;

    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });

    assert!(!output.shapes.is_empty(), "Shapes must render");
    let mut header_x_coords = std::collections::HashMap::new();
    for s in &output.shapes {
        if let egui::epaint::Shape::Text(t) = &s.shape {
            let str_val = &t.galley.job.text;
            if [
                "Directory",
                "Previous",
                "Current",
                "Change",
                "% Change",
                "Actions",
            ]
            .contains(&str_val.as_str())
            {
                header_x_coords.entry(str_val.clone()).or_insert(t.pos.x);
            }
        }
    }
    assert!(
        header_x_coords["Directory"] < header_x_coords["Previous"],
        "Directory must be before Previous"
    );
    assert!(
        header_x_coords["Previous"] < header_x_coords["Current"],
        "Previous must be before Current"
    );
    assert!(
        header_x_coords["Current"] < header_x_coords["Change"],
        "Current must be before Change"
    );
    assert!(
        header_x_coords["Change"] < header_x_coords["% Change"],
        "Change must be before % Change"
    );
    assert!(
        header_x_coords["% Change"] < header_x_coords["Actions"],
        "% Change must be before Actions"
    );

    // Verify Recent Storage Snapshots table header order
    let mut snap_headers = std::collections::HashMap::new();
    for s in &output.shapes {
        if let egui::epaint::Shape::Text(t) = &s.shape {
            let str_val = &t.galley.job.text;
            if [
                "Scan Date / Time ˅",
                "Target Path",
                "Total Size",
                "Delta",
                "Status ˅",
                "Duration",
                "Actions ˅",
            ]
            .contains(&str_val.as_str())
            {
                snap_headers.entry(str_val.clone()).or_insert(t.pos.x);
            }
        }
    }

    assert!(
        snap_headers["Scan Date / Time ˅"] < snap_headers["Target Path"],
        "Scan Date / Time ˅ must be before Target Path"
    );
    assert!(
        snap_headers["Target Path"] < snap_headers["Total Size"],
        "Target Path must be before Total Size"
    );
    assert!(
        snap_headers["Total Size"] < snap_headers["Delta"],
        "Total Size must be before Delta"
    );
    assert!(
        snap_headers["Delta"] < snap_headers["Status ˅"],
        "Delta must be before Status ˅"
    );
    assert!(
        snap_headers["Status ˅"] < snap_headers["Duration"],
        "Status ˅ must be before Duration"
    );
    assert!(
        snap_headers["Duration"] < snap_headers["Actions ˅"],
        "Duration must be before Actions ˅"
    );
}

#[test]
fn test_kpi_metric_cards_exact_reference_compliance() {
    let ctx = egui::Context::default();
    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0));
    let mut app = DiskLensApp::default();
    app.selected_tab = ActiveTab::History;

    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });

    assert!(!output.shapes.is_empty(), "Must render shapes");

    // Collect card rects (filled with Color32::from_rgb(13, 20, 35))
    let mut card_rects = Vec::new();
    let mut circles = Vec::new();
    let mut texts = Vec::new();

    fn inspect_shape(
        s: &egui::epaint::Shape,
        cards: &mut Vec<Rect>,
        circles: &mut Vec<(Pos2, f32)>,
        texts: &mut Vec<(String, Pos2)>,
    ) {
        match s {
            egui::epaint::Shape::Mesh(m) => {
                let bounds = m.calc_bounds();
                if (bounds.height() - 126.0).abs() < 1.0 {
                    cards.push(bounds);
                }
            }
            egui::epaint::Shape::Rect(r) => {
                if (r.rect.height() - 126.0).abs() < 1.0 {
                    cards.push(r.rect);
                }
            }
            egui::epaint::Shape::Circle(c) => {
                if (c.radius - 18.0).abs() < 1.0 && c.center.y > 100.0 {
                    circles.push((c.center, c.radius));
                }
            }
            egui::epaint::Shape::Text(t) => {
                texts.push((t.galley.job.text.clone(), t.pos));
            }
            egui::epaint::Shape::Vec(v) => {
                for nested in v {
                    inspect_shape(nested, cards, circles, texts);
                }
            }
            _ => {}
        }
    }

    for s in &output.shapes {
        inspect_shape(&s.shape, &mut card_rects, &mut circles, &mut texts);
    }

    // Exactly 5 cards rendered
    assert_eq!(
        card_rects.len(),
        5,
        "Expected exactly 5 KPI metric cards, found {}",
        card_rects.len()
    );
    for rect in &card_rects {
        assert_eq!(rect.height(), 126.0, "Card height must be 126.0px");
        assert!(rect.width() > 100.0, "Card width must be > 100.0px");
    }

    // Ensure all 5 card titles are present per Brief §6.2
    let titles = [
        "LATEST SCAN",
        "NET CHANGE",
        "DAYS UNTIL FULL",
        "RECLAIMABLE",
        "TOP GROWER",
    ];
    for title in &titles {
        assert!(
            texts.iter().any(|(t, _)| t == title),
            "Card title '{}' must be rendered",
            title
        );
    }

    // Ensure Net change card renders subtext with "of"
    assert!(
        texts.iter().any(|(t, _)| t.contains("of")),
        "Net Change card must render subtext with target ('of')"
    );

    // Export render data for visual verification
    let mut render_items = Vec::new();
    for c in &card_rects {
        render_items.push(format!(
            "{{\"type\":\"card\",\"left\":{},\"top\":{},\"width\":{},\"height\":{}}}",
            c.left(),
            c.top(),
            c.width(),
            c.height()
        ));
    }
    for (center, radius) in &circles {
        render_items.push(format!(
            "{{\"type\":\"badge\",\"cx\":{},\"cy\":{},\"r\":{}}}",
            center.x, center.y, radius
        ));
    }
    for (t, pos) in &texts {
        if pos.y >= 100.0 && pos.y <= 190.0 {
            render_items.push(format!(
                "{{\"type\":\"text\",\"text\":\"{}\",\"x\":{},\"y\":{}}}",
                t.replace('"', "\\\""),
                pos.x,
                pos.y
            ));
        }
    }
    let json_str = format!("[{}]", render_items.join(","));
    let _ = std::fs::write("/tmp/kpi_render_data.json", json_str);
}

#[test]
fn test_history_chart_metric_and_style_toggles() {
    let ctx = egui::Context::default();
    let mut fake_root = FileNode::new_dir(
        "user".to_string(),
        PathBuf::from("/home/user"),
        None,
    );
    fake_root.children.push(FileNode::new_file(
        "large.dat".to_string(),
        PathBuf::from("/home/user/large.dat"),
        10 * 1024 * 1024 * 1024,
        None,
    ));
    fake_root.size = 10 * 1024 * 1024 * 1024;
    let cache = AnalysisCache::build(&fake_root);

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 1200.0));

    // Test combinations of metric (0..=3) and style (0..=2)
    for metric_idx in 0..=3 {
        for style_idx in 0..=2 {
            let mut app = DiskLensApp::default();
            app.session.scanned_root = Some(Box::new(fake_root.clone()));
            app.session.analysis_cache = Some(cache.clone());
            app.selected_tab = ActiveTab::History;
            app.history_state.selected_chart_metric = metric_idx;
            app.history_state.selected_chart_type = style_idx;

            let mut raw_input = egui::RawInput::default();
            raw_input.screen_rect = Some(screen_rect);

            let output = ctx.run(raw_input, |ctx| {
                app.render_app_ui(ctx);
            });

            assert!(
                !output.shapes.is_empty(),
                "Must render shapes for metric {} style {}",
                metric_idx,
                style_idx
            );

            // Verify that the redundant dummy calendar icon button is not in chart toolbar (total 1 exists in entire app: page filter header, as global header calendar button was removed)
            let cal_count = output
                .shapes
                .iter()
                .filter(|s| {
                    if let egui::epaint::Shape::Text(t) = &s.shape {
                        t.galley.job.text == "📅"
                    } else {
                        false
                    }
                })
                .count();
            assert_eq!(
                cal_count,
                1,
                "Should only have 1 calendar button (page filter header only), not duplicated in chart toolbar"
            );

            // In Bar mode (style 2), check that rectangular bar shapes are rendered in the chart
            if style_idx == 2 {
                let rect_count = output
                    .shapes
                    .iter()
                    .filter(|s| matches!(&s.shape, egui::epaint::Shape::Rect(_)))
                    .count();
                assert!(
                    rect_count > 10,
                    "Bar mode must render distinct bar rectangles"
                );
            }

            // In Area mode (style 1), check that a mesh is rendered for the gradient fill
            if style_idx == 1 {
                let mesh_count = output
                    .shapes
                    .iter()
                    .filter(|s| matches!(&s.shape, egui::epaint::Shape::Mesh(_)))
                    .count();
                assert!(
                    mesh_count >= 1,
                    "Area mode must render glowing gradient area mesh"
                );
            }
        }
    }
}

#[test]
fn test_history_view_right_margin_symmetry_with_other_views() {
    let ctx = egui::Context::default();
    let mut fake_root = FileNode::new_dir(
        "user".to_string(),
        PathBuf::from("/home/user"),
        None,
    );
    fake_root.children.push(FileNode::new_file(
        "large.dat".to_string(),
        PathBuf::from("/home/user/large.dat"),
        10 * 1024 * 1024 * 1024,
        None,
    ));
    fake_root.size = 10 * 1024 * 1024 * 1024;
    let cache = AnalysisCache::build(&fake_root);

    // Test a wide gamut of screen widths including narrow, standard, custom, and full-screen breakpoints
    for w in [
        700.0, 800.0, 960.0, 1024.0, 1150.0, 1200.0, 1280.0, 1350.0, 1400.0, 1600.0, 1920.0,
    ] {
        let mut app_history = DiskLensApp::default();
        app_history.session.scanned_root = Some(Box::new(fake_root.clone()));
        app_history.session.analysis_cache = Some(cache.clone());
        app_history.selected_tab = ActiveTab::History;

        let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 900.0));
        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(screen_rect);

        let out_history = ctx.run(raw_input, |ctx| {
            app_history.render_app_ui(ctx);
        });

        let mut history_rights: Vec<f32> = Vec::new();
        let mut compare_card_right = None;
        for s in &out_history.shapes {
            let rect = s.shape.visual_bounding_rect();
            if rect.min.x >= 200.0
                && rect.width() > 100.0
                && rect.height() >= 30.0
                && rect.max.x < w
            {
                history_rights.push(rect.max.x);
                if rect.width() > 300.0 {
                    if let egui::epaint::Shape::Rect(r) = &s.shape {
                        if r.stroke.color == egui::Color32::from_rgba_unmultiplied(168, 85, 247, 85)
                        {
                            compare_card_right = Some(r.rect.max.x);
                        }
                    }
                }
            }
        }
        let history_max_right = history_rights.iter().copied().fold(0.0_f32, f32::max);
        let history_margin = w - history_max_right;

        // History right margin must be consistent and never clip or touch the right window edge
        assert!(
            (history_margin - 24.0).abs() <= 2.0,
            "History right margin must be ~24px (found {:.1}px) at width {}",
            history_margin,
            w
        );

        // Explicitly assert that Compare Scans card respects the 24px right margin
        if let Some(cr) = compare_card_right {
            let compare_margin = w - cr;
            assert!(
                (compare_margin - 24.0).abs() <= 1.0,
                "Compare Scans card right margin must be exactly ~24px (found {:.1}px, card max_x: {:.1}) at width {}",
                compare_margin,
                cr,
                w
            );
        }
    }
}

#[test]
fn test_change_cards_no_duplicate_scroll_id_and_enlarged_badge() {
    let ctx = egui::Context::default();
    let mut fake_root = FileNode::new_dir(
        "user".to_string(),
        PathBuf::from("/home/user"),
        None,
    );
    fake_root.children.push(FileNode::new_file(
        "large.dat".to_string(),
        PathBuf::from("/home/user/large.dat"),
        10 * 1024 * 1024 * 1024,
        None,
    ));
    fake_root.size = 10 * 1024 * 1024 * 1024;
    let cache = AnalysisCache::build(&fake_root);

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 1200.0));
    let mut app = DiskLensApp::default();
    app.session.scanned_root = Some(Box::new(fake_root.clone()));
    app.session.analysis_cache = Some(cache.clone());
    app.selected_tab = ActiveTab::History;

    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });

    // Verify that NO duplicate scroll area ID warning text appears anywhere on the screen
    for s in &output.shapes {
        if let egui::epaint::Shape::Text(t) = &s.shape {
            let str_val = &t.galley.job.text;
            assert!(
                !str_val.contains("First use of scroll area ID"),
                "UI must not contain duplicate scroll area ID warnings, found: {}",
                str_val
            );
            assert!(
                !str_val.contains("duplicate scroll area ID"),
                "UI must not contain duplicate scroll area ID warnings, found: {}",
                str_val
            );
        }
    }

    // Verify badge images/textures for expanding-dirs and shrinking-areas are rendered at enlarged size >= 32px
    let mut badge_sizes = Vec::new();
    for s in &output.shapes {
        if let egui::epaint::Shape::Mesh(m) = &s.shape {
            // Mesh rect bounds
            let w = m.calc_bounds().width();
            let h = m.calc_bounds().height();
            if (w - 34.0).abs() < 1.0 && (h - 34.0).abs() < 1.0 {
                badge_sizes.push((w, h));
            }
        }
    }
    // Should render two enlarged 34x34 SVG badges (Expanding Directories & Shrinking Areas)
    assert!(
        badge_sizes.len() >= 2,
        "Expanding Directories and Shrinking Areas should have badges rendered at enlarged 34x34 dimension (found: {:?})",
        badge_sizes
    );
}

#[test]
fn test_compare_card_right_margin_alignment() {
    let ctx = egui::Context::default();
    let mut fake_root = FileNode::new_dir(
        "user".to_string(),
        PathBuf::from("/home/user"),
        None,
    );
    fake_root.children.push(FileNode::new_file(
        "large.dat".to_string(),
        PathBuf::from("/home/user/large.dat"),
        10 * 1024 * 1024 * 1024,
        None,
    ));
    fake_root.size = 10 * 1024 * 1024 * 1024;
    let cache = AnalysisCache::build(&fake_root);

    let screen_width = 1920.0_f32;
    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(screen_width, 1080.0));
    let mut app = DiskLensApp::default();
    app.session.scanned_root = Some(Box::new(fake_root.clone()));
    app.session.analysis_cache = Some(cache.clone());
    app.selected_tab = ActiveTab::History;

    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });

    // Find the right coordinate of the "⇄ Compare Scans" button text
    let mut compare_button_max_x = 0.0_f32;
    for s in &output.shapes {
        if let egui::epaint::Shape::Text(t) = &s.shape {
            if t.galley.job.text.contains("Compare Scans") {
                let text_right = t.pos.x + t.galley.rect.width();
                if text_right > compare_button_max_x {
                    compare_button_max_x = text_right;
                }
            }
        }
    }

    // On 1920px screen, the card right border is around 1896px.
    // The "Compare Scans" button text should be right-aligned near the right edge of the card (> 1800px).
    // Previously, it stopped at ~1450px, leaving a massive ~400px empty void.
    assert!(
        compare_button_max_x > 1800.0,
        "Compare Scans button must align to the far right margin (found max_x: {:.1}px, expected > 1800px)",
        compare_button_max_x
    );
}

#[test]
fn test_compare_card_vertical_alignment() {
    let ctx = egui::Context::default();
    let mut fake_root = FileNode::new_dir(
        "user".to_string(),
        PathBuf::from("/home/user"),
        None,
    );
    fake_root.children.push(FileNode::new_file(
        "large.dat".to_string(),
        PathBuf::from("/home/user/large.dat"),
        10 * 1024 * 1024 * 1024,
        None,
    ));
    fake_root.size = 10 * 1024 * 1024 * 1024;
    let cache = AnalysisCache::build(&fake_root);

    let screen_w = 1920.0_f32;
    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(screen_w, 1080.0));
    let mut app = DiskLensApp::default();
    app.session.scanned_root = Some(Box::new(fake_root.clone()));
    app.session.analysis_cache = Some(cache.clone());
    app.selected_tab = ActiveTab::History;

    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });

    let mut text_centers: Vec<(&str, f32)> = Vec::new();
    for s in &output.shapes {
        if let egui::epaint::Shape::Text(t) = &s.shape {
            let str_val = &t.galley.job.text;
            if t.pos.y > 200.0
                && ["7 Days", "30 Days", "6 Months", "1 Year"]
                    .iter()
                    .any(|k| str_val == *k)
            {
                let center_y = t.pos.y + t.galley.rect.height() * 0.5;
                text_centers.push((str_val.as_str(), center_y));
            }
        }
    }

    assert!(
        !text_centers.is_empty(),
        "Compare toolbar texts must be present"
    );
    let baseline_y = text_centers[0].1;
    for (label, cy) in &text_centers {
        assert!(
            (cy - baseline_y).abs() <= 1.0,
            "Toolbar text '{}' vertical center ({:.2}) must align with baseline ({:.2})",
            label,
            cy,
            baseline_y
        );
    }
}

#[test]
fn test_snapshot_selection_and_compare_synchronization() {
    let ctx = egui::Context::default();
    let mut fake_root = FileNode::new_dir(
        "user".to_string(),
        PathBuf::from("/home/user"),
        None,
    );
    fake_root.children.push(FileNode::new_file(
        "large.dat".to_string(),
        PathBuf::from("/home/user/large.dat"),
        10 * 1024 * 1024 * 1024,
        None,
    ));
    fake_root.size = 10 * 1024 * 1024 * 1024;
    let cache = AnalysisCache::build(&fake_root);

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 1200.0));
    let mut app = DiskLensApp::default();
    app.session.scanned_root = Some(Box::new(fake_root.clone()));
    app.session.analysis_cache = Some(cache.clone());
    app.selected_tab = ActiveTab::History;

    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    // Initial render: NO snapshots selected by default
    let output_initial = ctx.run(raw_input.clone(), |ctx| {
        app.render_app_ui(ctx);
    });
    assert!(
        app.history_state.selected_snapshot_ids.is_empty(),
        "Initially NO snapshots should be selected by default"
    );

    // Check that table header has check column "✓" before "#" and "Scan Date / Time"
    let mut check_x = None;
    let mut date_x = None;
    let mut has_initial_compare_btn = false;

    for s in &output_initial.shapes {
        if let egui::epaint::Shape::Text(t) = &s.shape {
            let str_val = &t.galley.job.text;
            if str_val == "✓" {
                check_x = Some(t.pos.x);
            }
            if str_val.contains("Scan Date") {
                date_x = Some(t.pos.x);
            }
            if str_val.contains("Compare Selected") {
                has_initial_compare_btn = true;
            }
        }
    }

    assert!(
        check_x.is_some(),
        "Checkbox column '✓' must be present in snapshot table header"
    );
    assert!(date_x.is_some(), "Scan Date column must be present");
    assert!(
        check_x.unwrap() < date_x.unwrap(),
        "Checkbox column '✓' must precede Scan Date column"
    );
    assert!(
        !has_initial_compare_btn,
        "No 'Compare Selected' button should appear before user selects snapshots"
    );

    // Now select 2 snapshots explicitly (user selection)
    app.history_state
        .selected_snapshot_ids
        .insert("snap-100".to_string());
    app.history_state
        .selected_snapshot_ids
        .insert("snap-99".to_string());

    let output_selected = ctx.run(raw_input.clone(), |ctx| {
        app.render_app_ui(ctx);
    });

    let mut has_compare_selected_btn = false;
    let mut has_selection_subtitle = false;

    for s in &output_selected.shapes {
        if let egui::epaint::Shape::Text(t) = &s.shape {
            let str_val = &t.galley.job.text;
            if str_val.contains("Compare Selected (2)") {
                has_compare_selected_btn = true;
            }
            if str_val.contains("2 snapshots selected in table below") {
                has_selection_subtitle = true;
            }
        }
    }

    assert!(
        has_compare_selected_btn,
        "Snapshot header must render '⇄ Compare Selected (2)' button when 2 are selected"
    );
    assert!(
        has_selection_subtitle,
        "Compare Scans toolbar must indicate '2 snapshots selected in table below'"
    );
}

#[test]
fn test_snapshot_multi_selection_and_clear_behavior() {
    let ctx = egui::Context::default();
    let mut fake_root = FileNode::new_dir(
        "user".to_string(),
        PathBuf::from("/home/user"),
        None,
    );
    fake_root.children.push(FileNode::new_file(
        "large.dat".to_string(),
        PathBuf::from("/home/user/large.dat"),
        10 * 1024 * 1024 * 1024,
        None,
    ));
    fake_root.size = 10 * 1024 * 1024 * 1024;
    let cache = AnalysisCache::build(&fake_root);

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 1200.0));
    let mut app = DiskLensApp::default();
    app.session.scanned_root = Some(Box::new(fake_root.clone()));
    app.session.analysis_cache = Some(cache.clone());
    app.selected_tab = ActiveTab::History;

    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    // 1. Initial render: 0 snapshots automatically selected
    let output_initial = ctx.run(raw_input.clone(), |ctx| {
        app.render_app_ui(ctx);
    });
    assert_eq!(
        app.history_state.selected_snapshot_ids.len(),
        0,
        "Initially 0 snapshots selected by default"
    );

    let mut found_initial_clear_btn = false;
    let mut found_initial_compare_btn = false;
    for s in &output_initial.shapes {
        if let egui::epaint::Shape::Text(t) = &s.shape {
            let text = &t.galley.job.text;
            if text.contains("✕ Clear") {
                found_initial_clear_btn = true;
            }
            if text.contains("Compare Selected") {
                found_initial_compare_btn = true;
            }
        }
    }
    assert!(
        !found_initial_clear_btn,
        "✕ Clear button should not appear when no snapshots are selected"
    );
    assert!(
        !found_initial_compare_btn,
        "Compare Selected button should not appear when no snapshots are selected"
    );

    // 2. Select snapshots
    app.history_state
        .selected_snapshot_ids
        .insert("snap-1".to_string());
    app.history_state
        .selected_snapshot_ids
        .insert("snap-2".to_string());

    let _output_two = ctx.run(raw_input.clone(), |ctx| {
        app.render_app_ui(ctx);
    });
    assert_eq!(app.history_state.selected_snapshot_ids.len(), 2);

    // 3. Clear selection: verify selection becomes empty and stays empty on subsequent frame
    app.history_state.selected_snapshot_ids.clear();
    let output_cleared = ctx.run(raw_input.clone(), |ctx| {
        app.render_app_ui(ctx);
    });
    assert!(
        app.history_state.selected_snapshot_ids.is_empty(),
        "Selection must stay completely empty after clear, without re-populating"
    );

    let mut found_clear_btn = false;
    let mut found_compare_btn = false;
    for s in &output_cleared.shapes {
        if let egui::epaint::Shape::Text(t) = &s.shape {
            let text = &t.galley.job.text;
            if text.contains("✕ Clear") {
                found_clear_btn = true;
            }
            if text.contains("Compare Selected") {
                found_compare_btn = true;
            }
        }
    }
    assert!(
        !found_clear_btn,
        "✕ Clear button should not appear when no snapshots are selected"
    );
    assert!(
        !found_compare_btn,
        "Compare Selected button should not appear when no snapshots are selected"
    );

    // 3. Multi-selection: Select 3 snapshots
    app.history_state
        .selected_snapshot_ids
        .insert("snap-1".to_string());
    app.history_state
        .selected_snapshot_ids
        .insert("snap-2".to_string());
    app.history_state
        .selected_snapshot_ids
        .insert("snap-3".to_string());

    let output_three = ctx.run(raw_input.clone(), |ctx| {
        app.render_app_ui(ctx);
    });
    assert_eq!(
        app.history_state.selected_snapshot_ids.len(),
        3,
        "User must be able to select 3 or more snapshots"
    );

    let mut found_compare_three = false;
    let mut found_subtitle_three = false;
    for s in &output_three.shapes {
        if let egui::epaint::Shape::Text(t) = &s.shape {
            let text = &t.galley.job.text;
            if text.contains("Compare Selected (3)") {
                found_compare_three = true;
            }
            if text.contains("3 snapshots selected in table below") {
                found_subtitle_three = true;
            }
        }
    }
    assert!(
        found_compare_three,
        "Should render '⇄ Compare Selected (3)' when 3 snapshots are selected"
    );
    assert!(
        found_subtitle_three,
        "Toolbar subtitle should indicate '3 snapshots selected in table below'"
    );
}

#[test]
fn test_history_modernization_semantics_and_subtitles() {
    let ctx = egui::Context::default();
    let mut fake_root = FileNode::new_dir(
        "user".to_string(),
        PathBuf::from("/home/user"),
        None,
    );
    fake_root.children.push(FileNode::new_file(
        "large.dat".to_string(),
        PathBuf::from("/home/user/large.dat"),
        10 * 1024 * 1024 * 1024,
        None,
    ));
    fake_root.size = 10 * 1024 * 1024 * 1024;
    let cache = AnalysisCache::build(&fake_root);

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 1200.0));
    let mut app = DiskLensApp::default();
    app.session.scanned_root = Some(Box::new(fake_root.clone()));
    app.session.analysis_cache = Some(cache.clone());
    app.selected_tab = ActiveTab::History;

    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });

    let mut has_expanding_subtitle = false;
    let mut has_shrinking_subtitle = false;

    for s in &output.shapes {
        if let egui::epaint::Shape::Text(t) = &s.shape {
            let str_val = &t.galley.job.text;
            if str_val.contains("Largest increases by size change") {
                has_expanding_subtitle = true;
            }
            if str_val.contains("Largest decreases by size change") {
                has_shrinking_subtitle = true;
            }
        }
    }

    assert!(
        has_expanding_subtitle,
        "Expanding directories card must display informative subtitle"
    );
    assert!(
        has_shrinking_subtitle,
        "Shrinking areas card must display informative subtitle"
    );
}

#[test]
fn test_history_layout_audit_across_resolutions() {
    use disk_lens::ui::layout_kit;

    let ctx = egui::Context::default();

    for w in [1100.0, 1280.0, 1600.0, 1920.0] {
        let mut app = DiskLensApp::default();
        app.selected_tab = ActiveTab::History;

        layout_kit::audit::begin();
        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 1013.0)));

        let _ = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });

        let problems = layout_kit::audit::end();
        assert!(
            problems.is_empty(),
            "History layout audit failed at width {w}: {problems:#?}"
        );
    }
}

#[test]
fn test_history_no_vertical_card_overlaps_in_small_window() {
    let ctx = egui::Context::default();

    for w in [800.0, 960.0, 1024.0] {
        let mut app = DiskLensApp::default();
        app.selected_tab = ActiveTab::History;

        let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 1200.0));
        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(screen_rect);

        let output = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });

        let mut trend_y = 0.0_f32;
        let mut compare_y = 0.0_f32;
        let mut expanding_y = 0.0_f32;
        let mut shrinking_y = 0.0_f32;

        for s in &output.shapes {
            if let egui::epaint::Shape::Text(t) = &s.shape {
                let text = t.galley.text();
                let y = t.pos.y;
                if text.contains("Usage Trend") && trend_y == 0.0 {
                    trend_y = y;
                } else if text.contains("Compare Scans") && compare_y == 0.0 {
                    compare_y = y;
                } else if text.contains("Expanding Directories") && expanding_y == 0.0 {
                    expanding_y = y;
                } else if text.contains("Shrinking Areas") && shrinking_y == 0.0 {
                    shrinking_y = y;
                }
            }
        }

        assert!(trend_y > 0.0, "Usage trend card header found at w={w}");
        assert!(compare_y > 0.0, "Compare scans card header found at w={w}");
        assert!(
            expanding_y > 0.0,
            "Expanding dirs card header found at w={w}"
        );
        assert!(
            shrinking_y > 0.0,
            "Shrinking areas card header found at w={w}"
        );

        assert!(
            compare_y >= trend_y + 300.0,
            "Compare Scans card (y={compare_y}) must be strictly below Usage Trend card (y={trend_y}) in small window at w={w}"
        );
        assert!(
            expanding_y >= compare_y + 300.0,
            "Expanding Directories card (y={expanding_y}) must be strictly below Compare Scans card (y={compare_y}) in small window at w={w}"
        );
        assert!(
            shrinking_y >= expanding_y + 250.0,
            "Shrinking Areas card (y={shrinking_y}) must be strictly below Expanding Directories card (y={expanding_y}) in small window at w={w}"
        );
    }
}
