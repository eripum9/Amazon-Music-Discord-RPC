// MIT License - Copyright (c) 2026 eripum9
use super::*;

#[test]
fn install_remove_and_preserve_changes() {
    let root = TempDir::new(&std::env::temp_dir()).unwrap();
    let path = root.0.join(NAME);
    let exe = std::env::current_exe().unwrap();
    set_at(&path, &exe, true).unwrap();
    let original = fs::read(&path).unwrap();
    set_at(&path, &exe, true).unwrap();
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::write(&path, b"modified").unwrap();
    assert!(set_at(&path, &exe, false).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"modified");
    fs::write(&path, original).unwrap();
    set_at(&path, &exe, false).unwrap();
    set_at(&path, &exe, false).unwrap();
}

#[test]
fn unrelated_file_is_not_overwritten() {
    let root = TempDir::new(&std::env::temp_dir()).unwrap();
    let path = root.0.join(NAME);
    fs::write(&path, b"unrelated").unwrap();
    assert!(set_at(&path, &std::env::current_exe().unwrap(), true).is_err());
    assert_eq!(fs::read(path).unwrap(), b"unrelated");
}
