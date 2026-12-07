//! The refusals of the form source: its kind words, a problem of a command and the `Refusal` of the module contract.
//!
//! Pattern: Adapter (`Problem` <-> `Refusal`; the title is made from the kind). Mapping the errors of a store stays in the module.

use fs_interfaces::module::Refusal;
use fs_rpc::Problem;

const PREFIX: &str = "form-source-";

/// No such form.
pub const UNKNOWN_FORM: &str = "form-source-unknown-form";
/// No such scope.
pub const UNKNOWN_SCOPE: &str = "form-source-unknown-scope";
/// No such command.
pub const UNKNOWN_COMMAND: &str = "form-source-unknown-command";
/// No such record.
pub const UNKNOWN_RECORD: &str = "form-source-unknown-record";
/// No such change.
pub const UNKNOWN_CHANGE: &str = "form-source-unknown-change";
/// The arguments of a command are not acceptable.
pub const BAD_ARGS: &str = "form-source-bad-arguments";
/// The step key was used for another request.
pub const STEP_REUSED: &str = "form-source-step-reused";
/// The request is not valid.
pub const REJECTED: &str = "form-source-rejected";
/// Nothing was written: it changed since it was read.
pub const CONFLICT: &str = "form-source-conflict";
/// The module broke.
pub const INTERNAL: &str = "form-source-internal";
/// The change cannot be taken back.
pub const NOT_REVERTIBLE: &str = "form-source-not-revertible";
/// It is gone.
pub const GONE: &str = "form-source-gone";
/// The module cannot do this.
pub const UNSUPPORTED: &str = "form-source-unsupported";

/// The error of a command (boxed: a `Problem` is large).
pub type Failure = Box<Problem>;

/// The title is text for people made from the kind (`form-source-unknown-command` is "Unknown command"), never the kind itself.
fn title_of(kind: &str) -> String {
    let words = kind.strip_prefix(PREFIX).unwrap_or(kind).replace('-', " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// A problem of the kind `kind` with its title.
pub fn problem(kind: &str, detail: impl Into<String>, status: u16) -> Problem {
    Problem::new(kind, title_of(kind), detail, status)
}

/// [`problem`] as the [`Failure`] of a command.
#[must_use]
pub fn boxed(kind: &str, detail: impl Into<String>, status: u16) -> Failure {
    Box::new(problem(kind, detail, status))
}

/// The step key was used for another request: 422, nothing was written.
#[must_use]
#[allow(clippy::unnecessary_box_returns)] // the error type of the commands is boxed
pub fn step_reused() -> Failure {
    boxed(
        STEP_REUSED,
        "this step was already used for another request; nothing was written",
        422,
    )
}

/// A problem of the commands as the refusal of the contract: the kind without the prefix of the wire (the wrapper adds it again);
/// a type that is no kind of this contract (a store failure) is `internal`, its status and text stay.
#[must_use]
pub fn refusal_of(p: &Problem) -> Refusal {
    let mut r = Refusal::default();
    p.problem_type
        .strip_prefix(PREFIX)
        .unwrap_or("internal")
        .clone_into(&mut r.kind);
    r.status = p.status;
    r.detail.clone_from(&p.detail);
    r
}

/// An RPC error of a read (a problem inside, or a broken store) as the refusal.
#[must_use]
pub fn refusal_of_error(e: &capnp::Error) -> Refusal {
    Problem::from_error(e).map_or_else(
        || {
            let mut r = Refusal::default();
            "internal".clone_into(&mut r.kind);
            r.status = 500;
            r.detail = e.to_string();
            r
        },
        |p| refusal_of(&p),
    )
}

/// A refusal (for example of a card source) as the problem of a command.
#[must_use]
#[allow(clippy::needless_pass_by_value, clippy::unnecessary_box_returns)] // used as `map_err(problem_of)`
pub fn problem_of(r: Refusal) -> Failure {
    boxed(&format!("{PREFIX}{}", r.kind), r.detail, r.status)
}

#[cfg(test)]
#[path = "refusal_tests.rs"]
mod tests;
