//! The repository over the installed module folders. Pattern: Repository – read only, read at start, one limited re-read on a miss.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use fs_kernel_trusted_path::{SystemPlaces, system_modules_dir};
use fs_kernel_types::{Monotonic, SystemMonotonic};

use crate::ports::{Journal, Stderr};
use crate::scan::scan;
use crate::table::{ProviderTable, Providers};

/// A miss reads the folders again only when the last reading is at least this old: a module installed later is found without a
/// restart, and a miss cannot make the service read folders in a loop.
pub const REREAD_AFTER: Duration = Duration::from_secs(10);

struct Reading {
    table: ProviderTable,
    at: Duration,
}

/// The providers of the installed modules of this system.
pub struct InstalledProviders {
    modules: Option<PathBuf>,
    places: SystemPlaces,
    clock: Box<dyn Monotonic>,
    journal: Box<dyn Journal>,
    last: Mutex<Reading>,
}

impl InstalledProviders {
    /// Read the real system folder of the modules now (call once, at the start of the process).
    #[must_use]
    pub fn standard() -> Self {
        Self::new(
            system_modules_dir(),
            SystemPlaces::standard(),
            Box::new(SystemMonotonic::start()),
            Box::new(Stderr),
        )
    }

    /// Another folder, check, clock and log (tests; a program uses [`Self::standard`]). The folder is read now. `places` decides
    /// what counts: a folder outside them gives nothing.
    #[must_use]
    pub fn new(
        modules: Option<PathBuf>,
        places: SystemPlaces,
        clock: Box<dyn Monotonic>,
        journal: Box<dyn Journal>,
    ) -> Self {
        let at = clock.elapsed();
        let table = read(modules.as_ref(), &places, journal.as_ref());
        Self {
            modules,
            places,
            clock,
            journal,
            last: Mutex::new(Reading { table, at }),
        }
    }

    /// The table of the last reading.
    #[must_use]
    pub fn table(&self) -> ProviderTable {
        self.lock().table.clone()
    }

    fn lock(&self) -> MutexGuard<'_, Reading> {
        // a reading is replaced as a whole: a poisoned lock still holds a complete one
        self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn read(modules: Option<&PathBuf>, places: &SystemPlaces, journal: &dyn Journal) -> ProviderTable {
    let table = scan(modules.map(PathBuf::as_path), places);
    for refused in table.refused() {
        journal.note(&refused.to_string());
    }
    table
}

impl Providers for InstalledProviders {
    fn provider(&self, kind: &str) -> Option<String> {
        let mut last = self.lock();
        if let Some(module) = last.table.get(kind) {
            return Some(module.to_owned());
        }
        let now = self.clock.elapsed();
        if now.saturating_sub(last.at) < REREAD_AFTER {
            return None;
        }
        last.table = read(self.modules.as_ref(), &self.places, self.journal.as_ref());
        last.at = now;
        last.table.get(kind).map(str::to_owned)
    }
}
