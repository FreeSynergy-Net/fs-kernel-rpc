//! The conformance rows of a module that waits for its owner: what every module on `serve_late` must show.
//!
//! Pattern: Test Data Builder ([`ScriptedOwner`]) + Template Method (`late_rows` runs the rows NS1-NS11 in a fixed order against
//! the module's real `DoorStart`). Extends: nothing; behind the feature `kit` so a module takes it as a dev-dependency only.

mod calls;
mod rows;
mod rows_late;
mod running;
mod scripted_owner;

use crate::DoorStart;

pub use scripted_owner::{AskCount, ScriptedOwner};

/// Pattern: Value Object - what the module's OWN door says in `hello` (its level and provider), which NS5 expects after the hand-over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnHello<'a> {
    /// The level the module serves.
    pub level: u32,
    /// The provider the module says.
    pub provider: &'a str,
}

/// Run the rows NS1-NS11 against `start` (the module's real `DoorStart`) on a temporary socket and data folder, with windows of
/// a few milliseconds. `forms` are the forms the module declares (NS1) and `commands` its commands (NS2); both lists are the
/// module's own data, read by its test from its catalog. `hello` is what the module's own door says (NS5).
///
/// | Row | What is proved |
/// |---|---|
/// | NS1 | before "me" every `page` is empty, last, without a total, with the notice `not-set-up-yet` and the text `common.not-set-up-yet` |
/// | NS2 | before "me" every command and every other call is refused `not-set-up-yet` 503; the data folder stays empty |
/// | NS3 | before "me" `hello` says level 1 and the provider of `start` |
/// | NS4 | an owner source that is unreachable, invalid or panics: every call `unavailable` 503, never an empty page or a notice |
/// | NS5 | after "me": a NEW connection gets the module's own door (its level and provider in `hello`), no restart |
/// | NS6 | a connection made before is told to connect again |
/// | NS7 | many windows of `NoMe`: the service never exits and its heartbeat beats |
/// | NS8 | a slow source never blocks a call |
/// | NS9 | one ask in flight, at most one per window |
/// | NS10 | after the hand-over a drift of "me" is logged ONCE and the door stays the module's |
/// | NS11 | `--sample` never asks the source |
///
/// # Panics
/// A row fails; the message names the row.
#[allow(clippy::needless_pass_by_value)] // handed over as a value, as to `serve_late`; the rows clone it
pub fn late_rows<S: DoorStart + Clone + Send + 'static>(
    start: S,
    forms: &[&str],
    commands: &[&str],
    hello: OwnHello<'_>,
) {
    rows::waiting(&start, forms, commands);
    rows::other_problems(&start, forms, commands);
    rows_late::hand_over(&start, forms, hello);
    rows_late::never_exits(&start, forms);
    rows_late::slow_source(&start, forms);
    rows_late::one_ask_per_window(&start);
    rows_late::kept_me(&start, forms);
    rows_late::sample_never_asks(&start);
}
