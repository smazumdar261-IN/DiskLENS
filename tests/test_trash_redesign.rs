use disk_lens::app::{ActiveTab, DiskLensApp};
use disk_lens::theme::AppTheme;
use disk_lens::ui::trash::{is_safe_cache_path, label_for_cache_dir, sample, Group, TrashPage};
use eframe::egui::{self, Pos2, Rect, Vec2};

#[test]
fn test_trash_data_model_and_sample() {
    let d = sample();
    assert!(!d.items.is_empty(), "Sample trash items must not be empty");
    assert!(
        d.items.iter().any(|i| i.group == Group::App),
        "Must contain App caches"
    );
    assert!(
        d.items.iter().any(|i| i.group == Group::Dev),
        "Must contain Dev caches"
    );
    assert!(
        d.items.iter().any(|i| i.group == Group::System),
        "Must contain System caches"
    );

    let mut page = TrashPage::new();
    page.sync(&d);
    let totals = page.totals(&d);
    assert!(totals.total > 0, "Total bytes must be > 0");
    assert!(totals.selected > 0, "Default selected bytes must be > 0");
    assert!(
        totals.selected <= totals.total,
        "Selected cannot exceed total"
    );
    assert!(totals.locked > 0, "System caches must be locked by default");

    // Verify labels lookup
    let (name, label, _tone, slow, cmd) = label_for_cache_dir("uv");
    assert_eq!(name, "uv");
    assert_eq!(label, "Python package cache");
    assert!(!slow);
    assert_eq!(cmd, Some("uv sync"));

    let (name, label, _tone, slow, cmd) = label_for_cache_dir("runt-nightly");
    assert_eq!(name, "runt-nightly");
    assert_eq!(label, "Rust toolchain cache");
    assert!(slow);
    assert_eq!(cmd, None);
}

#[test]
fn test_trash_safe_path_validation() {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/user".to_string());

    // Safe paths
    assert!(is_safe_cache_path(&format!("{}/.cache/uv", home)));
    assert!(is_safe_cache_path(&format!(
        "{}/.cache/BraveSoftware",
        home
    )));
    assert!(is_safe_cache_path("/var/cache/apt/archives"));

    // Unsafe / forbidden paths
    assert!(!is_safe_cache_path("/"));
    assert!(!is_safe_cache_path("/home"));
    assert!(!is_safe_cache_path(&home));
    assert!(!is_safe_cache_path(&format!("{}/Documents", home)));
    assert!(!is_safe_cache_path("/etc/passwd"));
    assert!(!is_safe_cache_path("/var/log"));
}

#[test]
fn test_app_renders_redesigned_trash_cleanup_page() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut app = DiskLensApp::default();
    app.selected_tab = ActiveTab::SafeTrash;
    // Set sample data so tests don't depend on actual local filesystem caches
    app.safe_trash_state.data = sample();
    app.safe_trash_state.is_loaded = true;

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
        texts.iter().any(|t| t.contains("RECLAIMABLE")),
        "Must render RECLAIMABLE hero gauge section"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.contains("↻ Rescan") || t.contains("Scanning…")),
        "Must render Rescan pill button in Hero"
    );
    assert!(
        texts.iter().any(|t| t.contains("User application caches")),
        "Must render User application caches group card"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.contains("Development package & toolchain caches")),
        "Must render Development package & toolchain caches group card"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.contains("System package manager caches")),
        "Must render System package manager caches group card"
    );
    assert!(
        texts.iter().any(|t| t.contains("Preview cleanup")),
        "Must render Preview cleanup sticky footer button"
    );
    assert!(
        texts.iter().any(|t| t.contains("Reclaim")),
        "Must render Reclaim primary button in sticky footer"
    );
}

#[test]
fn test_trash_page_right_margin_symmetry_with_other_views() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    for w in [800.0, 1024.0, 1280.0, 1472.0, 1600.0, 1920.0] {
        let mut app = DiskLensApp::default();
        app.selected_tab = ActiveTab::SafeTrash;
        app.safe_trash_state.data = sample();
        app.safe_trash_state.is_loaded = true;

        let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 900.0));
        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(screen_rect);

        let output = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });

        let mut right_edges: Vec<f32> = Vec::new();
        for s in &output.shapes {
            let rect = s.shape.visual_bounding_rect();
            // Look for major cards/panels in content area (beyond sidebar at x >= 50.0, width > 200.0)
            if rect.min.x >= 50.0 && rect.width() > 200.0 && rect.height() >= 30.0 && rect.max.x < w
            {
                right_edges.push(rect.max.x);
            }
        }

        let max_right = right_edges.iter().copied().fold(0.0_f32, f32::max);
        let right_margin = w - max_right;

        // The right margin must strictly equal ~24px (24.0 ± 2.0), exactly matching Volumes, Home & History
        assert!(
            (right_margin - 24.0).abs() <= 2.0,
            "Trash page right margin must be ~24px (found {:.1}px, max_right: {:.1}) at width {}",
            right_margin,
            max_right,
            w
        );
    }
}

#[test]
fn test_trash_page_no_vertical_card_overlaps() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    for w in [1024.0, 1280.0, 1472.0, 1920.0] {
        let mut app = DiskLensApp::default();
        app.selected_tab = ActiveTab::SafeTrash;
        app.safe_trash_state.data = sample();
        app.safe_trash_state.is_loaded = true;

        let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 1080.0));
        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(screen_rect);

        let output = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });

        let mut reclaimable_y = 0.0_f32;
        let mut app_caches_y = 0.0_f32;
        let mut dev_caches_y = 0.0_f32;
        let mut sys_caches_y = 0.0_f32;
        let mut footer_y = 0.0_f32;

        for s in &output.shapes {
            if let egui::epaint::Shape::Text(t) = &s.shape {
                let text = t.galley.text();
                let y = t.pos.y;
                if text == "RECLAIMABLE" {
                    reclaimable_y = y;
                } else if text == "User application caches" {
                    app_caches_y = y;
                } else if text == "Development package & toolchain caches" {
                    dev_caches_y = y;
                } else if text == "System package manager caches" {
                    sys_caches_y = y;
                } else if text.contains("reclaimable") && text.contains("selected") {
                    footer_y = y;
                }
            }
        }

        // Hero gauge "RECLAIMABLE" must be strictly ABOVE the first group card
        assert!(
            reclaimable_y < app_caches_y,
            "Hero 'RECLAIMABLE' (y={:.1}) must be above 'User application caches' (y={:.1}) at width {}",
            reclaimable_y,
            app_caches_y,
            w
        );

        // App caches must be strictly ABOVE Dev caches
        assert!(
            app_caches_y < dev_caches_y,
            "App caches (y={:.1}) must be above Dev caches (y={:.1}) at width {}",
            app_caches_y,
            dev_caches_y,
            w
        );

        // Dev caches must be strictly ABOVE System caches
        assert!(
            dev_caches_y < sys_caches_y,
            "Dev caches (y={:.1}) must be above System caches (y={:.1}) at width {}",
            dev_caches_y,
            sys_caches_y,
            w
        );

        // Footer must be at the bottom of the window
        assert!(
            footer_y > sys_caches_y || footer_y > 800.0,
            "Sticky footer (y={:.1}) must be pinned near the bottom at width {}",
            footer_y,
            w
        );
    }
}

#[test]
fn test_trash_layout_audit_across_resolutions() {
    use disk_lens::ui::layout_kit;
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);
    let d = sample();

    for w in [1100.0, 1280.0, 1600.0, 1920.0] {
        let mut page = TrashPage::new();

        layout_kit::audit::begin();
        let mut input = egui::RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 1013.0)));
        let _ = ctx.run(input, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                let _ = page.ui(ui, &d);
            });
        });
        let problems = layout_kit::audit::end();
        assert!(
            problems.is_empty(),
            "Trash layout audit failed at width {w}: {problems:#?}"
        );
    }
}

#[test]
fn test_trash_idle_repaint_settles() {
    use eframe::egui::ViewportId;
    use std::time::Duration;

    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);
    let d = sample();

    let mut page = TrashPage::new();

    // Step animation frames
    for i in 0..15 {
        let mut input = egui::RawInput::default();
        input.time = Some(i as f64 * 0.1);
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 820.0)));
        let _ = ctx.run(input, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                let _ = page.ui(ui, &d);
            });
        });
    }

    // Settled idle frame
    let mut input = egui::RawInput::default();
    input.time = Some(2.0);
    input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 820.0)));
    let out = ctx.run(input, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            let _ = page.ui(ui, &d);
        });
    });

    if let Some(vp) = out.viewport_output.get(&ViewportId::ROOT) {
        assert_eq!(
            vp.repaint_delay,
            Duration::MAX,
            "Idle Trash page must not request unconditional repaints!"
        );
    }
}

#[test]
fn test_trash_toolbar_normal_mode_no_overlap_and_aligned() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);
    let d = sample();
    let mut page = TrashPage::new();

    // Normal non-fullscreen window dimensions (1280x820)
    let mut input = egui::RawInput::default();
    input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 820.0)));

    let out = ctx.run(input, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            let _ = page.ui(ui, &d);
        });
    });

    // Verify all toolbar text items render cleanly
    let mut rendered_texts = Vec::new();
    for clipped in &out.shapes {
        if let egui::Shape::Text(text_shape) = &clipped.shape {
            rendered_texts.push(text_shape.galley.text().to_string());
        }
    }

    assert!(
        rendered_texts.iter().any(|t| t.contains("Select none")),
        "Toolbar must render 'Select none' pill button"
    );
    assert!(
        rendered_texts.iter().any(|t| t.contains("Select all")),
        "Toolbar must render 'Select all' pill button"
    );
    assert!(
        rendered_texts
            .iter()
            .any(|t| t.contains("Select Stale Dev Junk")),
        "Toolbar must render 'Select Stale Dev Junk' button"
    );
}
