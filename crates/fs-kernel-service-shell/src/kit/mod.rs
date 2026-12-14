//! The rows of a module that adopts [`serve_late`](crate::serve_late): ONE test per module runs all of them.
//!
//! Pattern: Conformance kit (as the kits of the contracts): [`late_rows`] is called by the module's own test with its real
//! `DoorStart`; a row that fails panics and names itself. Rows NS1 to NS11 (card P5-1).
//!
//! | Row | What it proves |
//! |---|---|
//! | NS1 | before "me" every form reads empty, with the notice `not-set-up-yet` and the name of the shared text |
//! | NS2 | before "me" every write and every other call is refused `not-set-up-yet` 503; nothing is stored |
//! | NS3 | before "me" `hello` says level 1 and the provider |
//! | NS4 | `Unreachable`, `Invalid` and a source that panics fail closed: `unavailable` 503, never an empty page |
//! | NS5 | after "me", a NEW connection is the module's own door; its own rules decide |
//! | NS6 | a connection made before the hand-over is told "connect again" |
//! | NS7 | twenty windows without "me": still serving, still beating, nothing written |
//! | NS8 | a slow source never blocks the serving thread |
//! | NS9 | one ask in flight, at most one per window |
//! | NS10 | a found "me" is kept; a later drift is logged ONCE, then nobody asks |
//! | NS11 | `--sample` never asks the source |

mod client;
mod harness;
mod late_rows;
mod owner;
mod rows;
mod rows_time;

pub use late_rows::{late_rows, late_rows_for};
pub use owner::{AskCount, Opener, ScriptedOwner};
