use disk_lens::app::{ActiveTab, DiskLensApp};
use disk_lens::diagnostics::{DeviceHealthTelemetry, SmartAttribute};
use disk_lens::theme::AppTheme;
use disk_lens::ui::kpi_card::Tone;
use disk_lens::ui::smart_view::{
    format_disk_size, media_type_info, SmartFilter, SmartSort, SmartViewState,
};
use eframe::egui::{self, Pos2, Rect, Vec2};

fn sample_telemetry_devices() -> Vec<DeviceHealthTelemetry> {
    vec![
        DeviceHealthTelemetry {
            device_name: "sdb".to_string(),
            device_path: "/dev/sdb".to_string(),
            model: "Crucial CT128M550SSD1".to_string(),
            vendor: "ATA".to_string(),
            firmware_rev: "MU02".to_string(),
            serial: "14180C012345".to_string(),
            form_factor: "SATA Solid State Drive".to_string(),
            total_bytes: 128_035_676_160,
            health_percent: 98,
            temperature_c: 34,
            power_on_hours: 4192,
            integrity_errors: 0,
            smart_status: "PASSED".to_string(),
            attributes: vec![
                SmartAttribute::new(1, "Raw Read Error Rate", 100, 100, None, "0", "Good"),
                SmartAttribute::new(
                    5,
                    "Reallocated Sector Count",
                    100,
                    100,
                    Some(10),
                    "0",
                    "Good",
                ),
                SmartAttribute::new(
                    173,
                    "Wear Leveling Count / SSD Wear",
                    98,
                    98,
                    None,
                    "2% wear",
                    "Good",
                ),
                SmartAttribute::new(194, "Temperature Celsius", 66, 54, None, "34°C", "Good"),
            ],
            status_note: "Hardware S.M.A.R.T. self-assessment: PASSED".to_string(),
            source: disk_lens::diagnostics::Source::Smart,
            self_test_supported: true,
            kind: disk_lens::diagnostics::DriveKind::Ssd,
            mounts: vec![("/".to_string(), "ext4".to_string())],
        },
        DeviceHealthTelemetry {
            device_name: "sda".to_string(),
            device_path: "/dev/sda".to_string(),
            model: "Seagate BarraCuda 250GB".to_string(),
            vendor: "ATA".to_string(),
            firmware_rev: "CC43".to_string(),
            serial: "ST250DM000".to_string(),
            form_factor: "SATA Storage Disk".to_string(),
            total_bytes: 250_059_350_016,
            health_percent: 100,
            temperature_c: 29,
            power_on_hours: 8320,
            integrity_errors: 0,
            smart_status: "PASSED".to_string(),
            attributes: vec![],
            status_note: "SATA drive reporting nominal telemetry".to_string(),
            source: disk_lens::diagnostics::Source::Smart,
            self_test_supported: true,
            kind: disk_lens::diagnostics::DriveKind::Hdd,
            mounts: vec![("/mnt/storage".to_string(), "ext4".to_string())],
        },
    ]
}

#[test]
fn test_smart_data_model_and_formatting() {
    assert_eq!(format_disk_size(0), "Unknown Size");
    assert_eq!(format_disk_size(128_000_000_000), "128.0 GB");
    assert_eq!(format_disk_size(240_000_000_000), "240.0 GB");
    assert_eq!(format_disk_size(1_000_000_000_000), "1.0 TB");

    let devices = sample_telemetry_devices();
    assert_eq!(devices.len(), 2);

    let (label_sdb, tone_sdb) = media_type_info(&devices[0]);
    assert_eq!(label_sdb, "SATA SSD");
    assert_eq!(tone_sdb, Tone::Blue);

    let state = SmartViewState::default();
    assert_eq!(state.filter, SmartFilter::All);
    assert_eq!(state.sort, SmartSort::ById);
    assert_eq!(state.selected_device_index, 0);
    assert!(!state.is_loaded);
}

#[test]
fn test_app_renders_redesigned_drive_health_page() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut app = DiskLensApp::default();
    app.selected_tab = ActiveTab::DiagnosticsSmart;
    app.smart_state.devices = sample_telemetry_devices();
    app.smart_state.is_loaded = true;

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

    // Verify key sections from Drive Health redesign
    assert!(
        texts.iter().any(|t| t.contains("STORAGE HARDWARE BAYS")),
        "Must render STORAGE HARDWARE BAYS header section"
    );
    assert!(
        texts.iter().any(|t| t.contains("ESTIMATED LIFE REMAINING")),
        "Must render ESTIMATED LIFE REMAINING KPI card"
    );
    assert!(
        texts.iter().any(|t| t.contains("OPERATING TEMPERATURE")),
        "Must render OPERATING TEMPERATURE KPI card"
    );
    assert!(
        texts.iter().any(|t| t.contains("POWER-ON LIFESPAN")),
        "Must render POWER-ON LIFESPAN KPI card"
    );
    assert!(
        texts.iter().any(|t| t.contains("INTEGRITY & MEDIA ERRORS")),
        "Must render INTEGRITY & MEDIA ERRORS KPI card"
    );
    assert!(
        texts.iter().any(|t| t.contains("REGISTER EXPLORER")),
        "Must render REGISTER EXPLORER table section"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.to_lowercase().contains("run self-test")),
        "Must render Run Self-Test button"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.to_lowercase().contains("copy report")),
        "Must render Copy Report button"
    );
}

#[test]
fn test_smart_page_right_margin_symmetry_with_other_views() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    for w in [800.0, 1024.0, 1280.0, 1472.0, 1600.0, 1920.0] {
        let mut app = DiskLensApp::default();
        app.selected_tab = ActiveTab::DiagnosticsSmart;
        app.smart_state.devices = sample_telemetry_devices();
        app.smart_state.is_loaded = true;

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
            "Drive Health page right margin must be ~24px (found {:.1}px, max_right: {:.1}) at width {}",
            right_margin,
            max_right,
            w
        );
    }
}

#[test]
fn test_smart_page_no_vertical_card_overlaps() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    for w in [1024.0, 1280.0, 1472.0, 1920.0] {
        let mut app = DiskLensApp::default();
        app.selected_tab = ActiveTab::DiagnosticsSmart;
        app.smart_state.devices = sample_telemetry_devices();
        app.smart_state.is_loaded = true;

        let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 1080.0));
        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(screen_rect);

        let output = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });

        let mut bays_y = 0.0_f32;
        let mut hud_y = 0.0_f32;
        let mut kpi_y = 0.0_f32;
        let mut table_y = 0.0_f32;

        for s in &output.shapes {
            if let egui::epaint::Shape::Text(t) = &s.shape {
                let text = t.galley.text();
                let y = t.pos.y;
                if text == "STORAGE HARDWARE BAYS" {
                    bays_y = y;
                } else if text == "VENDOR" || text.contains("Crucial") {
                    hud_y = y;
                } else if text == "ESTIMATED LIFE REMAINING" {
                    kpi_y = y;
                } else if text.contains("REGISTER EXPLORER") {
                    table_y = y;
                }
            }
        }

        assert!(
            bays_y > 0.0,
            "STORAGE HARDWARE BAYS not found at width {}",
            w
        );
        assert!(
            hud_y > bays_y,
            "Drive HUD strip must be below Bays rack at width {}",
            w
        );
        assert!(
            kpi_y > hud_y,
            "KPI cards must be below Drive HUD at width {}",
            w
        );
        assert!(
            table_y > kpi_y,
            "Attribute explorer table must be below KPI cards at width {}",
            w
        );
    }
}

#[test]
fn test_self_test_execution_and_path_validation() {
    // 1. Invalid path rejections
    let res_invalid = disk_lens::diagnostics::execute_self_test("sda; rm -rf /");
    assert!(
        res_invalid.is_err(),
        "Must reject path with injection characters"
    );
    assert!(res_invalid
        .unwrap_err()
        .contains("Invalid block device path"));

    let res_invalid_dir = disk_lens::diagnostics::execute_self_test("/tmp/fake_disk");
    assert!(res_invalid_dir.is_err(), "Must reject non-/dev/ paths");
    assert!(res_invalid_dir
        .unwrap_err()
        .contains("Invalid block device path"));

    let res_abort_invalid = disk_lens::diagnostics::abort_self_test("/sys/block/sda");
    assert!(
        res_abort_invalid.is_err(),
        "Must reject invalid dev path on abort"
    );

    // 2. Real path execution returns either Ok (started) or graceful message when smartctl is absent
    let res = disk_lens::diagnostics::execute_self_test("/dev/sda");
    match res {
        Ok(msg) => {
            assert!(
                msg.to_lowercase().contains("self-test"),
                "Ok message must indicate self-test: {}",
                msg
            );
        }
        Err(err) => {
            assert!(
                err.contains("smartctl")
                    || err.contains("smartmontools")
                    || err.contains("Permission denied")
                    || err.contains("Operation not permitted"),
                "Err message must be user-friendly: {}",
                err
            );
        }
    }
}

#[test]
fn test_unified_shell_toolbar_and_footer_rendered() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut app = DiskLensApp::default();
    app.selected_tab = ActiveTab::DiagnosticsSmart;
    app.smart_state.devices = sample_telemetry_devices();
    app.smart_state.is_loaded = true;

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

    // Top Toolbar: Search field & Ctrl K shortcut
    assert!(
        texts
            .iter()
            .any(|t| t.contains("Search files, pages and commands")),
        "Must render redesigned top toolbar search field"
    );
    assert!(
        texts.iter().any(|t| t.contains("Ctrl K")),
        "Must render Ctrl K command palette shortcut chip"
    );

    // Sidebar: Modern navigation sections & branding
    assert!(
        texts.iter().any(|t| t == "DiskLENS"),
        "Must render DiskLENS sidebar brand"
    );
    assert!(
        texts.iter().any(|t| t.to_uppercase() == "EXPLORE"),
        "Must render Explore sidebar section"
    );
    assert!(
        texts.iter().any(|t| t.to_uppercase() == "SYSTEM"),
        "Must render System sidebar section"
    );

    // Status Footer: intentionally removed per seamless design (Brief §1A: footer removed, content extends to window bottom)
    assert!(
        !texts.iter().any(|t| t == "Ready"),
        "Bottom footer must remain removed for seamless glass layout"
    );
}

#[test]
fn test_drive_maintenance_trim_and_btrfs_diagnostics() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut app = DiskLensApp::default();
    app.selected_tab = ActiveTab::DiagnosticsSmart;
    let mut devices = sample_telemetry_devices();
    // Add btrfs mount to first device
    devices[0].mounts = vec![("/".to_string(), "btrfs".to_string())];
    app.smart_state.devices = devices;
    app.smart_state.is_loaded = true;

    // 1. Initial render should show the maintenance card
    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 900.0));
    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input.clone(), |ctx| {
        app.render_app_ui(ctx);
    });

    let mut texts: Vec<String> = Vec::new();
    for s in &output.shapes {
        if let egui::epaint::Shape::Text(t) = &s.shape {
            texts.push(t.galley.text().to_string());
        }
    }

    assert!(
        texts
            .iter()
            .any(|t| t.contains("STORAGE MAINTENANCE & LIFESPAN OPTIMIZATION")),
        "Must render STORAGE MAINTENANCE card"
    );
    assert!(
        texts.iter().any(|t| t.contains("Run SSD TRIM")),
        "Must render 'Run SSD TRIM' action button"
    );
    assert!(
        texts.iter().any(|t| t.contains("Check Snapshots")),
        "Must render 'Check Snapshots' button for Btrfs filesystems"
    );

    // 2. Simulate TRIM feedback
    app.smart_state.trim_feedback =
        Some(("/: 1.2 GiB (1288490188 bytes) trimmed".to_string(), true));

    let output_fb = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });

    let mut texts_fb: Vec<String> = Vec::new();
    for s in &output_fb.shapes {
        if let egui::epaint::Shape::Text(t) = &s.shape {
            texts_fb.push(t.galley.text().to_string());
        }
    }

    assert!(
        texts_fb
            .iter()
            .any(|t| t.contains("TRIM Result") && t.contains("trimmed")),
        "Must display TRIM feedback banner when complete"
    );
}

#[test]
fn test_manage_fstrim_and_btrfs_subvolume_execution() {
    use disk_lens::manage::StorageManager;
    use std::path::Path;

    // Calling execute_fstrim on a non-existent path should return Err safely without panic
    let fake_path = Path::new("/nonexistent_disklens_mount_test");
    let trim_res = StorageManager::execute_fstrim(fake_path);
    assert!(trim_res.is_err(), "Non-existent path must return Err");

    // Calling query_btrfs_subvolumes on a non-existent path should return Err safely without panic
    let btrfs_res = StorageManager::query_btrfs_subvolumes(fake_path);
    assert!(
        btrfs_res.is_err(),
        "Non-existent path must return Err for btrfs query"
    );
}

#[test]
fn test_drive_health_multi_resolution_audit() {
    use disk_lens::ui::layout_kit::audit;

    for w in [1100.0, 1280.0, 1600.0, 1920.0] {
        let ctx = egui::Context::default();
        AppTheme::apply_dark(&ctx);

        let mut app = DiskLensApp::default();
        app.selected_tab = ActiveTab::DiagnosticsSmart;
        app.smart_state.devices = sample_telemetry_devices();
        app.smart_state.is_loaded = true;

        let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 1013.0));
        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(screen_rect);

        audit::begin();
        let output = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });
        let problems = audit::end();
        assert!(
            problems.is_empty(),
            "Layout audit failed at width {}px: {:?}",
            w,
            problems
        );

        // Verify content cards don't overflow viewport
        let mut right_edges: Vec<f32> = Vec::new();
        for s in &output.shapes {
            let rect = s.shape.visual_bounding_rect();
            if rect.min.x >= 50.0 && rect.width() > 200.0 && rect.height() >= 30.0 && rect.max.x <= w + 1.0 {
                right_edges.push(rect.max.x);
            }
        }
        let max_right = right_edges.iter().copied().fold(0.0_f32, f32::max);
        let right_margin = w - max_right;
        assert!(
            (right_margin - 24.0).abs() <= 2.5,
            "Drive Health page right margin must be ~24px at width {}px, got {:.1}px",
            w,
            right_margin
        );
    }
}
