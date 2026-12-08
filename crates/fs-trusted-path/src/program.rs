//! Where the data package of a program is: `<programs>/<name>/`, checked (moved from fs-starter `system.rs` `program_dir`).
//! The twin of [`ModulePlaces`](crate::ModulePlaces); there is no bundled and no fallback place.
//!
//! Pattern: Specification (a check over the file system metadata; no state) + Value ([`ProgramRefusal`] names the border hit).

use std::fmt;
use std::path::PathBuf;

use crate::layout::{plain_name, system_programs_dir};
use crate::places::{SystemPlaces, SystemRefusal};

/// Why there is no data package folder for a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramRefusal {
    /// The name is not a plain folder name (`[a-z0-9_-]+`).
    BadName,
    /// This system has no programs folder.
    NoProgramsFolder,
    /// The folder fails the system check.
    Place(SystemRefusal),
}

impl fmt::Display for ProgramRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadName => f.write_str("bad-name"),
            Self::NoProgramsFolder => f.write_str("no-programs-folder"),
            Self::Place(why) => why.fmt(f),
        }
    }
}

/// The folder of the data packages and how a package folder is checked.
#[derive(Clone, Debug)]
pub struct ProgramPlaces {
    programs: Option<PathBuf>,
    trust: SystemPlaces,
}

impl ProgramPlaces {
    /// The real programs folder and the real system check.
    #[must_use]
    pub fn standard() -> Self {
        Self::new(system_programs_dir(), SystemPlaces::standard())
    }

    /// Another folder and check (tests; a program uses [`Self::standard`]).
    #[must_use]
    pub fn new(programs: Option<PathBuf>, trust: SystemPlaces) -> Self {
        Self { programs, trust }
    }

    /// Is there anything at `<programs>/<name>`? Presence only, nothing is trusted or read by this: [`Self::dir`] decides.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        plain_name(name)
            && self
                .programs
                .as_ref()
                .is_some_and(|p| p.join(name).symlink_metadata().is_ok())
    }

    /// `<programs>/<name>`, only for a plain name, and only if it passes [`SystemPlaces::check`].
    ///
    /// # Errors
    /// See [`ProgramRefusal`].
    pub fn dir(&self, name: &str) -> Result<PathBuf, ProgramRefusal> {
        if !plain_name(name) {
            return Err(ProgramRefusal::BadName);
        }
        let programs = self
            .programs
            .as_ref()
            .ok_or(ProgramRefusal::NoProgramsFolder)?;
        let dir = programs.join(name);
        match self.trust.check(&dir) {
            Ok(()) => Ok(dir),
            Err(why) => Err(ProgramRefusal::Place(why)),
        }
    }
}
