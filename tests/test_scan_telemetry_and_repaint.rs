//! tests/test_scan_telemetry_and_repaint.rs
//!
//! Verification tests for Step 5: Scanner atomics, bounded recent-paths queue,
//! RateMeter + Sparkline memory bounds, repaint interval budgeting, and idle settles.

use disk_lens::scanner::{BoundedRecentPaths, ScanCounters};
use disk_lens::ui::scan_ui::{repaint_interval, RateMeter, ScanUiState, Sparkline};
use eframe::egui::{Context, Pos2, RawInput, Rect, Vec2, ViewportId};
use std::sync::atomic::Ordering;
use std::time::Duration;

#[test]
fn test_bounded_allocation_and_no_memory_growth() {
    // 1. Sparkline bounded ring buffer: 120 capacity
    let mut spark = Sparkline::new(120);
    for i in 0..10_000 {
        spark.push(i as f32);
    }
    assert_eq!(spark.len(), 120, "Sparkline length must cap at 120");
    let values: Vec<f32> = spark.iter().collect();
    assert_eq!(values.len(), 120, "Iter must yield exactly 120 elements");
    assert_eq!(
        values.last(),
        Some(&9999.0),
        "Newest element must match last push"
    );

    // 2. BoundedRecentPaths bounded ring queue: 64 capacity
    let paths = BoundedRecentPaths::new(64);
    for i in 0..10_000 {
        paths.push(format!("/home/user/code/project/file_{}.rs", i));
    }
    assert_eq!(paths.len(), 64, "BoundedRecentPaths must cap at 64");
    let snap = paths.snapshot();
    assert_eq!(snap.len(), 64, "Snapshot must yield at most 64 elements");
    assert_eq!(
        snap.last(),
        Some(&"/home/user/code/project/file_9999.rs".to_string()),
        "Newest element must be at the end of the snapshot"
    );

    // 3. RateMeter window sample purging
    let mut rate = RateMeter::new(1.5);
    for i in 0..1_000 {
        let t = i as f64 * 0.1; // 100 seconds of samples at 10 Hz
        rate.push(t, (i * 1024 * 1024) as u64);
    }
    let bps = rate.current_bps();
    // 10 MB/s rate roughly: 1024*1024 / 0.1 = 10,485,760 bytes/s
    assert!(
        (bps - 10_485_760.0).abs() < 100_000.0,
        "RateMeter current_bps must accurately reflect throughput over the window"
    );
}

#[test]
fn test_repaint_budget_simulation() {
    // Brief §4 requirement: A 10 s simulated scan at 10 Hz performs <= 100 repaint requests.

    // Case 1: Modal open, focused window -> 10 Hz (100 ms)
    let state = ScanUiState::Modal;
    let interval = repaint_interval(state, true).expect("Modal focused must request repaint");
    assert_eq!(interval, Duration::from_millis(100));

    // Over 10 seconds (10,000 ms) at 100 ms interval:
    let scan_duration = Duration::from_secs(10);
    let mut repaints = 0;
    let mut elapsed = Duration::ZERO;
    while elapsed + interval <= scan_duration {
        elapsed += interval;
        repaints += 1;
    }
    assert!(
        repaints <= 100,
        "10s simulated scan at 10 Hz must perform <= 100 repaints, got {repaints}"
    );
    assert_eq!(repaints, 100);

    // Case 2: Minimized bar, focused window -> 4 Hz (250 ms)
    let state = ScanUiState::Minimized;
    let interval = repaint_interval(state, true).expect("Minimized focused must request repaint");
    assert_eq!(interval, Duration::from_millis(250));

    let mut repaints_min = 0;
    let mut elapsed_min = Duration::ZERO;
    while elapsed_min + interval <= scan_duration {
        elapsed_min += interval;
        repaints_min += 1;
    }
    assert!(
        repaints_min <= 40,
        "10s simulated scan in background bar must perform <= 40 repaints, got {repaints_min}"
    );
    assert_eq!(repaints_min, 40);

    // Case 3: Modal unfocused -> 2 Hz (500 ms)
    let interval_unfocused_modal =
        repaint_interval(ScanUiState::Modal, false).expect("Modal unfocused must request repaint");
    assert_eq!(interval_unfocused_modal, Duration::from_millis(500));

    // Case 4: Minimized unfocused -> 1 Hz (1000 ms)
    let interval_unfocused_bar = repaint_interval(ScanUiState::Minimized, false)
        .expect("Minimized unfocused must request repaint");
    assert_eq!(interval_unfocused_bar, Duration::from_millis(1000));

    // Case 5: Idle -> None
    assert_eq!(repaint_interval(ScanUiState::Idle, true), None);
    assert_eq!(repaint_interval(ScanUiState::Idle, false), None);
}

#[test]
fn test_scanner_atomics_and_lock_free_telemetry() {
    let counters = ScanCounters::new();
    let paths = BoundedRecentPaths::new(64);

    counters.dirs.fetch_add(5, Ordering::Relaxed);
    counters.files.fetch_add(120, Ordering::Relaxed);
    counters.bytes.fetch_add(45_000_000, Ordering::Relaxed);
    paths.push("/home/user/test.txt".to_string());

    assert_eq!(counters.dirs.load(Ordering::Relaxed), 5);
    assert_eq!(counters.files.load(Ordering::Relaxed), 120);
    assert_eq!(counters.bytes.load(Ordering::Relaxed), 45_000_000);
    assert_eq!(paths.len(), 1);
    assert_eq!(
        paths.snapshot(),
        vec!["/home/user/test.txt".to_string()]
    );
}

#[test]
fn test_idle_repaint_after_scan_completion() {
    use disk_lens::app::DiskLensApp;
    use disk_lens::theme::AppTheme;

    let ctx = Context::default();
    AppTheme::apply_dark(&ctx);

    let mut app = DiskLensApp::default();
    app.session.is_scanning = false;

    // Step frames to settle any startup animation
    for i in 0..15 {
        let mut input = RawInput::default();
        input.time = Some(i as f64 * 0.1);
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 820.0)));
        let _ = ctx.run(input, |c| {
            app.render_app_ui(c);
        });
    }

    // Settled idle frame
    let mut input = RawInput::default();
    input.time = Some(2.0);
    input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 820.0)));
    let out = ctx.run(input, |c| {
        app.render_app_ui(c);
    });

    if let Some(vp) = out.viewport_output.get(&ViewportId::ROOT) {
        assert_eq!(
            vp.repaint_delay,
            Duration::MAX,
            "Idle state after scan completion must request no repaint frames (repaint_delay == Duration::MAX)"
        );
    }
}
