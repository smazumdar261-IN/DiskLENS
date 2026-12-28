use disk_lens::app::{ActiveTab, DiskLensApp};
use disk_lens::theme::AppTheme;
use disk_lens::ui::health_logs::{
    is_at_bottom, visible_range, LogBuffer, LogEntry, LogFilter, LogLevel, LOG_ROW_H,
};
use disk_lens::ui::layout_kit::audit;
use eframe::egui::{self, Pos2, Rect, Vec2};

#[test]
fn test_log_buffer_bounded_capacity_and_drop_oldest() {
    let mut buf = LogBuffer::new(50);
    assert_eq!(buf.len(), 0);
    assert_eq!(buf.dropped(), 0);

    for i in 0..120 {
        buf.push(LogEntry {
            time: format!("12:00:{:02}", i % 60),
            level: if i % 2 == 0 {
                LogLevel::Info
            } else {
                LogLevel::Warn
            },
            source: "test".to_string(),
            message: format!("Log entry #{}", i),
        });
    }

    assert_eq!(buf.len(), 50, "Buffer must cap at exactly 50 entries");
    assert_eq!(buf.dropped(), 70, "Must track 70 dropped older entries");
    assert_eq!(
        buf.get(0).unwrap().message,
        "Log entry #70",
        "Oldest retained entry must be #70 after dropping first 70"
    );
    assert_eq!(
        buf.get(49).unwrap().message,
        "Log entry #119",
        "Newest entry must be #119"
    );
}

#[test]
fn test_log_filter_level_and_query_matching() {
    let mut buf = LogBuffer::new(100);
    buf.push(LogEntry {
        time: "10:00:00".into(),
        level: LogLevel::Info,
        source: "kernel".into(),
        message: "Mounted /dev/nvme0n1p2 on /boot".into(),
    });
    buf.push(LogEntry {
        time: "10:00:01".into(),
        level: LogLevel::Warn,
        source: "btrfs".into(),
        message: "Scrub started on /home".into(),
    });
    buf.push(LogEntry {
        time: "10:00:02".into(),
        level: LogLevel::Error,
        source: "smartctl".into(),
        message: "Read failure on sector 4096".into(),
    });
    buf.push(LogEntry {
        time: "10:00:03".into(),
        level: LogLevel::Debug,
        source: "udev".into(),
        message: "Subscribed to netlink socket".into(),
    });

    // 1. All levels, empty query
    let mut filter = LogFilter::default();
    let all_idx = buf.matching(&filter);
    assert_eq!(all_idx.len(), 4);

    // 2. Info only
    filter.levels = [false, true, false, false];
    let info_idx = buf.matching(&filter);
    assert_eq!(info_idx.len(), 1);
    assert_eq!(info_idx[0], 0);

    // 3. Errors only
    filter.levels = [false, false, false, true];
    let err_idx = buf.matching(&filter);
    assert_eq!(err_idx.len(), 1);
    assert_eq!(err_idx[0], 2);

    // 4. Query search across message and source
    filter.levels = [true, true, true, true];
    filter.set_query("btrfs");
    let btrfs_idx = buf.matching(&filter);
    assert_eq!(btrfs_idx.len(), 1);
    assert_eq!(btrfs_idx[0], 1);

    filter.set_query("SECTOR");
    let sector_idx = buf.matching(&filter);
    assert_eq!(sector_idx.len(), 1);
    assert_eq!(sector_idx[0], 2);

    filter.set_query("nonexistent");
    assert!(buf.matching(&filter).is_empty());
}

#[test]
fn test_log_buffer_counts_per_level() {
    let mut buf = LogBuffer::new(100);
    buf.push(LogEntry {
        time: "10:00:00".into(),
        level: LogLevel::Debug,
        source: "a".into(),
        message: "m1".into(),
    });
    buf.push(LogEntry {
        time: "10:00:01".into(),
        level: LogLevel::Info,
        source: "b".into(),
        message: "m2".into(),
    });
    buf.push(LogEntry {
        time: "10:00:02".into(),
        level: LogLevel::Info,
        source: "c".into(),
        message: "m3".into(),
    });
    buf.push(LogEntry {
        time: "10:00:03".into(),
        level: LogLevel::Warn,
        source: "d".into(),
        message: "m4".into(),
    });
    buf.push(LogEntry {
        time: "10:00:04".into(),
        level: LogLevel::Error,
        source: "e".into(),
        message: "m5".into(),
    });

    let c = buf.counts();
    assert_eq!(c[0], 1, "Debug count");
    assert_eq!(c[1], 2, "Info count");
    assert_eq!(c[2], 1, "Warn count");
    assert_eq!(c[3], 1, "Error count");
}

#[test]
fn test_auto_follow_and_visible_range() {
    assert!(is_at_bottom(1000.0, 1000.0, 8.0));
    assert!(is_at_bottom(995.0, 1000.0, 8.0));
    assert!(!is_at_bottom(500.0, 1000.0, 8.0));

    let range = visible_range(160.0, 320.0, LOG_ROW_H, 100, 2);
    // 160 / 32 = 5, (160+320) / 32 = 15. With overscan 2: 3..17
    assert_eq!(range, 3..17);
}

#[test]
fn test_app_renders_redesigned_logs_page() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut app = DiskLensApp::default();
    app.selected_tab = ActiveTab::SystemLogs;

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
        texts.iter().any(|t| t.contains("Logs")),
        "Must render 'Logs' title"
    );
    assert!(
        texts.iter().any(|t| t.contains("JOURNALD STREAM")),
        "Must render 'JOURNALD STREAM' pill"
    );
    assert!(
        texts.iter().any(|t| t.contains("EVENT STREAM")),
        "Must render 'EVENT STREAM' section header"
    );
    assert!(
        texts.iter().any(|t| t.contains("Follow")),
        "Must render 'Follow' toggle button"
    );
    assert!(
        texts.iter().any(|t| t.contains("Copy")),
        "Must render 'Copy' action button"
    );
    assert!(
        texts.iter().any(|t| t.contains("Export")),
        "Must render 'Export' action button"
    );
    assert!(
        texts.iter().any(|t| t.contains("Clear")),
        "Must render 'Clear' action button"
    );
    assert!(
        texts.iter().any(|t| t.contains("TIME")),
        "Must render 'TIME' column header"
    );
    assert!(
        texts.iter().any(|t| t.contains("LEVEL")),
        "Must render 'LEVEL' column header"
    );
    assert!(
        texts.iter().any(|t| t.contains("SOURCE")),
        "Must render 'SOURCE' column header"
    );
    assert!(
        texts.iter().any(|t| t.contains("MESSAGE")),
        "Must render 'MESSAGE' column header"
    );
}

#[test]
fn test_logs_page_multi_resolution_audit() {
    for w in [1100.0, 1280.0, 1600.0, 1920.0] {
        let ctx = egui::Context::default();
        AppTheme::apply_dark(&ctx);

        let mut app = DiskLensApp::default();
        app.selected_tab = ActiveTab::SystemLogs;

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
            "Layout audit failed for Logs page at width {}px: {:?}",
            w,
            problems
        );

        // Verify content cards symmetry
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
            "Logs page right margin must be ~24px at width {}px, got {:.1}px",
            w,
            right_margin
        );
    }
}
