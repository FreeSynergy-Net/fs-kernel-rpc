//! `SystemPlaces::checkout`: a user's own checkout counts as a place for a read-only tool; nobody else's folder does. Real files under
//! the test tmp dir. Pattern: Test (real files, no mocks).
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use fs_kernel_trusted_path::{SystemPlaces, SystemRefusal};

fn mode(p: &Path, m: u32) {
    fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
}

/// A checkout folder with one file below it, both private to the user of the test.
fn checkout() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let tmp = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = tmp.path().join("fs-module-x");
    let file = root.join("catalog").join("commands.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "{}").unwrap();
    for p in [&root, file.parent().unwrap(), &file] {
        mode(p, 0o755);
    }
    (tmp, root, file)
}

#[test]
fn a_file_of_the_own_checkout_counts() {
    let (_tmp, root, file) = checkout();
    let places = SystemPlaces::checkout(root.clone());
    assert_eq!(places.check(&root), Ok(()));
    assert_eq!(places.check(&file), Ok(()));
}

#[test]
fn a_part_writable_by_others_is_refused() {
    let (_tmp, root, file) = checkout();
    let places = SystemPlaces::checkout(root.clone());
    for part in [&root, file.parent().unwrap(), &file] {
        for bad in [0o775, 0o757] {
            mode(part, bad);
            assert!(places.check(&file).is_err(), "{} {bad:o}", part.display());
            mode(part, 0o755);
        }
    }
    assert_eq!(places.check(&file), Ok(()));
}

#[test]
fn a_link_on_the_way_is_refused() {
    let (_tmp, root, _file) = checkout();
    let outside = root.parent().unwrap().join("elsewhere");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("commands.json"), "{}").unwrap();
    symlink(&outside, root.join("linked")).unwrap();
    let places = SystemPlaces::checkout(root.clone());
    assert!(
        places
            .check(&root.join("linked").join("commands.json"))
            .is_err()
    );
    symlink(
        outside.join("commands.json"),
        root.join("catalog").join("link.json"),
    )
    .unwrap();
    assert!(
        places
            .check(&root.join("catalog").join("link.json"))
            .is_err()
    );
}

#[test]
fn a_path_outside_the_root_is_outside() {
    let (_tmp, root, _file) = checkout();
    let places = SystemPlaces::checkout(root.clone());
    let other = root.parent().unwrap().join("other");
    fs::create_dir_all(&other).unwrap();
    assert_eq!(places.check(&other), Err(SystemRefusal::OutsideSystem));
    assert_eq!(
        places.check(Path::new("relative/catalog")),
        Err(SystemRefusal::NotAbsolute)
    );
}

/// A foreign owner cannot be made without root (no chown), so the owner row stays with the uid rows of `unix.rs`; here the part that
/// can be proven: a world-writable folder is refused whoever owns it.
#[test]
fn a_world_writable_folder_is_refused_whoever_owns_it() {
    let places = SystemPlaces::checkout(PathBuf::from("/var/tmp"));
    assert!(places.check(Path::new("/var/tmp")).is_err());
}
