use disk_lens::app::DiskLensApp;
use disk_lens::theme::AppTheme;
use disk_lens::ui::volumes::{Media, VolumesPage};
use eframe::egui::{self, Pos2, Rect, Vec2};

#[test]
fn test_volumes_v2_media_labels() {
    assert_eq!(Media::Nvme.label(), "NVMe SSD");
    assert_eq!(Media::Ssd.label(), "SSD");
    assert_eq!(Media::Hdd.label(), "HDD");
    assert_eq!(Media::Removable.label(), "Removable");
    assert_eq!(Media::Network.label(), "Network / FUSE");
    assert_eq!(Media::Virtual.label(), "Virtual");
}

#[test]
fn test_volumes_v2_ui_rendering_and_interaction() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut page = VolumesPage::new();

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1472.0, 900.0));
    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = page.ui(ui);
        });
    });

    let mut texts = Vec::new();
    fn collect_texts(s: &egui::epaint::Shape, out: &mut Vec<String>) {
        match s {
            egui::epaint::Shape::Text(t) => out.push(t.galley.job.text.clone()),
            egui::epaint::Shape::Vec(v) => {
                for n in v {
                    collect_texts(n, out);
                }
            }
            _ => {}
        }
    }

    for s in &output.shapes {
        collect_texts(&s.shape, &mut texts);
    }

    // Verify key sections from Volumes v2 design
    assert!(
        texts.iter().any(|t| t == "STORAGE OVERVIEW"),
        "Must render 'STORAGE OVERVIEW' hero bento panel"
    );
    assert!(
        texts
            .iter()
            .any(|t| t == "NEEDS ATTENTION" || t == "ALL CLEAR"),
        "Must render right bento diagnostics panel ('NEEDS ATTENTION' or 'ALL CLEAR'), found: {:?}",
        texts
    );
}

#[test]
fn test_volumes_needs_attention_text_not_clipped() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let sample_vols = VolumesPage::sample();
    let mut page = VolumesPage::with_volumes(sample_vols);

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0));
    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = page.ui(ui);
        });
    });

    let mut texts = Vec::new();
    fn collect_texts(s: &egui::epaint::Shape, out: &mut Vec<String>) {
        match s {
            egui::epaint::Shape::Text(t) => out.push(t.galley.job.text.clone()),
            egui::epaint::Shape::Vec(v) => {
                for n in v {
                    collect_texts(n, out);
                }
            }
            _ => {}
        }
    }

    for s in &output.shapes {
        collect_texts(&s.shape, &mut texts);
    }

    assert!(
        texts.iter().any(|t| t.contains("is 90% full")),
        "Expected alert text '... is 90% full ...' to be rendered without clipping to '...', found: {:?}",
        texts
    );
    assert!(
        texts.iter().any(|t| t.contains("volume(s) can be trimmed")),
        "Expected '... volume(s) can be trimmed' to be rendered, found: {:?}",
        texts
    );
}

#[test]
fn test_app_mount_points_tab_renders_volumes_v2() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut app = DiskLensApp::default();
    app.selected_tab = disk_lens::app::ActiveTab::MountPoints;

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1472.0, 900.0));
    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });

    let mut texts = Vec::new();
    fn collect_texts(s: &egui::epaint::Shape, out: &mut Vec<String>) {
        match s {
            egui::epaint::Shape::Text(t) => out.push(t.galley.job.text.clone()),
            egui::epaint::Shape::Vec(v) => {
                for n in v {
                    collect_texts(n, out);
                }
            }
            _ => {}
        }
    }

    for s in &output.shapes {
        collect_texts(&s.shape, &mut texts);
    }

    assert!(
        texts
            .iter()
            .any(|t| t == "Mount Points & Filesystem Subvolumes"),
        "Must render Volumes header banner"
    );
    assert!(
        texts.iter().any(|t| t == "/etc/fstab VERIFIED"),
        "Must render fstab verified badge"
    );
    assert!(
        texts.iter().any(|t| t == "STORAGE OVERVIEW"),
        "Must render STORAGE OVERVIEW panel in MountPoints tab"
    );
}

#[test]
fn test_volumes_page_right_margin_symmetry_with_other_views() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    for w in [800.0, 1024.0, 1280.0, 1472.0, 1600.0, 1920.0] {
        let mut app = DiskLensApp::default();
        app.selected_tab = disk_lens::app::ActiveTab::MountPoints;

        let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 900.0));
        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(screen_rect);

        let output = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });

        let mut right_edges: Vec<f32> = Vec::new();
        for s in &output.shapes {
            let rect = s.shape.visual_bounding_rect();
            // Look for major cards/panels in content area (beyond sidebar at x > 200.0, width > 200.0)
            if rect.min.x >= 200.0
                && rect.width() > 200.0
                && rect.height() >= 30.0
                && rect.max.x <= w
            {
                right_edges.push(rect.max.x);
            }
        }

        let max_right = right_edges.iter().copied().fold(0.0_f32, f32::max);
        let right_margin = w - max_right;

        // The right margin must be ~24px (24.0 ± 2.0), perfectly matching History & Storage
        assert!(
            (right_margin - 24.0).abs() <= 2.0,
            "Volumes right margin must be ~24px (found {:.1}px, max_right: {:.1}) at width {}",
            right_margin,
            max_right,
            w
        );
    }
}

#[test]
fn test_volumes_layout_audit_across_resolutions() {
    use disk_lens::ui::layout_kit;
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    for w in [1100.0, 1280.0, 1600.0, 1920.0] {
        let mut page = VolumesPage::new();

        layout_kit::audit::begin();
        let mut input = egui::RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 1013.0)));
        let _ = ctx.run(input, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                let _ = page.ui(ui);
            });
        });
        let problems = layout_kit::audit::end();
        assert!(
            problems.is_empty(),
            "Volumes layout audit failed at width {w}: {problems:#?}"
        );
    }
}

#[test]
fn test_volumes_idle_repaint_settles() {
    use eframe::egui::ViewportId;
    use std::time::Duration;

    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let sample_vols = VolumesPage::sample();
    let mut page = VolumesPage::with_volumes(sample_vols);

    // Step animation frames
    for i in 0..15 {
        let mut input = egui::RawInput::default();
        input.time = Some(i as f64 * 0.1);
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 820.0)));
        let _ = ctx.run(input, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                let _ = page.ui(ui);
            });
        });
    }

    // Settled idle frame
    let mut input = egui::RawInput::default();
    input.time = Some(2.0);
    input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 820.0)));
    let out = ctx.run(input, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            let _ = page.ui(ui);
        });
    });

    if let Some(vp) = out.viewport_output.get(&ViewportId::ROOT) {
        assert_eq!(
            vp.repaint_delay,
            Duration::MAX,
            "Idle Volumes page must not request unconditional repaints!"
        );
    }
}

#[test]
fn test_volumes_toolbar_search_and_vertical_alignment() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut page = VolumesPage::new();

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1472.0, 900.0));
    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = page.ui(ui);
        });
    });

    let mut search_icon_cy: Option<f32> = None;
    let mut search_hint_cy: Option<f32> = None;
    let mut sort_cy: Option<f32> = None;
    let mut show_system_cy: Option<f32> = None;
    let mut toggle_circle_cy: Option<f32> = None;

    fn inspect_shapes(
        s: &egui::epaint::Shape,
        search_icon_cy: &mut Option<f32>,
        search_hint_cy: &mut Option<f32>,
        sort_cy: &mut Option<f32>,
        show_system_cy: &mut Option<f32>,
        toggle_circle_cy: &mut Option<f32>,
    ) {
        match s {
            egui::epaint::Shape::Text(t) => {
                let text = &t.galley.job.text;
                let cy = t.pos.y + t.galley.size().y * 0.5;
                if text == "🔍" {
                    *search_icon_cy = Some(cy);
                } else if text.contains("Filter by device") {
                    *search_hint_cy = Some(cy);
                } else if text.starts_with("Sort:") {
                    *sort_cy = Some(cy);
                } else if text == "Show system mounts" {
                    *show_system_cy = Some(cy);
                }
            }
            egui::epaint::Shape::Circle(c) => {
                // The capsule switch knob is a circle of radius 7.5
                if (c.radius - 7.5).abs() < 0.1 {
                    *toggle_circle_cy = Some(c.center.y);
                }
            }
            egui::epaint::Shape::Vec(v) => {
                for n in v {
                    inspect_shapes(
                        n,
                        search_icon_cy,
                        search_hint_cy,
                        sort_cy,
                        show_system_cy,
                        toggle_circle_cy,
                    );
                }
            }
            _ => {}
        }
    }

    for s in &output.shapes {
        inspect_shapes(
            &s.shape,
            &mut search_icon_cy,
            &mut search_hint_cy,
            &mut sort_cy,
            &mut show_system_cy,
            &mut toggle_circle_cy,
        );
    }

    assert!(
        search_icon_cy.is_some(),
        "Search icon 🔍 must be rendered in toolbar"
    );
    assert!(
        search_hint_cy.is_some(),
        "Search hint text must be rendered"
    );
    assert!(sort_cy.is_some(), "Sort dropdown must be rendered");
    assert!(
        show_system_cy.is_some(),
        "'Show system mounts' label must be rendered"
    );
    assert!(
        toggle_circle_cy.is_some(),
        "Capsule switch knob must be rendered"
    );

    let s_cy = search_icon_cy.unwrap();
    let sort_y = sort_cy.unwrap();
    let sys_y = show_system_cy.unwrap();
    let toggle_y = toggle_circle_cy.unwrap();

    // Verify vertical alignment: all toolbar elements must be centered along the same midline within 2.5px
    assert!(
        (s_cy - sort_y).abs() <= 2.5,
        "Search icon (cy={s_cy}) and Sort dropdown (cy={sort_y}) must be vertically aligned"
    );
    assert!(
        (sort_y - sys_y).abs() <= 2.5,
        "Sort dropdown (cy={sort_y}) and 'Show system mounts' label (cy={sys_y}) must be vertically aligned"
    );
    assert!(
        (sys_y - toggle_y).abs() <= 2.5,
        "'Show system mounts' label (cy={sys_y}) and capsule switch knob (cy={toggle_y}) must be vertically aligned"
    );
}
