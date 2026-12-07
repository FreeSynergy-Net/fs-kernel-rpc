//! `Guarded<M>` with DECLARED filters: what the guard lets through and what the door answers under a `where` (OM-2c, L1).
//! Inside the crate, because the switch `Guarded::filterable` is private to it (no module can declare filters before OM-4e).
//!
//! Pattern: Test (in-process, one `LocalSet` per test). Counter-proofs (mutants): without `query.admit_filter(..)` the first
//! test turns red; without `!filtered &&` in the loop of `read_page` the third; with `if struck` instead of
//! `if struck || filtered` the fourth.
#![allow(clippy::field_reassign_with_default)]

#[path = "../../tests/guarded_support/mod.rs"]
mod guarded_support;

use super::{Filterable, Guarded, WHERE_MAX_DEPTH, WHERE_MAX_NODES};
use fs_interfaces::formsource_capnp::form_source;
use guarded_support::client::*;
use guarded_support::where_spec::{FORM, Got, Spec, ask, leaf, reads, two_notes};
use guarded_support::{Notes, Rules};

const BAD: &str = "form-source-bad-arguments";

async fn declared() -> (Guarded<Notes>, Rules, form_source::Client) {
    let rules = Rules::default();
    let filters = Filterable::none().with(FORM, &["is"]);
    let mut g = Guarded::new(Notes::new(rules.clone()), ports()).filterable(filters);
    let alice = two_notes(&rules, &mut g).await;
    (g, rules, alice)
}

/// A declared leaf goes to the module; a leaf kind outside the list, a rights leaf, an `about.` argument of the caller and
/// a part that is not declared each fail the whole call.
#[test]
fn only_declared_filter_leaves_reach_the_module() {
    run(async {
        let (_g, rules, alice) = declared().await;
        let is = Spec("is", vec![("field", "text")], Vec::new());
        let ok = Spec("not", Vec::new(), vec![is]);
        assert!(ask(&alice, Some(&ok)).await.is_ok(), "a declared leaf");
        rules.asked.lock().unwrap().clear();
        for bad in [
            leaf("member"),
            Spec("any", Vec::new(), vec![leaf("is"), leaf("member")]),
            Spec("is", vec![("about.record", "note-1")], Vec::new()),
            Spec("all", Vec::new(), Vec::new()),
        ] {
            assert_eq!(ask(&alice, Some(&bad)).await.unwrap_err(), BAD, "{}", bad.0);
        }
        assert_eq!(reads(&rules), 0, "a refused where reads no record");
    });
}

/// A `where` beyond the maximum of the wrapper is refused, never cut.
#[test]
fn a_where_beyond_the_maximum_is_refused() {
    run(async {
        let (_g, _rules, alice) = declared().await;
        let mut deep = leaf("is");
        for _ in 0..WHERE_MAX_DEPTH {
            deep = Spec("not", Vec::new(), vec![deep]);
        }
        let many = |n| Spec("any", Vec::new(), (0..n).map(|_| leaf("is")).collect());
        for bad in [deep, many(WHERE_MAX_NODES)] {
            assert_eq!(ask(&alice, Some(&bad)).await.unwrap_err(), BAD);
        }
        let fits = many(WHERE_MAX_NODES - 1);
        assert!(
            ask(&alice, Some(&fits)).await.is_ok(),
            "exactly the maximum is read"
        );
    });
}

/// Under a `where` only an empty `next` is the end: an empty page with a cursor is answered as it is. Without a `where` the
/// wrapper reads on (an empty page never carries a `next`).
#[test]
fn under_a_where_an_empty_page_keeps_its_cursor() {
    run(async {
        let (g, rules, alice) = declared().await;
        g.core().spy.page_size.set(1);
        rules.unreadable.lock().unwrap().push("note-1".into());
        let plain = ask(&alice, None).await.unwrap();
        assert_eq!(
            (plain.ids, plain.more),
            (vec!["note-2".to_owned()], false),
            "read on"
        );
        let got = ask(&alice, Some(&leaf("is"))).await.unwrap();
        assert_eq!(
            (got.ids, got.more),
            (Vec::new(), true),
            "empty AND a cursor"
        );
    });
}

/// Under a `where` the door never answers a count, also when it struck nothing: the module counted over records before the
/// door cut them. Without a `where` the module's total stays.
#[test]
fn under_a_where_the_page_carries_no_count() {
    run(async {
        let (_g, _rules, alice) = declared().await;
        let plain = ask(&alice, None).await.unwrap();
        assert!(plain.counted, "the module says a total, nothing was struck");
        let got: Got = ask(&alice, Some(&leaf("is"))).await.unwrap();
        assert_eq!(
            got.ids,
            ["note-1", "note-2"],
            "the fake module does not filter"
        );
        assert!(!got.counted, "no total and no estimate under a where");
    });
}
