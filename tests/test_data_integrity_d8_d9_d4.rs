use disk_lens::ui::storage_view::compute_reclaimable_breakdown;
use disk_lens::ui::viz::data_checks;
use disk_lens::ui::volumes::{compute_storage_overview, Media, Volume};

/// Helper: convert float gigabytes to bytes
fn gb(val: f64) -> u64 {
    (val * 1e9) as u64
}

fn mb(val: f64) -> u64 {
    (val * 1e6) as u64
}

#[test]
fn test_d8_volumes_mergerfs_double_count_exclusion() {
    // 6 volumes from Brief §2 & §3:
    // UnifiedStorage (mergerfs) is the union of sdc1 + sdd1:
    // sdc1: 245.33 GB total, 159.92 GB used
    // sdd1: 128.17 GB total, 37.98 GB used
    // UnifiedStorage: 373.51 GB total, 197.91 GB used
    // Other drives:
    // sdb2 (/): 124.90 GB total, 119.06 GB used
    // sdb1 (/boot/efi): 0.51 GB total, 0.01 GB used
    // sda1 (/mnt/vm): 235.18 GB total, 96.88 GB used
    // Total physical = 124.90 + 0.51 + 235.18 + 245.33 + 128.17 = 734.09 GB
    // Used physical  = 119.06 + 0.01 + 96.88 + 159.92 + 37.98 = 413.85 GB

    let sdb2 = Volume {
        device: "/dev/sdb2".into(),
        mount: "/".into(),
        also_mounted: vec![],
        fstype: "ext4".into(),
        opts: vec!["rw".into()],
        total: gb(124.90),
        used: gb(119.06),
        avail: gb(5.84),
        reserved: gb(6.39),
        inodes_total: 1000,
        inodes_used: 500,
        media: Media::Ssd,
        label: None,
        uuid: None,
        discard: true,
        system: false,
        is_pool: false,
        pool_member_of: None,
    };

    let sdb1 = Volume {
        device: "/dev/sdb1".into(),
        mount: "/boot/efi".into(),
        also_mounted: vec![],
        fstype: "vfat".into(),
        opts: vec!["rw".into()],
        total: gb(0.51),
        used: gb(0.01),
        avail: gb(0.50),
        reserved: 0,
        inodes_total: 100,
        inodes_used: 10,
        media: Media::Ssd,
        label: None,
        uuid: None,
        discard: false,
        system: false,
        is_pool: false,
        pool_member_of: None,
    };

    let sda1 = Volume {
        device: "/dev/sda1".into(),
        mount: "/mnt/vm".into(),
        also_mounted: vec![],
        fstype: "ext4".into(),
        opts: vec!["rw".into()],
        total: gb(235.18),
        used: gb(96.88),
        avail: gb(138.30),
        reserved: gb(5.0),
        inodes_total: 2000,
        inodes_used: 800,
        media: Media::Ssd,
        label: Some("Virtual Machines".into()),
        uuid: None,
        discard: true,
        system: false,
        is_pool: false,
        pool_member_of: None,
    };

    let sdc1 = Volume {
        device: "/dev/sdc1".into(),
        mount: "/mnt/.sdcard1_raw".into(),
        also_mounted: vec![],
        fstype: "ext4".into(),
        opts: vec!["rw".into()],
        total: gb(245.33),
        used: gb(159.92),
        avail: gb(72.87),
        reserved: gb(12.54),
        inodes_total: 3000,
        inodes_used: 1500,
        media: Media::Removable,
        label: Some("Extended Storage".into()),
        uuid: None,
        discard: false,
        system: false,
        is_pool: false,
        pool_member_of: Some("UnifiedStorage".into()),
    };

    let sdd1 = Volume {
        device: "/dev/sdd1".into(),
        mount: "/mnt/.sdcard2_raw".into(),
        also_mounted: vec![],
        fstype: "exfat".into(),
        opts: vec!["rw".into()],
        total: gb(128.17),
        used: gb(37.98),
        avail: gb(90.19),
        reserved: 0,
        inodes_total: 2000,
        inodes_used: 500,
        media: Media::Removable,
        label: None,
        uuid: None,
        discard: false,
        system: false,
        is_pool: false,
        pool_member_of: Some("UnifiedStorage".into()),
    };

    let unified = Volume {
        device: "1_raw:2_raw".into(),
        mount: "/media/user/UnifiedStorage".into(),
        also_mounted: vec![],
        fstype: "fuse.mergerfs".into(),
        opts: vec!["rw".into()],
        total: gb(373.51),
        used: gb(197.91),
        avail: gb(163.06),
        reserved: gb(12.54),
        inodes_total: 5000,
        inodes_used: 2000,
        media: Media::Network,
        label: Some("UnifiedStorage".into()),
        uuid: None,
        discard: false,
        system: false,
        is_pool: true,
        pool_member_of: None,
    };

    let all_vols = vec![sdb2, sdb1, sda1, sdc1, sdd1, unified];
    assert_eq!(all_vols.len(), 6, "There are 6 mount rows in total");

    // Naive sum of all 6 rows would double-count:
    let naive_total: u64 = all_vols.iter().map(|v| v.total).sum();
    let naive_used: u64 = all_vols.iter().map(|v| v.used).sum();
    assert!(
        naive_total > gb(1100.0),
        "Naive sum is 1.11 TB (double counts)"
    );
    assert!(
        naive_used > gb(600.0),
        "Naive used is 611.76 GB (double counts)"
    );

    // D8 requirement: Exclude pool from physical storage overview:
    // 611.76 GB - 197.91 GB = 413.85 GB of 734.09 GB (56.4%)
    let overview = compute_storage_overview(&all_vols);
    assert_eq!(
        overview.volume_count, 5,
        "Storage overview must count 5 physical volumes"
    );

    // Check total and used within 1 GB tolerance:
    let diff_total = (overview.total as i64 - gb(734.09) as i64).abs();
    assert!(
        diff_total < gb(1.0) as i64,
        "Total must be 734.09 GB, got {} B",
        overview.total
    );

    let diff_used = (overview.used as i64 - gb(413.85) as i64).abs();
    assert!(
        diff_used < gb(1.0) as i64,
        "Used must be 413.85 GB, got {} B",
        overview.used
    );

    let used_pct = (overview.used as f64 / overview.total as f64) * 100.0;
    assert!(
        (used_pct - 56.4).abs() < 0.2,
        "Used percentage must be 56.4%, got {:.1}%",
        used_pct
    );

    // data_checks::pool_members_excluded must pass for overview.total, and flag naive_total
    assert!(data_checks::pool_members_excluded(naive_total, overview.total).is_some());
    assert!(data_checks::pool_members_excluded(overview.total, overview.total).is_none());
}

#[test]
fn test_d9_sdb2_used_percentage_consistency() {
    // D9: /dev/sdb2 used % inconsistency:
    // Home: 95%, 119.06 GB used, 5.84 GB free (avail)
    // Volumes: 90%, 112.67 GB used, 5.83 GB free (due to f_bfree vs f_bavail)
    // Unify to: used = total - free_for_users (total - avail) = 119.06 GB (95%)
    let total_b = gb(124.90);
    let avail_b = gb(5.84);
    let free_b = gb(12.23); // f_bfree includes 6.39 GB reserved blocks

    let (calc_total, calc_used, calc_avail, calc_reserved) =
        disk_lens::ui::volumes::calc_volume_usage(total_b, free_b, avail_b);

    assert_eq!(calc_total, total_b);
    assert_eq!(calc_avail, avail_b);
    assert_eq!(calc_used, total_b - avail_b, "Used must be total - avail");
    assert_eq!(calc_used, gb(119.06));
    assert_eq!(
        calc_reserved,
        free_b - avail_b,
        "Reserved must be f_bfree - f_bavail"
    );

    let frac = calc_used as f32 / calc_total as f32;
    let pct = (frac * 100.0).round() as u32;
    assert_eq!(pct, 95, "Used percentage must be 95% (not 90%)");
}

#[test]
fn test_d4_reclaimable_single_source_of_truth() {
    // Cleanup scan measures:
    // App caches: 1.59 GB
    // Dev caches: 103.36 MB
    // System caches: 300.88 MB
    // Total reclaimable = 1.59 GB + 103.36 MB + 300.88 MB = 1.99424 GB ≈ 1.99 GB
    let app_caches = gb(1.59);
    let dev_caches = mb(103.36);
    let sys_caches = mb(300.88);
    let total_cleanup = app_caches + dev_caches + sys_caches; // ~1.994 GB

    // Compute breakdown using real cleanup cache amount and 0 duplicates:
    let breakdown = compute_reclaimable_breakdown(total_cleanup, 0);

    // Caches must reflect the cleanup scan (~1.99 GB), NOT hard-coded 2.90 GB or 0 B!
    let diff = (breakdown.caches as i64 - total_cleanup as i64).abs();
    assert!(
        diff < mb(10.0) as i64,
        "Home caches line must match Cleanup scan (1.99 GB), got {}",
        breakdown.caches
    );

    // Sidebar badge must also reflect the real model amount:
    let sidebar_badge = disk_lens::ui::sidebar::cleanup_badge_bytes_for(total_cleanup, 0);
    assert_eq!(
        sidebar_badge, total_cleanup,
        "Sidebar badge must reflect the real scan (1.99 GB), not 6.36 GB"
    );

    // Same metric check:
    assert!(data_checks::same_metric("reclaimable", breakdown.caches, total_cleanup).is_none());
    assert!(data_checks::same_metric("reclaimable", sidebar_badge, total_cleanup).is_none());
}
