//! The one selection rule of module services and the program folders (RF-7). Real files under the test tmp dir; the "system" is
//! the user of the test. Pattern: Test (real files, no mocks).
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use fs_kernel_trusted_path::{
    ModulePlaces, ModuleRefusal, PROGRAMS_DIR, PlaceRefusal, ProgramPlaces, ProgramRefusal,
    SystemPlaces, SystemRefusal, has_suffix, plain_name, system_programs_dir,
};

fn mode(p: &Path, m: u32) {
    fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
}

fn world() -> (tempfile::TempDir, PathBuf, u32) {
    let tmp = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = tmp.path().to_path_buf();
    mode(&root, 0o755);
    let uid = fs::metadata(&root).unwrap().uid();
    (tmp, root, uid)
}

fn module(root: &Path, place: &str) -> (PathBuf, PathBuf) {
    let dir = root.join(place).join("planning");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("service");
    fs::write(&file, "x").unwrap();
    for p in [&root.join(place), &dir, &file] {
        mode(p, 0o755);
    }
    (dir, file)
}

#[test]
fn a_refused_bundled_folder_is_told_and_the_system_one_is_chosen() {
    let (_tmp, root, uid) = world();
    let (bundled, bundled_file) = module(&root, "bundled");
    let (system, system_file) = module(&root, "sys");
    let places = ModulePlaces::new(
        Some(root.join("bundled")),
        Some(root.join("sys")),
        SystemPlaces::for_test_uid(vec![root.join("sys")], uid),
    );
    assert_eq!(places.choose("planning").file, Ok(bundled_file.clone()));
    // writable by another user: the folder of the modules, the module folder, the file
    for part in [&root.join("bundled"), &bundled, &bundled_file] {
        mode(part, 0o757);
        let got = places.choose("planning");
        assert_eq!(got.file, Ok(system_file.clone()), "{}", part.display());
        assert_eq!(got.refused, [(bundled.clone(), ModuleRefusal::Writable)]);
        assert_eq!(places.service("planning"), Ok(system_file.clone()));
        mode(part, 0o755);
    }
    // both refused: the refusal of the last one, both told
    mode(&bundled, 0o777);
    mode(&system, 0o777);
    let got = places.choose("planning");
    assert_eq!(got.file, Err(ModuleRefusal::NotSystem));
    assert_eq!(
        got.refused,
        [
            (bundled, ModuleRefusal::Writable),
            (system, ModuleRefusal::NotSystem)
        ]
    );
    assert_eq!(ModuleRefusal::Writable.to_string(), "writable");
}

#[test]
fn a_program_folder_is_a_plain_name_below_a_checked_place() {
    let (_tmp, root, uid) = world();
    let programs = root.join("programs");
    let mail = programs.join("mail");
    fs::create_dir_all(&mail).unwrap();
    mode(&programs, 0o755);
    mode(&mail, 0o755);
    let trust = SystemPlaces::for_test_uid(vec![root.clone()], uid);
    let places = ProgramPlaces::new(Some(programs.clone()), trust.clone());
    assert!(places.has("mail"));
    assert!(!places.has("none"));
    assert_eq!(places.dir("mail"), Ok(mail.clone()));
    for bad in ["", "..", "a/b", "../etc", "A", "x.y", "/abs"] {
        assert!(!plain_name(bad), "{bad}");
        assert!(!places.has(bad), "{bad}");
        assert_eq!(places.dir(bad), Err(ProgramRefusal::BadName), "{bad}");
    }
    assert_eq!(
        ProgramPlaces::new(None, trust.clone()).dir("mail"),
        Err(ProgramRefusal::NoProgramsFolder)
    );
    mode(&mail, 0o777);
    assert_eq!(
        places.dir("mail"),
        Err(ProgramRefusal::Place(SystemRefusal::Part(
            PlaceRefusal::Writable
        )))
    );
    mode(&mail, 0o755);
    symlink(&mail, programs.join("link")).unwrap();
    assert_eq!(
        places.dir("link"),
        Err(ProgramRefusal::Place(SystemRefusal::Part(
            PlaceRefusal::Symlink
        )))
    );
    assert_eq!(
        ProgramRefusal::NoProgramsFolder.to_string(),
        "no-programs-folder"
    );
    assert_eq!(ProgramRefusal::BadName.to_string(), "bad-name");
}

#[test]
fn the_real_programs_folder_is_the_one_of_the_rpms() {
    assert_eq!(PROGRAMS_DIR, "/usr/share/freesynergy/programs");
    assert_eq!(system_programs_dir(), Some(PathBuf::from(PROGRAMS_DIR)));
    assert!(has_suffix("service.EXE", ".exe"));
    assert!(!has_suffix("service", ".exe"));
    assert!(!has_suffix("service", ""));
}
