//! Which installed, system-checked module folder provides which kind (OE-0b). SECURITY: a doubt is a refusal.
//!
//! - Source: only the system folder of the modules (`<modules>/<module>/catalog/types.bin`), every file read by
//!   [`SystemPlaces::read`](fs_kernel_trusted_path::SystemPlaces::read). A folder bundled next to a program is no source.
//! - The provider key is the module FOLDER name; `TypeDescription.program` is ignored. The kind is `TypeDescription.name`.
//! - A kind that two folders name is in NO table; a module without `types.bin` provides no kind.
//! - Read once at the start of the process; one re-read on a miss, at most every [`REREAD_AFTER`].
//!
//! Not here: sockets, starting services, `commands.json`.
//!
//! Pattern: Repository – read only; the table is derived from the installed module folders, nothing is ever written.

mod ports;
mod repository;
mod scan;
mod table;

pub use ports::{Clock, Journal, Stderr, SystemClock};
pub use repository::{InstalledProviders, REREAD_AFTER};
pub use table::{ProviderTable, Providers, Refused, Why};
