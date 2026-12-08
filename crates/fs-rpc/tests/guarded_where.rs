//! The filter in the door (OM-4e): the rows W1-W10 of `where` on `page` against a real `Guarded` around a module with a
//! hidden field and a struck record (`filter_support`), and the rows of the door itself.
//!
//! Pattern: Test (in-process, one `LocalSet` per test).
#![allow(clippy::cast_possible_truncation)]

mod filter_support;
mod guarded_support;

use filter_support::*;
use fs_interfaces::common_capnp::condition_spec;
use fs_interfaces::formsource_capnp::form_source;
use fs_interfaces::module::Value;
use fs_interfaces::object::ConditionSpec;
use fs_interfaces::object::SPEC_DEPTH_MAX;
use fs_rpc::{Problem, WHERE_MAX_EXAMINED};
use guarded_support::client::run;

const NONE: [&str; 0] = [];
const BAD: &str = "form-source-bad-arguments";
const UNSUPPORTED: &str = "form-source-unsupported";

/// The WHOLE answer of one `page` call.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Got {
    records: Vec<(String, Vec<(String, String)>)>,
    total: Option<u64>,
    estimate: Option<u64>,
    may: usize,
    next: Vec<u8>,
}

impl Got {
    fn ids(&self) -> Vec<&str> {
        self.records.iter().map(|r| r.0.as_str()).collect()
    }
}

fn write(mut out: condition_spec::Builder<'_>, spec: &ConditionSpec) {
    out.set_kind(spec.kind.as_str());
    let mut args = out.reborrow().init_args(spec.args.len() as u32);
    for (i, a) in (0..).zip(&spec.args) {
        let mut e = args.reborrow().get(i);
        e.set_path(a.path.as_str());
        e.set_text(a.text.as_str());
    }
    let mut parts = out.init_parts(spec.parts.len() as u32);
    for (i, part) in (0..).zip(&spec.parts) {
        write(parts.reborrow().get(i), part);
    }
}

async fn page(
    c: &form_source::Client,
    form: &str,
    spec: Option<&ConditionSpec>,
    limit: u32,
    cursor: &[u8],
) -> Result<Got, String> {
    let mut req = c.page_request();
    req.get().set_form(form);
    req.get().set_limit(limit);
    req.get().init_cursor().set_opaque(cursor);
    if let Some(spec) = spec {
        write(req.get().init_where(), spec);
    }
    let r = match req.send().promise.await {
        Ok(r) => r,
        Err(e) => return Err(Problem::from_error(&e).expect("a problem").problem_type),
    };
    let r = r.get().unwrap();
    let p = r.get_page().unwrap();
    let text = |t: capnp::Result<capnp::text::Reader<'_>>| t.unwrap().to_string().unwrap();
    Ok(Got {
        records: p
            .get_records()
            .unwrap()
            .iter()
            .map(|r| {
                let values = r.get_values().unwrap();
                let values = values
                    .iter()
                    .map(|v| (text(v.get_path()), text(v.get_text())));
                (text(r.get_id()), values.collect())
            })
            .collect(),
        total: p.get_has_total().then(|| p.get_total()),
        estimate: p.get_has_estimate().then(|| p.get_total_estimated()),
        may: p.get_may().unwrap().len() as usize,
        next: r.get_next().unwrap().get_opaque().unwrap().to_vec(),
    })
}

/// Every page of one `where`, following the cursors.
async fn all(c: &form_source::Client, spec: &ConditionSpec, limit: u32) -> Vec<Got> {
    let (mut out, mut cursor) = (Vec::new(), Vec::new());
    for _ in 0..1_000 {
        let got = page(c, SHELF, Some(spec), limit, &cursor)
            .await
            .expect("a page");
        cursor.clone_from(&got.next);
        out.push(got);
        if cursor.is_empty() {
            return out;
        }
    }
    panic!("the cursor never ends");
}

fn ids(pages: &[Got]) -> Vec<String> {
    pages
        .iter()
        .flat_map(|p| &p.records)
        .map(|r| r.0.clone())
        .collect()
}

async fn first(c: &form_source::Client, spec: &ConditionSpec) -> Got {
    page(c, SHELF, Some(spec), 10, b"").await.expect("a page")
}

#[test]
fn w1_a_hidden_value_changes_nothing_of_the_answer() {
    run(async {
        let (_, owner, second) = open(Shelf::new());
        assert_eq!(first(&owner, &is("secret", "s3")).await.ids(), ["r0003"]);
        for limit in [1, 100] {
            let real = all(&second, &is("secret", "s3"), limit).await;
            let other = all(&second, &is("secret", "nope"), limit).await;
            assert_eq!(real, other, "the whole answer, limit {limit}");
            assert_eq!(ids(&real), NONE);
        }
    });
}

#[test]
fn w2_not_does_not_flip_a_hidden_value() {
    run(async {
        let (_, _, second) = open(Shelf::new());
        let real = all(&second, &join("not", vec![is("secret", "s3")]), 100).await;
        let other = all(&second, &join("not", vec![is("secret", "nope")]), 100).await;
        assert_eq!(real, other);
        assert_eq!(ids(&real), NONE, "Open stays Open");
    });
}

#[test]
fn w3_any_shows_by_the_visible_part_and_all_never() {
    run(async {
        let (_, _, second) = open(Shelf::new());
        let parts = || vec![is("secret", "s3"), is("title", "t3")];
        assert_eq!(first(&second, &join("any", parts())).await.ids(), ["r0003"]);
        assert_eq!(ids(&all(&second, &join("all", parts()), 100).await), NONE);
    });
}

#[test]
fn w4_under_a_where_there_is_never_a_count() {
    run(async {
        let (_, owner, second) = open(Shelf::new());
        assert!(
            page(&owner, SHELF, None, 1000, b"")
                .await
                .unwrap()
                .total
                .is_some()
        );
        for c in [&owner, &second] {
            let got = page(c, SHELF, Some(&leaf("known")), 1000, b"")
                .await
                .unwrap();
            assert!(got.next.is_empty(), "the whole set in one call");
            assert_eq!((got.total, got.estimate), (None, None));
        }
    });
}

#[test]
fn w5_nothing_of_a_where_is_ignored() {
    run(async {
        let (seen, _, second) = open(Shelf::new());
        let with = |a: Value| {
            let mut s = is("title", "t3");
            s.args.push(a);
            s
        };
        for bad in [
            leaf("nowhere"),
            join("any", vec![leaf("known"), leaf("nowhere")]),
            with(Value::new("nowhere", "x")),
            with(Value::new("field", "title")),
            with(Value::new("about.record", "r0003")),
            join("not", vec![with(Value::new("nowhere", "x"))]),
        ] {
            let got = page(&second, SHELF, Some(&bad), 10, b"").await;
            assert_eq!(got.unwrap_err(), BAD, "{bad:?}");
        }
        assert_eq!(seen.pages.get(), 0, "refused before a record is read");
    });
}

#[test]
fn w6_a_form_without_makers_is_unsupported_never_unfiltered() {
    run(async {
        let (seen, owner, _) = open(Shelf::new());
        let got = page(&owner, PLAIN, Some(&leaf("known")), 10, b"").await;
        assert_eq!(got.unwrap_err(), UNSUPPORTED);
        assert_eq!(seen.pages.get(), 0);
    });
}

#[test]
fn w7_an_always_yes_where_gives_the_pages_without_one() {
    run(async {
        let (_, owner, second) = open(Shelf::new());
        for c in [&owner, &second] {
            for limit in [1, 100] {
                let with = page(c, SHELF, Some(&leaf("known")), limit, b"")
                    .await
                    .unwrap();
                let without = page(c, SHELF, None, limit, b"").await.unwrap();
                assert_eq!(
                    (&with.records, &with.next, with.may),
                    (&without.records, &without.next, without.may)
                );
            }
        }
        let seen = ids(&all(&second, &leaf("known"), 100).await);
        assert_eq!(seen.len(), RECORDS - 1);
        assert!(!seen.contains(&STRUCK.to_owned()), "struck stays struck");
    });
}

#[test]
fn w8_a_where_beyond_the_maximum_is_refused_never_cut() {
    run(async {
        let (_, _, second) = open(Shelf::new());
        let mut deep = leaf("known");
        for _ in 0..SPEC_DEPTH_MAX {
            deep = join("not", vec![deep]);
        }
        let got = page(&second, SHELF, Some(&deep), 10, b"").await;
        assert_eq!(got.unwrap_err(), BAD);
    });
}

#[test]
fn w9_the_examined_bound_gives_a_short_page_with_a_cursor() {
    run(async {
        let (seen, owner, _) = open(Shelf::new());
        // By records: 6 pages of 100 are the first that reach the bound.
        let got = page(&owner, SHELF, Some(&is("title", "far")), 100, b"")
            .await
            .unwrap();
        assert!(got.records.is_empty() && !got.next.is_empty());
        assert_eq!(seen.pages.get(), WHERE_MAX_EXAMINED.div_ceil(100));
        let found = ids(&all(&owner, &is("title", "far"), 100).await);
        assert_eq!(found, ["r0700", "r0701", "r0702"]);
        // By pages read: one record each.
        seen.pages.set(0);
        let got = page(&owner, SHELF, Some(&is("title", "far")), 1, b"")
            .await
            .unwrap();
        assert!(got.records.is_empty() && !got.next.is_empty());
        assert_eq!(seen.pages.get(), WHERE_MAX_EXAMINED);
    });
}

#[test]
fn w10_a_leaf_of_rights_or_membership_is_no_filter_leaf() {
    run(async {
        let (seen, owner, _) = open(Shelf::new());
        for bad in [
            leaf("member"),
            join("any", vec![leaf("known"), leaf("may")]),
        ] {
            let got = page(&owner, SHELF, Some(&bad), 10, b"").await;
            assert_eq!(got.unwrap_err(), BAD);
        }
        assert_eq!(seen.pages.get(), 0);
    });
}

#[test]
fn the_module_is_never_handed_a_where() {
    run(async {
        let (seen, owner, _) = open(Shelf::new());
        first(&owner, &is("title", "t3")).await;
        assert!(seen.pages.get() > 0 && !seen.handed.get());
    });
}

#[test]
fn a_leaf_is_told_the_record_and_its_shown_values_and_nothing_else() {
    run(async {
        let (seen, _, second) = open(Shelf::new());
        first(&second, &is("title", "t3")).await;
        let facts = seen.facts.lock().expect("facts");
        // The first build is the check without facts.
        assert_eq!(facts[0], NONE);
        assert_eq!(facts[1], ["about.record", "about.value.title"]);
    });
}

#[test]
fn about_kind_is_not_bound_so_nothing_is_kept() {
    run(async {
        let (_, owner, _) = open(Shelf::new());
        for spec in [leaf("kind-is"), join("not", vec![leaf("kind-is")])] {
            assert_eq!(ids(&all(&owner, &spec, 100).await), NONE);
        }
    });
}

#[test]
fn a_path_with_several_values_gives_no_fact() {
    run(async {
        let (_, owner, _) = open(Shelf::new());
        for spec in [is("tag", "a"), join("not", vec![is("tag", "a")])] {
            assert_eq!(ids(&all(&owner, &spec, 100).await), NONE);
        }
    });
}

#[test]
fn a_filter_leaf_reads_nothing_over_the_bus() {
    run(async {
        let (_, owner, _) = open(Shelf::new());
        assert_eq!(ids(&all(&owner, &leaf("peeks"), 100).await), NONE);
    });
}

/// The row "the door owns the combinators": a registry that claims one cannot be filtered at all.
#[test]
fn a_registry_that_claims_a_combinator_is_unsupported_at_the_call() {
    run(async {
        for key in ["all", "any", "one", "not"] {
            let (seen, owner, _) = open(Shelf::claiming(&[key]));
            for spec in [leaf("known"), join("not", vec![leaf("known")])] {
                let got = page(&owner, SHELF, Some(&spec), 10, b"").await;
                assert_eq!(got.unwrap_err(), UNSUPPORTED, "{key}");
            }
            assert_eq!(seen.pages.get(), 0, "never the unfiltered page");
        }
    });
}
