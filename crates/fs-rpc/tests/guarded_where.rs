//! `Guarded<M>` as every module gets it (`Guarded::new`): a `where` of `page` (`FormSource` level 3) never
//! reaches the module (OM-2c, L1 with K1 of the review).
//!
//! Pattern: Test (in-process, one `LocalSet` per test). The module of these tests (`Notes`) never looks at
//! `PageQuery::filter` - it stands for every module written before level 3. Counter-proof (mutant): without the line
//! `query.admit_filter(..)` in `read_page` the test turns red (the unfiltered page is answered). That NO module can declare
//! filters is the build itself: `Guarded::filterable` is private to fs-rpc (doc test `compile_fail` at `Guarded`); the tests
//! that need it stand inside the crate (`src/guarded/filterable_tests.rs`).
#![allow(clippy::field_reassign_with_default)]

mod guarded_support;

use guarded_support::client::*;
use guarded_support::where_spec::{ask, leaf, reads, two_notes};

/// No declaration can be handed in: a `where` is `unsupported`, no record was read - never the unfiltered page.
#[test]
fn a_where_on_a_real_guarded_never_reaches_the_module() {
    run(async {
        let (mut g, rules) = notes();
        let alice = two_notes(&rules, &mut g).await;
        for spec in [leaf("is"), leaf("all"), leaf("member")] {
            let got = ask(&alice, Some(&spec)).await;
            assert_eq!(got.unwrap_err(), "form-source-unsupported", "{}", spec.0);
        }
        assert_eq!(reads(&rules), 0, "no record was looked at");
        let plain = ask(&alice, None).await.unwrap();
        assert_eq!(
            plain.ids,
            ["note-1", "note-2"],
            "without a where: as before"
        );
        assert!(plain.counted, "without a where the module's total stays");
    });
}
