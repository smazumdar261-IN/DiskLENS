//! tests/test_scan_modal_data_integrity.rs
//!
//! Verification tests for D12 (honest progress/ETA denominator) and D13 (decimal units formatting).

use disk_lens::ui::scan_ui::{estimate_total, eta_seconds, progress_fraction, EstimateSource};
use disk_lens::ui::viz::fmt_size;

#[test]
fn test_d12_honest_progress_estimation_with_brief_numbers() {
    let gb = |x: f64| (x * 1e9) as u64;

    // Case 1: Target /home/user (not mount root), drive used 118.34 GB, last scan 64.60 GB
    let est = estimate_total(Some(gb(64.60)), false, Some(gb(118.34)));
    assert_eq!(est.source, EstimateSource::LastScan);
    assert_eq!(est.total_bytes, Some(gb(64.60)));

    // Progress at 41.97 GB scanned:
    let frac = progress_fraction(gb(41.97), &est, false);
    assert!(
        frac.is_some(),
        "Progress fraction should be determinate when last scan exists"
    );
    let f = frac.unwrap();
    // 41.97 / 64.60 = 0.64969 (~65.0%)
    assert!(
        (f - 0.6497).abs() < 0.005,
        "Fraction must be ~0.65 against folder target, got {f}"
    );
    // Must NOT be ~0.35 against the 118 GB drive used!
    assert!(
        (f - (41.97 / 118.34) as f32).abs() > 0.15,
        "Fraction must not use drive used as denominator!"
    );

    // ETA at 690 MB/s rate with 62.0s elapsed:
    let eta = eta_seconds(gb(41.97), &est, 6.9e8, 62.0);
    assert!(
        eta.is_some(),
        "ETA must be available when estimate and rate exist"
    );
    let s = eta.unwrap();
    // (64.60 - 41.97) GB / 690 MB/s = 22.63 GB / 0.69 GB/s = ~32.8s (~33s left)
    assert!((s - 32.8).abs() < 1.0, "ETA must be ~33s, got {s}s");

    // Case 2: Target /home/user with NO history and NOT a mount root
    let est_unknown = estimate_total(None, false, Some(gb(118.34)));
    assert_eq!(est_unknown.source, EstimateSource::Unknown);
    assert_eq!(est_unknown.total_bytes, None);
    assert_eq!(
        progress_fraction(gb(41.97), &est_unknown, false),
        None,
        "Must be indeterminate (None) when total is unknown"
    );
    assert_eq!(
        eta_seconds(gb(41.97), &est_unknown, 6.9e8, 62.0),
        None,
        "ETA must be None (estimating...) when total is unknown"
    );

    // Case 3: Target IS the mount root (e.g. "/")
    let est_root = estimate_total(None, true, Some(gb(118.34)));
    assert_eq!(est_root.source, EstimateSource::DriveUsed);
    assert_eq!(est_root.total_bytes, Some(gb(118.34)));
    let frac_root = progress_fraction(gb(41.97), &est_root, false).unwrap();
    assert!(
        (frac_root - (41.97 / 118.34) as f32).abs() < 0.005,
        "Root target uses drive used"
    );
}

#[test]
fn test_d13_drive_details_use_decimal_units_not_binary_labelled_gb() {
    // Binary values from old modal: 116.32 GiB, 110.22 GiB, 6.10 GiB
    // In decimal bytes:
    let total_bytes: u64 = 124_900_000_000; // 124.90 GB (Home & Volumes figure)
    let used_bytes: u64 = 118_340_000_000; // 118.34 GB (Home & Volumes figure)
    let free_bytes: u64 = 6_520_000_000; // 6.52 GB free

    let fmt_total = fmt_size(total_bytes);
    let fmt_used = fmt_size(used_bytes);
    let fmt_free = fmt_size(free_bytes);

    assert_eq!(
        fmt_total, "124.90 GB",
        "Total space must be formatted as decimal GB"
    );
    assert_eq!(
        fmt_used, "118.34 GB",
        "Used space must be formatted as decimal GB"
    );
    assert_eq!(
        fmt_free, "6.52 GB",
        "Free space must be formatted as decimal GB"
    );

    // Negative assertions: must NOT format as GiB labelled "GB"
    assert_ne!(
        fmt_total, "116.32 GB",
        "Must not output 116.32 GB (GiB labelled GB)"
    );
    assert_ne!(
        fmt_used, "110.22 GB",
        "Must not output 110.22 GB (GiB labelled GB)"
    );
    assert_ne!(
        fmt_free, "6.10 GB",
        "Must not output 6.10 GB (GiB labelled GB)"
    );
}

#[test]
fn test_background_scan_bar_audit_across_resolutions() {
    use disk_lens::ui::glass::CARD_PAD_X;
    use disk_lens::ui::layout_kit::audit;
    use disk_lens::ui::scan_ui::{background_scan_bar, BarInfo, BAR_BTN_H, BAR_H};
    use egui::{Context, LayerId, Pos2, RawInput, Rect, Vec2};

    let ctx = Context::default();
    let widths = [800.0_f32, 960.0, 1024.0, 1100.0, 1280.0, 1600.0, 1920.0];

    for total_w in widths {
        let mut input = RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(total_w, 300.0)));
        let _ = ctx.run(input, |c| {
            let p = c.layer_painter(LayerId::background());
            audit::begin();

            // Central panel card content area (e.g. sidebar 216px + margins)
            let card_x = 241.0;
            let bar_w = total_w - card_x - 25.0; // matches card rect on Home page
            let rect = Rect::from_min_size(Pos2::new(card_x, 20.0), Vec2::new(bar_w, BAR_H));

            let hits = background_scan_bar(
                &p,
                rect,
                &BarInfo {
                    title: "Background scan",
                    detail: "1,209,383 files · 45.70 GB indexed",
                    frac: Some(0.65),
                    paused: false,
                },
            );

            // Right gap of Cancel button:
            let right_gap = rect.right() - hits.cancel.right();
            assert!(
                (right_gap - CARD_PAD_X).abs() <= 1.0,
                "At width {total_w}px: Cancel right gap is {right_gap}px, must be {CARD_PAD_X} ± 1px"
            );

            // Button height and vertical centering:
            assert_eq!(hits.cancel.height(), BAR_BTN_H, "Buttons must be {BAR_BTN_H}px high");
            let top_gap = hits.cancel.top() - rect.top();
            let bot_gap = rect.bottom() - hits.cancel.bottom();
            assert!(
                (top_gap - bot_gap).abs() <= 1.0,
                "Cancel button must be vertically centered in the bar"
            );
            assert!(
                top_gap >= 8.0 && bot_gap >= 8.0,
                "Buttons must have >= 8px breathing room top and bottom"
            );

            // Button order and no overlap:
            assert!(hits.view.right() < hits.pause.left(), "View live and Pause must not overlap");
            assert!(hits.pause.right() < hits.cancel.left(), "Pause and Cancel must not overlap");

            let problems = audit::end();
            assert!(problems.is_empty(), "Audit failures at {total_w}px: {problems:#?}");
        });
    }
}
