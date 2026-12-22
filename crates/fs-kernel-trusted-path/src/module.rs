//! The ONE place that says where the program file of a module is (INST-2a): `<modules>/<name>/service[.exe]`. The host (fs-starter) and
//! every client that starts a module service call [`module_service`]; nobody makes this path on their own.
//!
//! Rules (taken over from fs-starter `sources/known.rs` `Known::service_with`, same words):
//! - the file is `<folder>/service` (Windows `service.exe`), never found through `PATH` or a word of a description;
//! - the folder and the file are no link, the file is a regular file; where program files have an ending, a bare `service` next to
//!   `service.exe` is a second candidate the system could start instead: refused (`ambiguous-service`);
//! - a module of the SYSTEM folder (package manager, installer) also has to pass [`SystemPlaces::check`] for the file (owner, not
//!   writable by others, no link on the way, Windows: local disk);
//! - a module of the BUNDLED folder (`modules/` next to the running program) is not held to the system owner, but the folder
//!   `modules`, the module folder and the file must be the system's or this user's, writable by nobody else (`writable`);
//! - ONE selection rule (RF-7): the bundled folder is tried first, the system folder second; a candidate counts only if it passes its
//!   check. A refused candidate is never started; it is told ([`Choice::refused`], stderr) and the next place is tried.
//!
//! Pattern: Specification (a check over the file system metadata; no state) + Value ([`ModuleRefusal`] names the border hit).

use std::fmt;
use std::path::{Path, PathBuf};

use crate::layout::{
    EXE_SUFFIX, SERVICE_STEM, bundled_modules_dir, is_ambiguous, plain_name, program_file_with,
    system_modules_dir,
};
use crate::places::SystemPlaces;
use crate::{Level, PlaceRefusal, Trust};

/// Why there is no program file to start for a module (one border each; the cause word is the text of [`Display`](fmt::Display)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ModuleRefusal {
    /// The name is not a plain folder name (`[a-z0-9_-]+`).
    BadName,
    /// No place has a folder or a file for this module.
    NoService,
    /// The folder or the file is a link.
    Symlink,
    /// The file is not a regular file.
    NotAFile,
    /// Where program files have an ending, a bare `service` stands next to `service.exe`.
    AmbiguousService,
    /// A bundled module that another user owns or can write.
    Writable,
    /// A module of the system folder fails the system check (owner, rights, link on the way, disk).
    NotSystem,
}

impl fmt::Display for ModuleRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BadName => "bad-name",
            Self::NoService => "no-service",
            Self::Symlink => "symlink",
            Self::NotAFile => "not-a-file",
            Self::AmbiguousService => "ambiguous-service",
            Self::Writable => "writable",
            Self::NotSystem => "not-system",
        })
    }
}

/// What [`ModulePlaces::choose`] found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The program file of the first candidate that passed; else the refusal of the last candidate, or `no-service` without one.
    pub file: Result<PathBuf, ModuleRefusal>,
    /// Every candidate folder that was refused, in the order it was tried.
    pub refused: Vec<(PathBuf, ModuleRefusal)>,
}

/// The places where a module folder may be, and how its file is checked.
#[derive(Clone, Debug)]
pub struct ModulePlaces {
    bundled: Option<PathBuf>,
    system: Option<PathBuf>,
    trust: SystemPlaces,
    suffix: String,
}

impl ModulePlaces {
    /// The real places: `modules/` next to the running program and the system folder of the modules, the real system check.
    #[must_use]
    pub fn standard() -> Self {
        let system = system_modules_dir();
        let bundled = bundled_modules_dir().filter(|b| {
            // Windows: `modules\` next to the starter is the system folder after the install: it counts once, as the system's.
            !system.as_deref().is_some_and(|s| same_folder(b, s))
        });
        Self::new(bundled, system, SystemPlaces::standard())
    }

    /// Other folders and another check (tests; a program uses [`Self::standard`]).
    #[must_use]
    pub fn new(bundled: Option<PathBuf>, system: Option<PathBuf>, trust: SystemPlaces) -> Self {
        Self {
            bundled,
            system,
            trust,
            suffix: EXE_SUFFIX.to_owned(),
        }
    }

    /// The same with another ending of program files (tests run the Windows form under Linux, too).
    #[doc(hidden)]
    #[must_use]
    pub fn with_suffix(mut self, suffix: &str) -> Self {
        suffix.clone_into(&mut self.suffix);
        self
    }

    /// The program file of the module `name`, checked: the file that is returned is the file to start. A refused candidate is
    /// written to stderr.
    ///
    /// # Errors
    /// See [`Choice::file`].
    pub fn service(&self, name: &str) -> Result<PathBuf, ModuleRefusal> {
        let choice = self.choose(name);
        for (folder, why) in &choice.refused {
            eprintln!(
                "fs-kernel-trusted-path: module folder {} refused ({why})",
                folder.display()
            );
        }
        choice.file
    }

    /// [`Self::service`] with the refused candidates in the answer.
    #[must_use]
    pub fn choose(&self, name: &str) -> Choice {
        let mut refused = Vec::new();
        if !plain_name(name) {
            return Choice {
                file: Err(ModuleRefusal::BadName),
                refused,
            };
        }
        let places = [(&self.bundled, false), (&self.system, true)];
        for (dir, packaged) in places {
            let Some(dir) = dir else { continue };
            let folder = dir.join(name);
            if std::fs::symlink_metadata(&folder).is_err() {
                continue;
            }
            match self.check_folder(&folder, packaged) {
                Ok(file) => {
                    return Choice {
                        file: Ok(file),
                        refused,
                    };
                }
                Err(why) => refused.push((folder, why)),
            }
        }
        let last = refused.last().map(|(_, why)| *why);
        Choice {
            file: Err(last.unwrap_or(ModuleRefusal::NoService)),
            refused,
        }
    }

    /// The check of ONE candidate: the program file of the module folder `folder`; `packaged` = it lies in the system folder.
    ///
    /// # Errors
    /// The first border that is hit, see [`ModuleRefusal`].
    pub fn check_folder(&self, folder: &Path, packaged: bool) -> Result<PathBuf, ModuleRefusal> {
        if is_ambiguous(folder, SERVICE_STEM, &self.suffix) {
            return Err(ModuleRefusal::AmbiguousService);
        }
        let file = program_file_with(folder, SERVICE_STEM, &self.suffix);
        for p in [folder, file.as_path()] {
            let m = std::fs::symlink_metadata(p).map_err(|_| ModuleRefusal::NoService)?;
            if m.file_type().is_symlink() {
                return Err(ModuleRefusal::Symlink);
            }
        }
        if !std::fs::symlink_metadata(&file).is_ok_and(|m| m.is_file()) {
            return Err(ModuleRefusal::NotAFile);
        }
        if packaged {
            self.trust
                .check(&file)
                .map_err(|_| ModuleRefusal::NotSystem)?;
        } else {
            only_mine(folder, &file)?;
        }
        Ok(file)
    }
}

/// The program file of the module `name` (`<modules>/<name>/service[.exe]`) in the real places, checked. The one call for host and clients.
///
/// # Errors
/// The first border that is hit, see [`ModuleRefusal`].
pub fn module_service(name: &str) -> Result<PathBuf, ModuleRefusal> {
    ModulePlaces::standard().service(name)
}

/// The bundled form of the check: the folder of the modules, the module folder and the file, owned by the system or this user
/// and writable by nobody else.
fn only_mine(folder: &Path, file: &Path) -> Result<(), ModuleRefusal> {
    let own = Trust::own();
    for part in folder.parent().into_iter().chain([folder, file]) {
        own.system_owned(part, Level::Anchor)
            .map_err(|why| match why {
                PlaceRefusal::Symlink => ModuleRefusal::Symlink,
                _ => ModuleRefusal::Writable,
            })?;
    }
    Ok(())
}

/// The same folder by identity (device and inode, Windows: volume and file index), after links. Equal path text counts too: it only
/// makes more folders "the system's", which are held to the stronger check.
fn same_folder(a: &Path, b: &Path) -> bool {
    a == b || same_file::is_same_file(a, b).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::same_folder;

    #[test]
    fn the_same_folder_is_told_by_identity() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = (tmp.path().join("a"), tmp.path().join("b"));
        std::fs::create_dir(&a).unwrap();
        std::fs::create_dir(&b).unwrap();
        assert!(same_folder(&a, &a.join(".")));
        assert!(same_folder(&a, &tmp.path().join("b").join("..").join("a")));
        assert!(!same_folder(&a, &b));
        assert!(!same_folder(&a, &tmp.path().join("missing")));
    }
}
