//! Pattern: Object Mother (`World` builds the places a case needs) – where the service may come from. A temporary folder stands in for the system: `modules/person/service`, `bin/` and the
//! folder `app/` of the calling program.

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use fs_kernel_trusted_path::{ModulePlaces, Owner, SystemPlaces, Trust};

use super::{Places, find};

const NAME: &str = "fs-person-service";

struct World {
    dir: tempfile::TempDir,
}

impl World {
    fn new() -> Self {
        let world = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        mode(world.dir.path(), 0o755);
        for sub in ["modules", "bin", "app"] {
            world.folder(sub);
        }
        world
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }

    fn folder(&self, rel: &str) -> PathBuf {
        let p = self.path(rel);
        fs::create_dir_all(&p).unwrap();
        mode(&p, 0o755);
        p
    }

    fn file(&self, rel: &str) -> PathBuf {
        let p = self.path(rel);
        self.folder(p.parent().unwrap().to_str().unwrap());
        fs::write(&p, b"x").unwrap();
        mode(&p, 0o755);
        p
    }

    fn trust(&self, root: &str) -> SystemPlaces {
        let uid = fs::metadata(self.dir.path()).unwrap().uid();
        SystemPlaces::for_test(
            vec![self.path(root)],
            Trust::for_test(vec![Owner::uid(uid)]),
        )
    }

    fn places(&self) -> Places {
        Places {
            modules: ModulePlaces::new(None, Some(self.path("modules")), self.trust("modules")),
            bin: Some((self.path("bin"), self.trust("bin"))),
        }
    }

    fn find(&self) -> Option<PathBuf> {
        find(&self.path("app/caller"), &self.places())
    }
}

fn mode(p: &Path, bits: u32) {
    fs::set_permissions(p, fs::Permissions::from_mode(bits)).unwrap();
}

/// The package installs `modules/person/service`: that is the program, also with another one next to the caller or in `bin`.
#[test]
fn the_packaged_module_folder_is_found_first() {
    let w = World::new();
    let service = w.file("modules/person/service");
    assert_eq!(w.find(), Some(service.clone()));
    w.file(&format!("app/{NAME}"));
    w.file(&format!("bin/{NAME}"));
    assert_eq!(w.find(), Some(service));
}

/// What others can write is refused, and nothing else is taken instead.
#[test]
fn a_writable_module_folder_or_file_is_refused() {
    for part in ["modules/person/service", "modules/person", "modules"] {
        let w = World::new();
        w.file("modules/person/service");
        w.file(&format!("app/{NAME}"));
        mode(&w.path(part), 0o777);
        assert_eq!(w.find(), None, "{part}");
    }
}

#[test]
fn a_link_in_the_module_folder_is_refused() {
    let w = World::new();
    let planted = w.file("home/evil");
    w.folder("modules/person");
    symlink(&planted, w.path("modules/person/service")).unwrap();
    w.file(&format!("app/{NAME}"));
    assert_eq!(w.find(), None);

    let w = World::new();
    w.file("home/person/service");
    symlink(w.path("home/person"), w.path("modules/person")).unwrap();
    assert_eq!(w.find(), None);
}

/// With the real system check a folder of a user never counts as the system's.
#[test]
fn a_folder_of_a_user_is_never_the_system() {
    let w = World::new();
    w.file("modules/person/service");
    let places = Places {
        modules: ModulePlaces::new(None, Some(w.path("modules")), SystemPlaces::standard()),
        bin: None,
    };
    assert_eq!(find(&w.path("app/caller"), &places), None);
}

/// `bin` is checked too and goes before the folder of the caller.
#[test]
fn bin_is_checked_and_goes_before_the_folder_of_the_caller() {
    let w = World::new();
    let installed = w.file(&format!("bin/{NAME}"));
    w.file(&format!("app/{NAME}"));
    assert_eq!(w.find(), Some(installed.clone()));
    mode(&installed, 0o777);
    assert_eq!(w.find(), None);
}

/// Next to the caller (a build tree, a folder of one's own) only counts if the system has none, and never through a link.
#[test]
fn next_to_the_caller_is_the_last_place_and_no_link() {
    let w = World::new();
    let next = w.path(&format!("app/{NAME}"));
    assert_eq!(
        w.find(),
        Some(next.clone()),
        "nothing anywhere: the start fails there"
    );
    let planted = w.file("home/evil");
    symlink(&planted, &next).unwrap();
    assert_eq!(w.find(), None);
    fs::remove_file(&next).unwrap();
    w.file(&format!("app/{NAME}"));
    assert_eq!(w.find(), Some(next));
}

#[test]
fn a_relative_caller_gives_nothing() {
    let w = World::new();
    w.file("modules/person/service");
    assert_eq!(find(Path::new("app/caller"), &w.places()), None);
}
