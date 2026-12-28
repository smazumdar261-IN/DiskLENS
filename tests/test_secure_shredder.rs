use disk_lens::actions::{FileActions, FileSystem, MockFileSystem};
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;

fn make_test_temp_dir(suffix: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "disklens_shred_test_{}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        suffix
    ));
    fs::create_dir_all(&p).expect("create test temp dir");
    p
}

#[test]
fn test_secure_shred_single_file() {
    let dir = make_test_temp_dir("single");
    let file_path = dir.join("secret.txt");
    {
        let mut f = File::create(&file_path).expect("create");
        f.write_all(b"CONFIDENTIAL DATA THAT MUST BE SHREDDED 1234567890").expect("write");
        f.sync_all().expect("sync");
    }
    assert!(file_path.exists());

    let res = FileActions::secure_shred(&file_path, 3);
    assert!(res.is_ok(), "shred should succeed: {:?}", res);
    assert!(!file_path.exists(), "file should no longer exist after shredding");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_secure_shred_directory_recursive() {
    let dir = make_test_temp_dir("dir");
    let target_dir = dir.join("secrets_folder");
    fs::create_dir_all(target_dir.join("sub")).expect("create_dir");
    
    let f1 = target_dir.join("file1.dat");
    let f2 = target_dir.join("sub").join("file2.dat");
    fs::write(&f1, vec![0xAA; 4096]).expect("write f1");
    fs::write(&f2, vec![0xBB; 8192]).expect("write f2");

    assert!(f1.exists());
    assert!(f2.exists());

    let res = FileActions::secure_shred(&target_dir, 3);
    assert!(res.is_ok(), "recursive shred should succeed: {:?}", res);
    assert!(!target_dir.exists(), "directory should be completely removed");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_mock_filesystem_secure_shred() {
    let mock = MockFileSystem::new();
    let p = PathBuf::from("/test/mock_file.bin");
    assert!(mock.secure_shred(&p, 3).is_ok());
    assert_eq!(mock.shredded_paths.lock().unwrap().as_slice(), &[p]);
}
