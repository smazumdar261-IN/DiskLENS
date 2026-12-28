use disk_lens::app::{ActiveTab, AnalysisState, DiskLensApp};
use disk_lens::models::{ScanIssue, ScanIssueType, ScanProgress};
use disk_lens::theme::AppTheme;
use egui::{Pos2, Rect, Vec2};
use std::path::PathBuf;

#[test]
fn test_scanning_view_corrections_and_layout_saturation() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut app = DiskLensApp::default();
    app.selected_tab = ActiveTab::Scanning;

    // Simulate exact telemetry matching user's Screenshot 23-24-24:
    // 22 restricted issues: 12 systemd private directories + 10 general permission denied
    let mut progress = ScanProgress {
        scanned_files: 1_209_383,
        scanned_dirs: 43_819,
        scanned_bytes: 45_700_000_000,
        elapsed_secs: 15.0,
        is_paused: false,
        total_issues: 22,
        ..Default::default()
    };

    progress
        .issue_counts
        .push((ScanIssueType::PermissionDenied, 22));

    // Add 12 systemd private dirs
    for i in 1..=12 {
        progress.issues.push(ScanIssue {
            id: format!("sys_{}", i),
            path: PathBuf::from(format!("/tmp/systemd-private-6b9968be41394a509939a738c6d17df4-systemd-timesyncd.service-tXvC7{}/tmp", i)),
            issue_type: ScanIssueType::PermissionDenied,
            severity: "error",
            timestamp: "00:00:01".to_string(),
        });
    }

    // Add 10 non-systemd system dirs
    let system_paths = [
        "/tmp/snap-private-tmp/snap.chromium",
        "/etc/ppp/peers",
        "/etc/credstore.encrypted",
        "/etc/cups/ssl",
        "/etc/chatscripts",
        "/etc/polkit-1/rules.d",
        "/etc/sudoers.d",
        "/etc/ssl/private",
        "/var/spool/cron/atjobs",
        "/var/spool/rsyslog",
    ];

    for (idx, p) in system_paths.iter().enumerate() {
        progress.issues.push(ScanIssue {
            id: format!("path_{}", idx),
            path: PathBuf::from(p),
            issue_type: ScanIssueType::PermissionDenied,
            severity: "error",
            timestamp: format!("00:00:{:02}", idx + 2),
        });
    }

    // Add recent activity paths
    for i in 1..=20 {
        progress.recent_paths.push((
            format!(
                "/home/user/.local/share/icons/WhiteSur-dark/apps/32/app_{}.svg",
                i
            ),
            15.0 - (i as f64 * 0.5),
        ));
    }

    app.session.progress = progress;
    app.session.analysis_state = AnalysisState::Scanning {
        target_path: PathBuf::from("/"),
    };
    app.session.is_scanning = true;

    let viewports = [
        (1472.0_f32, 795.0_f32),
        (1920.0_f32, 1080.0_f32),
        (1280.0_f32, 800.0_f32),
    ];

    for (w, h) in viewports {
        let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(screen_rect);

        let output = ctx.run(raw_input, |ctx| {
            app.render_app_ui(ctx);
        });

        assert!(
            output.shapes.len() > 50,
            "Scanning view at {}x{} should render full dashboard shapes, got {}",
            w,
            h,
            output.shapes.len()
        );
    }
}

#[test]
fn test_live_performance_graph_and_balanced_after_scan_grid() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let progress = ScanProgress {
        scanned_files: 54_210,
        scanned_dirs: 3_120,
        scanned_bytes: 18_400_000_000,
        elapsed_secs: 12.0,
        is_paused: false,
        ..Default::default()
    };

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1472.0, 1600.0));
    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            disk_lens::ui::scanning_view::render_scanning_view(
                ui,
                "/home/user",
                &progress,
                true,
                &mut None,
                &mut || {},
                &mut || {},
                &mut || {},
                &mut || {},
                &mut |_| {},
            );
        });
    });

    let mut texts = Vec::new();
    let mut rect_fills = Vec::new();

    fn inspect_shapes(
        s: &egui::epaint::Shape,
        texts: &mut Vec<String>,
        rect_fills: &mut Vec<(egui::Color32, Rect)>,
    ) {
        match s {
            egui::epaint::Shape::Text(t) => {
                texts.push(t.galley.job.text.clone());
            }
            egui::epaint::Shape::Rect(r) => {
                rect_fills.push((r.fill, r.rect));
            }
            egui::epaint::Shape::Vec(v) => {
                for nested in v {
                    inspect_shapes(nested, texts, rect_fills);
                }
            }
            _ => {}
        }
    }

    for s in &output.shapes {
        inspect_shapes(&s.shape, &mut texts, &mut rect_fills);
    }

    // 1. Verify Scan performance live graph elements
    assert!(
        texts.iter().any(|t| t == "Scan performance · live"),
        "Must render 'Scan performance · live' header"
    );
    assert!(
        texts.iter().any(|t| t == "CURRENT RATE"),
        "Must render 'CURRENT RATE' metric label"
    );
    assert!(
        texts.iter().any(|t| t == "AVERAGE RATE"),
        "Must render 'AVERAGE RATE' metric label"
    );
    assert!(
        texts.iter().any(|t| t == "0s (Now)"),
        "Must render graph X-axis '0s (Now)' label"
    );
    assert!(
        texts.iter().any(|t| t == "-30s"),
        "Must render graph X-axis '-30s' label"
    );
    assert!(
        texts.iter().any(|t| t == "0 B/s"),
        "Must render graph Y-axis baseline '0 B/s' label"
    );

    // Verify graph dark backdrop container
    assert!(
        rect_fills
            .iter()
            .any(|(fill, _)| *fill == egui::Color32::from_rgb(11, 18, 30)),
        "Must render Windows Explorer style dark graph container background (#0b121e)"
    );

    // 2. Verify After the scan balanced 2x2 tile grid
    assert!(
        texts.iter().any(|t| t == "After the scan"),
        "Must render 'After the scan' header"
    );
    assert!(
        texts.iter().any(|t| t == "Storage map"),
        "Must render 'Storage map' tile"
    );
    assert!(
        texts.iter().any(|t| t == "Large files"),
        "Must render 'Large files' tile"
    );
    assert!(
        texts.iter().any(|t| t == "Duplicates"),
        "Must render 'Duplicates' tile"
    );
    assert!(
        texts.iter().any(|t| t == "Safe Trash"),
        "Must render 'Safe Trash' tile"
    );

    // Verify 4 interactive tile backgrounds (#121a2a)
    let tile_count = rect_fills
        .iter()
        .filter(|(fill, r)| *fill == egui::Color32::from_rgb(18, 26, 42) && r.height() >= 30.0)
        .count();
    assert!(
        tile_count >= 4,
        "Must render at least 4 destination action tiles in 2x2 grid, found {}",
        tile_count
    );
}
