//! The checked read: no link, a size border, a system place, the very file. The "system" is the user of the test.
//! Pattern: Test (real files, no mocks).
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use fs_kernel_trusted_path::{FileRefusal, SystemPlaces, open_plain, plain_file, read_bounded};

fn mode(p: &Path, m: u32) {
    fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
}

/// `<tmp>/mod/catalog/data` with the content `abcd`, closed.
fn world() -> (tempfile::TempDir, PathBuf, PathBuf, SystemPlaces) {
    let tmp = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let folder = tmp.path().join("mod");
    let file = folder.join("catalog").join("data");
    fs::create_dir_all(folder.join("catalog")).unwrap();
    fs::write(&file, "abcd").unwrap();
    for p in [tmp.path(), &folder, &folder.join("catalog")] {
        mode(p, 0o755);
    }
    mode(&file, 0o644);
    let uid = fs::metadata(&file).unwrap().uid();
    let places = SystemPlaces::for_test_uid(vec![tmp.path().to_path_buf()], uid);
    (tmp, folder, file, places)
}

#[test]
fn a_closed_file_is_read_and_a_missing_one_is_none() {
    let (_tmp, folder, file, places) = world();
    assert_eq!(places.read(&folder, &file, 4), Ok(Some(b"abcd".to_vec())));
    assert_eq!(
        places.read(&folder, &folder.join("catalog/no"), 4),
        Ok(None)
    );
    assert_eq!(places.read(&file, &file, 4), Ok(None));
}

#[test]
fn an_open_file_one_byte_over_the_border_is_too_large() {
    // the file that grew after `plain_file` looked at it: only the read itself can stop it
    let (_tmp, _folder, file, _places) = world();
    let open = open_plain(&file).unwrap();
    assert_eq!(read_bounded(&open, 3), Err(FileRefusal::TooLarge));
}

#[test]
fn every_border_refuses() {
    let (tmp, folder, file, places) = world();
    assert_eq!(places.read(&folder, &file, 3), Err(FileRefusal::TooLarge));
    assert_eq!(
        places.read(&folder, &tmp.path().join("other"), 4),
        Err(FileRefusal::ReadFailed)
    );
    mode(&file, 0o666);
    assert_eq!(places.read(&folder, &file, 4), Err(FileRefusal::NotSystem));
    mode(&file, 0o644);
    mode(&folder, 0o777);
    assert_eq!(places.read(&folder, &file, 4), Err(FileRefusal::NotSystem));
    mode(&folder, 0o755);
    // outside the places
    assert_eq!(
        SystemPlaces::standard().read(&folder, &file, 4),
        Err(FileRefusal::NotSystem)
    );
}

#[test]
fn a_link_is_refused_at_every_part_and_never_opened() {
    for part in ["", "catalog", "catalog/data"] {
        let (tmp, folder, file, places) = world();
        let target = if part.is_empty() {
            folder.clone()
        } else {
            folder.join(part)
        };
        let moved = tmp.path().join("moved");
        fs::rename(&target, &moved).unwrap();
        symlink(&moved, &target).unwrap();
        assert_eq!(
            places.read(&folder, &file, 4),
            Err(FileRefusal::Symlink),
            "{part}"
        );
        assert_eq!(
            plain_file(&folder, &file, 4),
            Err(FileRefusal::Symlink),
            "{part}"
        );
    }
    let (tmp, _folder, file, _places) = world();
    let link = tmp.path().join("link");
    symlink(&file, &link).unwrap();
    assert!(open_plain(&link).is_err(), "O_NOFOLLOW");
}

#[test]
fn a_file_swapped_after_the_open_is_not_the_checked_one() {
    let (tmp, _folder, file, places) = world();
    let handle = open_plain(&file).unwrap();
    assert!(places.holds(&file, &handle));
    fs::rename(&file, tmp.path().join("old")).unwrap();
    fs::write(&file, "abcd").unwrap();
    mode(&file, 0o644);
    assert!(!places.holds(&file, &handle));
}
