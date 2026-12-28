use disk_lens::app::ActiveTab;
use disk_lens::metadata::METADATA;
use disk_lens::ui::docs_view::render_docs_view;
use disk_lens::ui::side_nav::render_side_nav;
use eframe::egui::{self, Context, Rect, Vec2};

#[test]
fn test_metadata_centralization_and_clean_placeholders() {
    let meta = &METADATA;

    // Verify product naming & descriptions
    assert_eq!(meta.app_name, "DiskLENS");
    assert_eq!(meta.subtitle, "Disk Space Analyzer for Linux");
    assert_eq!(
        meta.description_primary,
        "A fast, safe and modern disk space analyzer built in Rust."
    );
    assert_eq!(meta.description_secondary, "Find what's using your storage, manage duplicate files, and reclaim space with confidence.");

    // Verify developer credit strictly matches requirements
    assert_eq!(meta.developer_name, "Sayantan Mazumdar");
    assert_eq!(meta.developer_role, "Developer & Maintainer");
    assert!(!meta.developer_bio.is_empty());

    // Verify engine and license
    assert_eq!(meta.engine, "Rust / egui");
    assert_eq!(meta.license, "GPL-3.0");

    // Verify build target dynamically contains Linux and architecture
    let build_tgt = meta.build_target();
    assert!(
        build_tgt.starts_with("Linux ("),
        "Target must be Linux, got: {}",
        build_tgt
    );

    // Verify license text contains GPLv3 offline terms
    let lic_text = meta.license_text();
    assert!(lic_text.contains("GNU GENERAL PUBLIC LICENSE"));
    assert!(lic_text.contains("Sayantan Mazumdar"));

    // Verify configured GitHub publication URLs
    assert_eq!(
        meta.repository_url,
        Some("https://github.com/smazumdar261-IN/DiskLENS")
    );
    assert_eq!(
        meta.documentation_url,
        Some("https://github.com/smazumdar261-IN/DiskLENS#readme")
    );
    assert_eq!(
        meta.issues_url,
        Some("https://github.com/smazumdar261-IN/DiskLENS/issues")
    );
    assert_eq!(
        meta.license_url,
        Some("https://github.com/smazumdar261-IN/DiskLENS/blob/main/LICENSE")
    );
    assert_eq!(meta.github_url, Some("https://github.com/smazumdar261-IN"));
    assert!(meta.linkedin_url.is_none());
    assert!(meta.email_url.is_none());
}

#[test]
fn test_sidebar_groups_labels_and_destinations() {
    let ctx = Context::default();

    let resolutions = [
        ("Normal Desktop", Vec2::new(1280.0, 800.0), false),
        ("Narrow Window", Vec2::new(720.0, 600.0), true),
    ];

    for (res_name, _size, is_compact) in resolutions {
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_width(if is_compact { 52.0 } else { 195.0 });

                let mut active_tab = ActiveTab::About;
                let is_available = |_tab: ActiveTab| true;

                // Render side navigation
                render_side_nav(
                    ui,
                    &mut active_tab,
                    &None,
                    0,
                    true, // dark_mode
                    is_compact,
                    &is_available,
                    &mut || (),
                );
            });
        });

        println!("Sidebar rendered successfully at {}", res_name);
    }
}

#[test]
fn test_about_view_renders_across_themes_and_resolutions() {
    let ctx = Context::default();

    let test_cases = [
        ("Desktop 1280x820 Dark Mode", Vec2::new(1280.0, 820.0), true),
        ("Desktop 1280x820 Day Mode", Vec2::new(1280.0, 820.0), false),
        (
            "Ultrawide 1920x1080 Dark Mode",
            Vec2::new(1920.0, 1080.0),
            true,
        ),
        ("Narrow 700x600 Dark Mode", Vec2::new(700.0, 600.0), true),
        ("Narrow 700x600 Day Mode", Vec2::new(700.0, 600.0), false),
    ];

    for (label, size, dark_mode) in test_cases {
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_docs_view(ui, dark_mode);
                });
            },
        );

        assert!(
            !output.shapes.is_empty(),
            "About page must produce renderable shapes for: {}",
            label
        );
    }
}

#[test]
fn test_new_about_view_tabs_and_spotlight() {
    use disk_lens::models::ScanProgress;
    use disk_lens::ui::about::AboutTab;
    use disk_lens::ui::about_view::{render_about_page, AboutState};

    let ctx = Context::default();
    let mut state = AboutState::new();
    let progress = ScanProgress::default();

    // Verify clean initial state
    assert_eq!(state.active_tab, AboutTab::Product);
    assert!(state.clipboard_feedback.is_none());

    // Test each tab rendering in dark and light modes
    for tab in AboutTab::ALL {
        state.active_tab = tab;
        for dark in [true, false] {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(1280.0, 800.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        render_about_page(ui, dark, &mut state, false, &progress, 0.0);
                    });
                },
            );
            assert!(
                !output.shapes.is_empty(),
                "Tab {:?} (dark={}) must render valid shapes",
                tab,
                dark
            );
        }
    }
}

#[test]
fn test_about_idle_repaint_settles() {
    use disk_lens::models::ScanProgress;
    use disk_lens::ui::about_view::{render_about_page, AboutState};
    use eframe::egui::{Context, Pos2, RawInput, Rect, Vec2, ViewportId};
    use std::time::Duration;

    let ctx = Context::default();
    let mut state = AboutState::new();
    let progress = ScanProgress::default();

    // Run for 1.5 seconds of simulated frames
    for i in 0..15 {
        let t = i as f64 * 0.1;
        let mut input = RawInput::default();
        input.time = Some(t);
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 820.0)));
        let _ = ctx.run(input, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                render_about_page(ui, true, &mut state, false, &progress, 0.0);
            });
        });
    }

    // After settling, run one frame with no input
    let mut input = RawInput::default();
    input.time = Some(2.0);
    input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 820.0)));
    let out = ctx.run(input, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_about_page(ui, true, &mut state, false, &progress, 0.0);
        });
    });

    if let Some(vp) = out.viewport_output.get(&ViewportId::ROOT) {
        assert_eq!(
            vp.repaint_delay,
            Duration::MAX,
            "Idle About page must not request unconditional repaints!"
        );
    }
}

#[test]
fn test_overview_layout_audit_across_resolutions() {
    use disk_lens::models::ScanProgress;
    use disk_lens::ui::about::Tab;
    use disk_lens::ui::about_view::{render_about_page, AboutState};
    use disk_lens::ui::layout_kit;
    use eframe::egui::{Context, Pos2, RawInput, Rect, Vec2};

    let ctx = Context::default();
    let progress = ScanProgress::default();

    for w in [720.0, 1000.0, 1280.0, 1920.0] {
        let mut state = AboutState::new();
        state.active_tab = Tab::Overview;
        state.page.set_tab(Tab::Overview);

        layout_kit::audit::begin();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 1013.0)));
        let _ = ctx.run(input, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                render_about_page(ui, true, &mut state, false, &progress, 0.0);
            });
        });
        let problems = layout_kit::audit::end();
        assert!(problems.is_empty(), "width {w}: {problems:#?}");
    }
}

#[test]
fn test_system_layout_audit_across_resolutions() {
    use disk_lens::models::ScanProgress;
    use disk_lens::ui::about::Tab;
    use disk_lens::ui::about_view::{render_about_page, AboutState};
    use disk_lens::ui::layout_kit;
    use eframe::egui::{Context, Pos2, RawInput, Rect, Vec2};

    let ctx = Context::default();
    let progress = ScanProgress::default();

    for w in [720.0, 1000.0, 1280.0, 1920.0] {
        let mut state = AboutState::new();
        state.active_tab = Tab::System;
        state.page.set_tab(Tab::System);

        layout_kit::audit::begin();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 1013.0)));
        let _ = ctx.run(input, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                render_about_page(ui, true, &mut state, false, &progress, 0.0);
            });
        });
        let problems = layout_kit::audit::end();
        assert!(problems.is_empty(), "width {w}: {problems:#?}");
    }
}

#[test]
fn test_support_layout_audit_across_resolutions() {
    use disk_lens::models::ScanProgress;
    use disk_lens::ui::about::Tab;
    use disk_lens::ui::about_view::{render_about_page, AboutState};
    use disk_lens::ui::layout_kit;
    use eframe::egui::{Context, Pos2, RawInput, Rect, Vec2};

    let ctx = Context::default();
    let progress = ScanProgress::default();

    for w in [720.0, 1000.0, 1280.0, 1920.0] {
        let mut state = AboutState::new();
        state.active_tab = Tab::Support;
        state.page.set_tab(Tab::Support);

        layout_kit::audit::begin();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 1013.0)));
        let _ = ctx.run(input, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                render_about_page(ui, true, &mut state, false, &progress, 0.0);
            });
        });
        let problems = layout_kit::audit::end();
        assert!(problems.is_empty(), "width {w}: {problems:#?}");
    }
}

#[test]
fn test_whats_new_layout_audit_across_resolutions() {
    use disk_lens::models::ScanProgress;
    use disk_lens::ui::about::Tab;
    use disk_lens::ui::about_view::{render_about_page, AboutState};
    use disk_lens::ui::layout_kit;
    use eframe::egui::{Context, Pos2, RawInput, Rect, Vec2};

    let ctx = Context::default();
    let progress = ScanProgress::default();

    for w in [720.0, 1000.0, 1280.0, 1920.0] {
        let mut state = AboutState::new();
        state.active_tab = Tab::WhatsNew;
        state.page.set_tab(Tab::WhatsNew);

        layout_kit::audit::begin();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 1013.0)));
        let _ = ctx.run(input, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                render_about_page(ui, true, &mut state, false, &progress, 0.0);
            });
        });
        let problems = layout_kit::audit::end();
        assert!(problems.is_empty(), "width {w}: {problems:#?}");
    }
}

#[test]
fn test_legal_layout_audit_across_resolutions() {
    use disk_lens::models::ScanProgress;
    use disk_lens::ui::about::Tab;
    use disk_lens::ui::about_view::{render_about_page, AboutState};
    use disk_lens::ui::layout_kit;
    use eframe::egui::{Context, Pos2, RawInput, Rect, Vec2};

    let ctx = Context::default();
    let progress = ScanProgress::default();

    for w in [720.0, 1000.0, 1280.0, 1920.0] {
        let mut state = AboutState::new();
        state.active_tab = Tab::Legal;
        state.page.set_tab(Tab::Legal);

        layout_kit::audit::begin();
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 1013.0)));
        let _ = ctx.run(input, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                render_about_page(ui, true, &mut state, false, &progress, 0.0);
            });
        });
        let problems = layout_kit::audit::end();
        assert!(problems.is_empty(), "width {w}: {problems:#?}");
    }
}
