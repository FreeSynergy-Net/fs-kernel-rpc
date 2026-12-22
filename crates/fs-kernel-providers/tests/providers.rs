//! The rules of the table with real files; the "system" is the user of the test, the clock is set by hand.
//! Pattern: Test (real files, a manual clock, no sleep).
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fs_kernel_providers::{InstalledProviders, Journal, Providers, REREAD_AFTER, Refused, Why};
use fs_kernel_trusted_path::{FileRefusal, SystemPlaces};
use fs_kernel_types::Monotonic;
use fs_kernel_types::describe::{TypeDescription, TypeRegistry};
use fs_kernel_types::types_capnp::type_catalog::describe_results;

#[derive(Clone)]
struct Hand(Arc<Mutex<Duration>>);

impl Hand {
    fn forward(&self, by: Duration) {
        *self.0.lock().unwrap() += by;
    }
}

impl Monotonic for Hand {
    fn elapsed(&self) -> Duration {
        *self.0.lock().unwrap()
    }
}

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<String>>>);

impl Journal for Lines {
    fn note(&self, line: &str) {
        self.0.lock().unwrap().push(line.to_owned());
    }
}

fn mode(p: &Path, m: u32) {
    fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
}

fn catalog(kinds: &[&str]) -> Vec<u8> {
    let mut registry = TypeRegistry::new();
    for kind in kinds {
        // the program field says something else on purpose: the table ignores it
        let description = TypeDescription::new(kind, "fs-somebody", "none", "type.label");
        registry.add(description).unwrap();
    }
    let mut message = capnp::message::Builder::new_default();
    let results = message.init_root::<describe_results::Builder<'_>>();
    registry.write(results.init_types(u32::try_from(kinds.len()).unwrap()));
    capnp::serialize::write_message_to_words(&message)
}

struct World {
    tmp: tempfile::TempDir,
    clock: Hand,
    lines: Lines,
}

impl World {
    fn new() -> Self {
        let tmp = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        mode(tmp.path(), 0o755);
        fs::create_dir(tmp.path().join("modules")).unwrap();
        mode(&tmp.path().join("modules"), 0o755);
        Self {
            tmp,
            clock: Hand(Arc::new(Mutex::new(Duration::ZERO))),
            lines: Lines::default(),
        }
    }

    /// `modules/<name>/catalog/<file>`, closed.
    fn file(&self, name: &str, file: &str, bytes: &[u8]) -> PathBuf {
        let folder = self.tmp.path().join("modules").join(name);
        let path = folder.join("catalog").join(file);
        fs::create_dir_all(folder.join("catalog")).unwrap();
        fs::write(&path, bytes).unwrap();
        for p in [&folder, &folder.join("catalog")] {
            mode(p, 0o755);
        }
        mode(&path, 0o644);
        path
    }

    fn types(&self, name: &str, kinds: &[&str]) -> PathBuf {
        self.file(name, "types.bin", &catalog(kinds))
    }

    fn places(&self) -> SystemPlaces {
        let uid = fs::metadata(self.tmp.path()).unwrap().uid();
        SystemPlaces::for_test_uid(vec![self.tmp.path().to_path_buf()], uid)
    }

    fn open_with(&self, places: SystemPlaces) -> InstalledProviders {
        InstalledProviders::new(
            Some(self.tmp.path().join("modules")),
            places,
            Box::new(self.clock.clone()),
            Box::new(self.lines.clone()),
        )
    }

    fn open(&self) -> InstalledProviders {
        self.open_with(self.places())
    }
}

#[test]
fn the_folder_name_is_the_provider() {
    let w = World::new();
    w.types("person", &["Person"]);
    let providers = w.open();
    assert_eq!(providers.provider("Person"), Some("person".to_owned()));
    assert_eq!(providers.provider("Event"), None);
    assert_eq!(
        providers.table().iter().collect::<Vec<_>>(),
        [("Person", "person")]
    );
}

#[test]
fn types_bin_passes_the_same_check_as_commands_json() {
    type Break = fn(&Path);
    let breaks: [(Break, FileRefusal); 5] = [
        (|f| mode(f, 0o666), FileRefusal::NotSystem),
        (|f| mode(f.parent().unwrap(), 0o777), FileRefusal::NotSystem),
        (
            |f| mode(f.parent().unwrap().parent().unwrap(), 0o775),
            FileRefusal::NotSystem,
        ),
        (
            |f| {
                let aside = f.with_extension("aside");
                fs::rename(f, &aside).unwrap();
                symlink(&aside, f).unwrap();
            },
            FileRefusal::Symlink,
        ),
        (
            |f| fs::write(f, vec![0u8; 256 * 1024 + 1]).unwrap(),
            FileRefusal::TooLarge,
        ),
    ];
    for (spoil, why) in breaks {
        let w = World::new();
        let types = w.types("person", &["Person"]);
        let commands = w.file("person", "commands.json", b"{}");
        let folder = w.tmp.path().join("modules").join("person");
        for file in [&types, &commands] {
            let before = w.places().read(&folder, file, 256 * 1024);
            assert!(before.unwrap().is_some());
        }
        // a folder is spoiled twice then; the result is the same
        for file in [&types, &commands] {
            spoil(file);
        }
        assert_eq!(w.places().read(&folder, &commands, 256 * 1024), Err(why));
        let providers = w.open();
        assert_eq!(providers.provider("Person"), None, "{why}");
        assert_eq!(
            providers.table().refused(),
            [Refused::Folder {
                module: "person".to_owned(),
                why: Why::File(why)
            }]
        );
    }
}

#[test]
fn a_folder_that_is_not_the_systems_is_no_source() {
    let w = World::new();
    w.types("person", &["Person"]);
    // the real places: a folder next to a program, or in a home, is outside them
    assert_eq!(
        w.open_with(SystemPlaces::standard()).provider("Person"),
        None
    );
}

#[test]
fn two_folders_naming_one_kind_leave_it_in_no_table_and_say_why() {
    let w = World::new();
    w.types("person", &["Person"]);
    w.types("other", &["Event", "Person"]);
    w.types("third", &["Person"]);
    let providers = w.open();
    assert_eq!(providers.provider("Person"), None);
    assert_eq!(providers.provider("Event"), Some("other".to_owned()));
    let modules = ["other", "person", "third"].map(str::to_owned).to_vec();
    assert_eq!(
        providers.table().refused(),
        [Refused::Kind {
            kind: "Person".to_owned(),
            modules
        }]
    );
    assert_eq!(
        *w.lines.0.lock().unwrap(),
        [r#"kind "Person" has no provider: named by ["other", "person", "third"]"#]
    );
}

#[test]
fn a_module_without_types_bin_provides_no_kind() {
    let w = World::new();
    w.file("vault", "commands.json", b"{}");
    fs::write(w.tmp.path().join("modules").join("stray"), "x").unwrap();
    let providers = w.open();
    assert_eq!(providers.table().iter().count(), 0);
    assert_eq!(providers.table().refused(), []);
}

#[test]
fn a_damaged_catalog_and_a_bad_folder_name_give_nothing() {
    let w = World::new();
    w.file("person", "types.bin", b"no message");
    w.types("Bad.Name", &["Event"]);
    let providers = w.open();
    assert_eq!(providers.provider("Event"), None);
    let table = providers.table();
    assert!(matches!(
        table.refused(),
        [
            Refused::Folder {
                why: Why::BadName,
                ..
            },
            Refused::Folder {
                why: Why::Damaged(_),
                ..
            }
        ]
    ));
}

#[test]
fn a_miss_reads_again_at_most_every_ten_seconds() {
    let w = World::new();
    // one refused folder: every reading writes one line, so the lines count the readings
    w.file("broken", "types.bin", b"x");
    let providers = w.open();
    let readings = || w.lines.0.lock().unwrap().len();
    assert_eq!(readings(), 1);
    w.types("person", &["Person"]);
    w.clock
        .forward(REREAD_AFTER.saturating_sub(Duration::from_millis(1)));
    assert_eq!(providers.provider("Person"), None);
    assert_eq!(readings(), 1);
    w.clock.forward(Duration::from_millis(1));
    assert_eq!(providers.provider("Person"), Some("person".to_owned()));
    assert_eq!(readings(), 2);
    // a hit never reads; a miss right after a reading does not either
    w.types("event", &["Event"]);
    assert_eq!(providers.provider("Person"), Some("person".to_owned()));
    assert_eq!(providers.provider("Event"), None);
    assert_eq!(readings(), 2);
    w.clock.forward(REREAD_AFTER);
    assert_eq!(providers.provider("Person"), Some("person".to_owned()));
    assert_eq!(readings(), 2);
    assert_eq!(providers.provider("Event"), Some("event".to_owned()));
    assert_eq!(readings(), 3);
}
