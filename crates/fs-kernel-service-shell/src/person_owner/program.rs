//! Where the program file of the service is looked for.
//!
//! Pattern: Specification – a fixed rule that says where the server may come from, in this order: the module folder of the system
//! (`modules/person/service`, checked by `fs-kernel-trusted-path`), `/usr/bin` (Unix, same check), next to the running program. Never
//! `PATH`, a relative path or an environment variable: a planted file must not become the server. The first place that has a
//! file decides; a refused one is never skipped.

use std::path::{Path, PathBuf};

use fs_kernel_trusted_path::{
    ModulePlaces, ModuleRefusal, SystemPlaces, program_file, system_modules_dir,
};

use super::PROGRAM;

/// The file stem of the service where it is not in its module folder.
const NAME: &str = "fs-person-service";

/// The places of the system that are asked, and how they are checked (the tests put folders of their own here).
struct Places {
    modules: ModulePlaces,
    bin: Option<(PathBuf, SystemPlaces)>,
}

impl Places {
    fn standard() -> Self {
        Self {
            modules: ModulePlaces::new(None, system_modules_dir(), SystemPlaces::standard()),
            bin: (!cfg!(windows)).then(|| (PathBuf::from("/usr/bin"), SystemPlaces::standard())),
        }
    }
}

/// The program file of the service for the program `running` (an absolute path): the module folder of the system, else
/// `/usr/bin`, else the file next to `running` (a build tree; not checked by the system, so it comes last and is never a link).
/// If there is none anywhere, the place next to `running`, so that the start fails visibly (`Unreachable`). `None` if `running`
/// is not an absolute path with a folder, or if the place that has the file is refused.
///
/// Trust: place 3 has the trust of the caller's folder, no more.
#[must_use]
pub fn service_program(running: &Path) -> Option<PathBuf> {
    find(running, &Places::standard())
}

fn find(running: &Path, places: &Places) -> Option<PathBuf> {
    if !running.is_absolute() {
        return None;
    }
    let next = program_file(running.parent()?, NAME);
    // No bundled folder in `places.modules`: only the system's module folder is asked.
    match places.modules.service(PROGRAM) {
        Ok(file) => return Some(file),
        Err(ModuleRefusal::NoService) => {}
        Err(_) => return None,
    }
    if let Some((dir, system)) = &places.bin {
        let installed = program_file(dir, NAME);
        if let Ok(m) = std::fs::symlink_metadata(&installed) {
            return (m.is_file() && system.check(&installed).is_ok()).then_some(installed);
        }
    }
    match std::fs::symlink_metadata(&next) {
        Ok(m) if !m.is_file() => None,
        _ => Some(next),
    }
}

#[cfg(all(test, unix))]
mod tests;
