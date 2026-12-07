//! `Guarded<M>`, the `where` of `page` (`FormSource` level 3): the declaration is asked BEFORE the module (OM-2c, L1).
//!
//! Pattern: Test (in-process, one `LocalSet` per test). The module of these tests (`Notes`) never looks at
//! `PageQuery::filter` - it stands for every module written before level 3. Counter-proof (mutant): without the line
//! `query.admit_filter(..)` in `read_page` the first two tests turn red (the unfiltered page is answered); without
//! `!filtered &&` in its loop the last one does (the wrapper reads on past the module's cursor).
#![allow(clippy::field_reassign_with_default)]

mod guarded_support;

use fs_interfaces::common_capnp::condition_spec;
use fs_interfaces::formsource_capnp::form_source;
use fs_rpc::{Filterable, Problem, READ_COMMAND, WHERE_MAX_DEPTH, WHERE_MAX_NODES};
use guarded_support::client::*;
use guarded_support::{CREATE, Rules};

const FORM: &str = "notes@1.0.0";

/// A `where` as the tests write it: a kind, arguments, parts.
struct Spec(&'static str, Vec<(&'static str, &'static str)>, Vec<Spec>);

fn leaf(kind: &'static str) -> Spec {
    Spec(kind, Vec::new(), Vec::new())
}

fn write(mut out: condition_spec::Builder<'_>, spec: &Spec) {
    out.set_kind(spec.0);
    let mut args = out
        .reborrow()
        .init_args(u32::try_from(spec.1.len()).unwrap());
    for (i, (path, text)) in (0..).zip(&spec.1) {
        let mut a = args.reborrow().get(i);
        a.set_path(*path);
        a.set_text(*text);
    }
    let mut parts = out.init_parts(u32::try_from(spec.2.len()).unwrap());
    for (i, part) in (0..).zip(&spec.2) {
        write(parts.reborrow().get(i), part);
    }
}

/// The ids of the page and its `next`, or the kind of the problem.
async fn ask(c: &form_source::Client, spec: Option<&Spec>) -> Result<(Vec<String>, bool), String> {
    let mut req = c.page_request();
    req.get().set_form(FORM);
    if let Some(spec) = spec {
        write(req.get().init_where(), spec);
    }
    match req.send().promise.await {
        Ok(r) => {
            let r = r.get().unwrap();
            let ids = r
                .get_page()
                .unwrap()
                .get_records()
                .unwrap()
                .iter()
                .map(|r| r.get_id().unwrap().to_string().unwrap())
                .collect();
            let more = !r.get_next().unwrap().get_opaque().unwrap().is_empty();
            Ok((ids, more))
        }
        Err(e) => Err(Problem::from_error(&e).expect("a problem").problem_type),
    }
}

async fn two_notes(
    rules: &Rules,
    g: &mut fs_rpc::Guarded<guarded_support::Notes>,
) -> form_source::Client {
    let alice = connect(g, "alice");
    invoke(&alice, CREATE, "", &[("text", "one"), ("secret", "s1")]).await;
    invoke(&alice, CREATE, "", &[("text", "two"), ("secret", "s2")]).await;
    rules.asked.lock().unwrap().clear();
    alice
}

fn reads(rules: &Rules) -> usize {
    let asked = rules.asked.lock().unwrap();
    asked.iter().filter(|a| a.command == READ_COMMAND).count()
}

/// A form that declared no filters: a `where` is `unsupported`, and no record was read - never the unfiltered page.
#[test]
fn a_where_for_a_form_without_filters_never_reaches_the_module() {
    run(async {
        let (mut g, rules) = notes();
        let alice = two_notes(&rules, &mut g).await;
        let got = ask(&alice, Some(&leaf("is"))).await;
        assert_eq!(got, Err("form-source-unsupported".into()));
        assert_eq!(reads(&rules), 0, "no record was looked at");
        assert_eq!(
            ask(&alice, None).await.unwrap().0,
            ["note-1", "note-2"],
            "without a where: as before"
        );
    });
}

/// Declared filters: a declared leaf goes to the module; a leaf kind outside the list, a rights leaf, an `about.` argument
/// of the caller and a part that is not declared each fail the whole call.
#[test]
fn only_declared_filter_leaves_reach_the_module() {
    run(async {
        let rules = Rules::default();
        let filters = Filterable::none().with(FORM, &["is"]);
        let mut g = fs_rpc::Guarded::new(guarded_support::Notes::new(rules.clone()), ports())
            .filterable(filters);
        let alice = two_notes(&rules, &mut g).await;
        let ok = Spec(
            "not",
            Vec::new(),
            vec![Spec("is", vec![("field", "text")], Vec::new())],
        );
        assert!(
            ask(&alice, Some(&ok)).await.is_ok(),
            "a declared leaf under a combinator is admitted"
        );
        rules.asked.lock().unwrap().clear();
        for bad in [
            leaf("member"),
            Spec("any", Vec::new(), vec![leaf("is"), leaf("member")]),
            Spec("is", vec![("about.record", "note-1")], Vec::new()),
            Spec("all", Vec::new(), Vec::new()),
        ] {
            assert_eq!(
                ask(&alice, Some(&bad)).await,
                Err("form-source-bad-arguments".into()),
                "{}",
                bad.0
            );
        }
        assert_eq!(reads(&rules), 0, "a refused where reads no record");
    });
}

/// A `where` beyond the maximum of the wrapper is refused, never cut.
#[test]
fn a_where_beyond_the_maximum_is_refused() {
    run(async {
        let rules = Rules::default();
        let filters = Filterable::none().with(FORM, &["is"]);
        let mut g = fs_rpc::Guarded::new(guarded_support::Notes::new(rules.clone()), ports())
            .filterable(filters);
        let alice = two_notes(&rules, &mut g).await;
        let mut deep = leaf("is");
        for _ in 0..WHERE_MAX_DEPTH {
            deep = Spec("not", Vec::new(), vec![deep]);
        }
        let wide = Spec(
            "any",
            Vec::new(),
            (0..WHERE_MAX_NODES).map(|_| leaf("is")).collect(),
        );
        for bad in [deep, wide] {
            assert_eq!(
                ask(&alice, Some(&bad)).await,
                Err("form-source-bad-arguments".into())
            );
        }
        let fits = Spec(
            "any",
            Vec::new(),
            (0..WHERE_MAX_NODES - 1).map(|_| leaf("is")).collect(),
        );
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
        let rules = Rules::default();
        let filters = Filterable::none().with(FORM, &["is"]);
        let mut g = fs_rpc::Guarded::new(guarded_support::Notes::new(rules.clone()), ports())
            .filterable(filters);
        let alice = two_notes(&rules, &mut g).await;
        g.core().spy.page_size.set(1);
        rules.unreadable.lock().unwrap().push("note-1".into());
        assert_eq!(
            ask(&alice, None).await,
            Ok((vec!["note-2".to_owned()], false)),
            "without a where: read on"
        );
        assert_eq!(
            ask(&alice, Some(&leaf("is"))).await,
            Ok((Vec::new(), true)),
            "with one: empty AND a cursor"
        );
    });
}
