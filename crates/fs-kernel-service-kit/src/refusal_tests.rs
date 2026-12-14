//! Tests of `refusal.rs`: titles, both directions and the store failure.
//!
//! Pattern: none, tests.

use super::*;

#[test]
fn the_title_is_made_from_the_kind() {
    for (kind, title) in [
        (UNKNOWN_COMMAND, "Unknown command"),
        (STEP_REUSED, "Step reused"),
        (GONE, "Gone"),
        ("other-kind", "Other kind"),
        (PREFIX, ""),
    ] {
        assert_eq!(problem(kind, "d", 400).title, title, "{kind}");
    }
}

#[test]
fn a_problem_and_a_refusal_go_both_ways() {
    let r = refusal_of(&problem(UNKNOWN_RECORD, "no such card", 404));
    assert_eq!(
        (r.kind().key(), r.status().code(), r.detail()),
        ("unknown-record", 404, "no such card")
    );
    assert!(r.clash().is_none());
    let back = problem_of(r);
    assert_eq!(*back, problem(UNKNOWN_RECORD, "no such card", 404));
}

#[test]
fn a_foreign_problem_type_is_internal_and_says_nothing_more() {
    let p = Problem::new("https://example.org/p", "T", "disk full", 507);
    let r = refusal_of(&p);
    assert_eq!(
        (r.kind().key(), r.status().code(), r.detail()),
        ("internal", 500, "")
    );
}

#[test]
fn an_rpc_error_with_a_problem_keeps_it_and_one_without_is_internal() {
    let r = refusal_of_error(&problem(UNKNOWN_SCOPE, "no board", 404).into_error());
    assert_eq!((r.kind().key(), r.status().code()), ("unknown-scope", 404));
    let e = capnp::Error::failed("broken".to_owned());
    let r = refusal_of_error(&e);
    assert_eq!((r.kind().key(), r.status().code()), ("internal", 500));
    // An `internal` 500 carries nothing (the contract decides that once).
    assert_eq!(r.detail(), "");
}

#[test]
fn a_reused_step_says_that_nothing_was_written() {
    let p = step_reused();
    assert_eq!((p.problem_type.as_str(), p.status), (STEP_REUSED, 422));
    assert_eq!(
        p.detail,
        "this step was already used for another request; nothing was written"
    );
}
