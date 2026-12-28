use disk_lens::models::FileCategory;
use disk_lens::ui::collector_bar::{CollectorItem, CollectorState};
use std::path::PathBuf;

#[test]
fn test_collector_add_remove_clear() {
    let mut collector = CollectorState::default();
    assert_eq!(collector.count(), 0);
    assert_eq!(collector.total_bytes(), 0);

    let item1 = CollectorItem {
        path: PathBuf::from("/home/user/Downloads/big_video.mp4"),
        name: "big_video.mp4".to_string(),
        size_bytes: 2_000_000_000,
        is_dir: false,
        category: FileCategory::Videos,
    };
    let item2 = CollectorItem {
        path: PathBuf::from("/home/user/Projects/target"),
        name: "target".to_string(),
        size_bytes: 1_500_000_000,
        is_dir: true,
        category: FileCategory::Code,
    };

    collector.add(item1.clone());
    assert_eq!(collector.count(), 1);
    assert!(collector.contains(&item1.path));
    assert_eq!(collector.total_bytes(), 2_000_000_000);

    // Adding duplicate does not double count
    collector.add(item1.clone());
    assert_eq!(collector.count(), 1);

    collector.add(item2.clone());
    assert_eq!(collector.count(), 2);
    assert_eq!(collector.total_bytes(), 3_500_000_000);

    collector.remove(&item1.path);
    assert_eq!(collector.count(), 1);
    assert!(!collector.contains(&item1.path));
    assert!(collector.contains(&item2.path));
    assert_eq!(collector.total_bytes(), 1_500_000_000);

    collector.clear();
    assert_eq!(collector.count(), 0);
    assert_eq!(collector.total_bytes(), 0);
}
