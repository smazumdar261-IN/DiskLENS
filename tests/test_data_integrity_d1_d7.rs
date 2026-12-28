use disk_lens::history::ScanSnapshotRecord;
use disk_lens::ui::storage_view::{build_home_data, StorageViewState};
use disk_lens::ui::viz::data_checks;

#[test]
fn test_d1_breakdown_vs_capacity() {
    let state = StorageViewState::new();
    // Simulate real single drive: total = 124.9 GB, used = 117.56 GB
    let home_data = build_home_data(&state, None, None, 1_540_000_000, 0, None);
    let category_sum: u64 = home_data.categories.iter().map(|c| c.bytes).sum();
    let check = data_checks::breakdown_vs_capacity(category_sum, home_data.total_all_drives);
    assert!(
        check.is_none(),
        "D1 violation: category breakdown ({} B) exceeds capacity ({} B): {:?}",
        category_sum,
        home_data.total_all_drives,
        check
    );
}

#[test]
fn test_d2_history_kpi_latest_scan_not_zero_tmp() {
    let snaps = vec![
        ScanSnapshotRecord {
            id: "snap-1".into(),
            timestamp: "2026-10-30 10:00".into(),
            root_path: "/home/user".into(),
            total_size_bytes: 55_340_000_000,
            file_count: 100_000,
            dir_count: 10_000,
            duration_seconds: 12.0,
            top_subdirs: vec![("Downloads".into(), 15_000_000_000)],
        },
        ScanSnapshotRecord {
            id: "snap-2".into(),
            timestamp: "2026-10-31 12:00".into(),
            root_path: "/tmp".into(),
            total_size_bytes: 0,
            file_count: 0,
            dir_count: 0,
            duration_seconds: 0.1,
            top_subdirs: vec![],
        },
    ];

    // Default target should be newest non-empty target: "/home/user"
    let default_target = disk_lens::ui::history_view::default_target_for_snapshots(&snaps);
    assert_eq!(
        default_target, "/home/user",
        "D2: default target must be newest non-empty scan, not /tmp"
    );

    let latest_size =
        disk_lens::ui::history_view::latest_scan_size_for_target(&snaps, &default_target);
    assert_eq!(
        latest_size, 55_340_000_000,
        "D2: latest scan size must be non-zero for selected target"
    );
}

#[test]
fn test_d3_history_top_grower_matches_expanding_table() {
    let snaps = vec![
        ScanSnapshotRecord {
            id: "snap-2".into(),
            timestamp: "2026-10-31 10:00".into(),
            root_path: "/home/user".into(),
            total_size_bytes: 52_980_000_000,
            file_count: 95_000,
            dir_count: 9_500,
            duration_seconds: 11.0,
            top_subdirs: vec![("Downloads".into(), 14_980_000_000)],
        },
        ScanSnapshotRecord {
            id: "snap-1".into(),
            timestamp: "2026-10-20 10:00".into(),
            root_path: "/home/user".into(),
            total_size_bytes: 50_000_000_000,
            file_count: 90_000,
            dir_count: 9_000,
            duration_seconds: 10.0,
            top_subdirs: vec![("Downloads".into(), 12_000_000_000)],
        },
    ];

    let (expanding, _) =
        disk_lens::ui::history_view::compute_growth_lists(&snaps, "/home/user");
    assert!(
        !expanding.is_empty(),
        "Expanding directories must not be empty"
    );
    let first_row = &expanding[0];

    let top_grower =
        disk_lens::ui::history_view::kpi_top_grower(&snaps, "/home/user", &expanding);
    assert!(
        top_grower.is_some(),
        "D3: top grower KPI must exist when expanding table has rows"
    );
    let (name, delta, _pct) = top_grower.unwrap();
    assert_eq!(name, "Downloads");
    assert_eq!(delta, first_row.1);
}

#[test]
fn test_d4_reclaimable_single_source_of_truth() {
    let cleanable = 1_540_000_000_u64;
    let duplicates = 2_260_000_000_u64;

    let home_rec =
        disk_lens::ui::storage_view::compute_reclaimable_breakdown(cleanable, duplicates);
    let home_total = home_rec.total();

    let hist_rec = disk_lens::ui::history_view::reclaimable_breakdown();
    let hist_total = hist_rec.total();

    let sidebar_badge = disk_lens::ui::sidebar::cleanup_badge_bytes();

    let check1 = data_checks::same_metric("Reclaimable", home_total, hist_total);
    assert!(
        check1.is_none(),
        "D4 violation between Home and History: {:?}",
        check1
    );

    let check2 = data_checks::same_metric("Reclaimable", home_total, sidebar_badge);
    assert!(
        check2.is_none(),
        "D4 violation between Home and Sidebar: {:?}",
        check2
    );
}

#[test]
fn test_d5_home_footer_no_zero_files() {
    let summary = disk_lens::ui::home::ScanSummary {
        age: std::time::Duration::from_secs(7200),
        files: 0,
        secs: 1.0,
        path: "/home/user".into(),
    };
    let text = disk_lens::ui::home::format_status_summary(&summary);
    assert!(
        !text.contains("0 files"),
        "D5 violation: status footer must not show '0 files': {}",
        text
    );
    assert!(
        !text.contains("0 files/s"),
        "D5 violation: status footer must not show '0 files/s': {}",
        text
    );
}

#[test]
fn test_d6_history_chart_single_target_no_empty() {
    let items = vec![
        (100.0, 50.0, "/home/user".to_string()),
        (101.0, 0.0, "/tmp".to_string()),
        (102.0, 0.0, "/home/user".to_string()),
        (103.0, 55.0, "/home/user".to_string()),
    ];

    let pts = disk_lens::ui::history_view::filter_chart_points(&items, "/home/user", true);
    assert_eq!(
        pts.len(),
        2,
        "D6: should only have the 2 non-zero points for /home/user"
    );
    assert_eq!(pts[0], (100.0, 50.0));
    assert_eq!(pts[1], (103.0, 55.0));
}

#[test]
fn test_d7_history_snapshots_filter_and_pagination() {
    let snaps = vec![
        ScanSnapshotRecord {
            id: "snap-1".into(),
            timestamp: "2026-10-30 10:00".into(),
            root_path: "/home/user".into(),
            total_size_bytes: 55_000_000_000,
            file_count: 100_000,
            dir_count: 10_000,
            duration_seconds: 12.0,
            top_subdirs: vec![],
        },
        ScanSnapshotRecord {
            id: "snap-2".into(),
            timestamp: "2026-10-31 12:00".into(),
            root_path: "/tmp".into(),
            total_size_bytes: 0,
            file_count: 0,
            dir_count: 0,
            duration_seconds: 0.1,
            top_subdirs: vec![],
        },
    ];

    // Hide empty scans is ON by default
    let filtered = disk_lens::ui::history_view::filter_snapshots(&snaps, None, true, "");
    assert_eq!(
        filtered.len(),
        1,
        "D7: empty scan (/tmp 0 B) must be filtered out when hide_empty is ON"
    );
    assert_eq!(filtered[0].id, "snap-1");

    // Pagination: 25 per page
    let total_pages = disk_lens::ui::history_view::snapshot_page_count(55, 25);
    assert_eq!(total_pages, 3);
}
