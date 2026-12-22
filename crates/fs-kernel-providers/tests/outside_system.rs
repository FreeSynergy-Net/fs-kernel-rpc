//! The one row that needs no Unix mode, so it runs on every system: a folder outside the system places gives no kind.
//! Pattern: Test (real files, the real system places).

use std::fs;

use fs_kernel_providers::{InstalledProviders, Providers, Refused, Stderr, Why};
use fs_kernel_trusted_path::{FileRefusal, SystemPlaces};
use fs_kernel_types::SystemMonotonic;

#[test]
fn a_types_bin_outside_the_system_places_is_refused() {
    let tmp = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let modules = tmp.path().join("modules");
    let catalog = modules.join("person").join("catalog");
    fs::create_dir_all(&catalog).unwrap();
    fs::write(catalog.join("types.bin"), "never decoded").unwrap();
    let providers = InstalledProviders::new(
        Some(modules),
        SystemPlaces::standard(),
        Box::new(SystemMonotonic::start()),
        Box::new(Stderr),
    );
    assert_eq!(providers.provider("Person"), None);
    assert_eq!(
        providers.table().refused(),
        [Refused::Folder {
            module: "person".to_owned(),
            why: Why::File(FileRefusal::NotSystem)
        }]
    );
}
