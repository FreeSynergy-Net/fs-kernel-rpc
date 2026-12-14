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
mod owner;
mod rows;
mod rows_time;

use std::process::ExitCode;
use std::time::Duration;

use fs_interfaces::owner::OwnerProblem;

use crate::{AskEvery, DoorStart};
use harness::{Env, Setup, run_row};

pub use owner::{AskCount, Opener, ScriptedOwner};

/// The windows of the rows: tiny, so twenty of them are a moment.
fn tiny() -> AskEvery {
    AskEvery::new(Duration::from_millis(20), Some(Duration::from_millis(20)))
}

/// The service must end with the code 0 after the stop of its row.
fn ended_well(row: &str, code: ExitCode) {
    assert_eq!(
        format!("{code:?}"),
        format!("{:?}", ExitCode::SUCCESS),
        "{row}: the exit code"
    );
}

/// Run the rows NS1 to NS11 against `start`, the module's real `DoorStart`, each on a temp socket and data folder. The forms
/// the module declares are not known to the shell: NS1 asks one form nobody declared (the empty door does not look at it); use
/// [`late_rows_for`] to name the forms of the module's `catalog/forms.json`. The commands come from [`DoorStart::declaration`].
///
/// # Panics
/// A row fails; the message names the row.
pub fn late_rows<S: DoorStart + Clone + 'static>(start: S) {
    late_rows_for(start, "");
}

/// [`late_rows`] with the text of the module's `catalog/forms.json`: NS1 reads the page of every form in it.
///
/// # Panics
/// A row fails; the message names the row.
#[allow(clippy::needless_pass_by_value)] // the module's start is handed in whole, as `serve_late` takes it
pub fn late_rows_for<S: DoorStart + Clone + 'static>(start: S, forms_json: &str) {
    let forms = harness::forms_of(forms_json);
    let on = |row, owner, gate, extra: &[&str], body: fn(&Env)| {
        let setup = Setup {
            row,
            owner,
            gate,
            every: tiny(),
            extra,
        };
        let served = run_row(&start, &forms, setup, body);
        ended_well(row, served.code);
    };
    let waiting = || ScriptedOwner::failing(ScriptedOwner::no_me());
    on("NS1", waiting(), None, &[], rows::ns1);
    on("NS2", waiting(), None, &[], rows::ns2);
    on("NS3", waiting(), None, &[], rows::ns3);
    let down = OwnerProblem::Unreachable {
        reason: "the kit: down".into(),
    };
    let invalid = OwnerProblem::Invalid {
        reason: "the kit: garbled".into(),
    };
    on(
        "NS4 unreachable",
        ScriptedOwner::failing(down),
        None,
        &[],
        |e| {
            rows::ns4(e, OwnerProblem::UNREACHABLE);
        },
    );
    on(
        "NS4 invalid",
        ScriptedOwner::failing(invalid),
        None,
        &[],
        |e| {
            rows::ns4(e, OwnerProblem::INVALID);
        },
    );
    on("NS4 panics", ScriptedOwner::panicking(), None, &[], |e| {
        rows::ns4(e, OwnerProblem::UNREACHABLE);
    });
    let (gated, opener) = ScriptedOwner::gated();
    on("NS5", gated, Some(opener), &[], rows::ns5);
    let (gated, opener) = ScriptedOwner::gated();
    on("NS6", gated, Some(opener), &[], rows::ns6);
    on("NS7", waiting(), None, &[], rows_time::ns7);
    on(
        "NS8",
        waiting().slow(Duration::from_secs(5)),
        None,
        &[],
        rows_time::ns8,
    );
    on(
        "NS9",
        waiting().slow(Duration::from_millis(60)),
        None,
        &[],
        rows_time::ns9,
    );
    let (gated, opener) = ScriptedOwner::gated();
    let drifting = gated
        .then(Err(ScriptedOwner::no_me()))
        .then(Ok(ScriptedOwner::another()))
        .then(Ok(ScriptedOwner::me()));
    on("NS10", drifting, Some(opener), &[], rows_time::ns10);
    // A module without a sample ends at once with an error: only "never asked" is held here, so no exit code is read.
    let setup = Setup {
        row: "NS11",
        owner: waiting(),
        gate: None,
        every: tiny(),
        extra: &["--sample"],
    };
    run_row(&start, &forms, setup, rows_time::ns11);
}
