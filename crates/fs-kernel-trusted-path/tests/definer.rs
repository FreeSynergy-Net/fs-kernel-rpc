//! `DEFINER_OF_ME`: the closed set of one (the module `person`) and where its program file may come from (the system folder only).
//! Wegwerf-Ordner under the test tmp dir; the owner of a test folder is the user of the test, so the circle of trust is this user.
//! Pattern: Test (real files, no mocks).
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use fs_kernel_trusted_path::{DEFINER_OF_ME, ModuleRefusal, Owner, SystemPlaces, Trust};

fn mode(p: &Path, m: u32) {
    fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
}

struct World {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    uid: u32,
}

impl World {
    fn new() -> Self {
        let tmp = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let root = tmp.path().to_path_buf();
        mode(&root, 0o755);
        let uid = fs::metadata(&root).unwrap().uid();
        Self {
            _tmp: tmp,
            root,
            uid,
        }
    }

    /// `<root>/sys/<name>/service` as a plain closed file.
    fn module(&self, name: &str) -> PathBuf {
        let dir = self.root.join("sys").join(name);
        fs::create_dir_all(&dir).unwrap();
        for d in [self.root.join("sys"), dir.clone()] {
            mode(&d, 0o755);
        }
        let file = dir.join("service");
        fs::write(&file, "x").unwrap();
        mode(&file, 0o755);
        file
    }

    fn found(&self) -> Result<PathBuf, ModuleRefusal> {
        let trust = Trust::for_test(vec![Owner::uid(self.uid)]);
        let system = self.root.join("sys");
        DEFINER_OF_ME.service_in(
            Some(system.clone()),
            SystemPlaces::for_test(vec![system], trust),
        )
    }
}

#[test]
fn the_definer_is_the_module_person_and_no_other_name() {
    assert_eq!(DEFINER_OF_ME.name(), "person");
    assert!(DEFINER_OF_ME.is("person"));
    for other in ["planning", "Person", "person ", "persons", "", "../person"] {
        assert!(!DEFINER_OF_ME.is(other), "{other:?}");
    }
}

#[test]
fn the_program_file_is_the_one_of_the_system_folder() {
    let w = World::new();
    let file = w.module("person");
    w.module("planning");
    assert_eq!(w.found(), Ok(file));
}

#[test]
fn without_a_person_in_the_system_folder_there_is_no_service() {
    let w = World::new();
    w.module("planning");
    assert_eq!(w.found(), Err(ModuleRefusal::NoService));
    // a folder of this name next to the system folder (a bundled one) is never asked
    let bundled = w.root.join("bundled").join("person");
    fs::create_dir_all(&bundled).unwrap();
    fs::write(bundled.join("service"), "x").unwrap();
    assert_eq!(w.found(), Err(ModuleRefusal::NoService));
    assert_eq!(
        DEFINER_OF_ME.service_in(None, SystemPlaces::standard()),
        Err(ModuleRefusal::NoService)
    );
}

#[test]
fn a_link_or_a_file_others_can_write_is_refused() {
    let w = World::new();
    let file = w.module("person");
    mode(&file, 0o777);
    assert_eq!(w.found(), Err(ModuleRefusal::NotSystem));
    mode(&file, 0o755);
    let other = w.root.join("sys").join("person").join("other");
    fs::rename(&file, &other).unwrap();
    symlink(&other, &file).unwrap();
    assert_eq!(w.found(), Err(ModuleRefusal::Symlink));
}
