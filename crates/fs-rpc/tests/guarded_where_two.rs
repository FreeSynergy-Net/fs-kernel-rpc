//! Two modules with filters on ONE thread, their `where`s built interleaved: each description is built from the leaves of
//! its own module, also under a combinator and also where both offer the same kind. In both link modes.
//!
//! Pattern: Test (in-process, one `LocalSet` per test).

mod filter_support;
mod guarded_support;
mod reach_support;
mod typed_support;

use crate::typed_support::kind;
use std::rc::Rc;

use filter_support::{SHELF, Seen, Shelf, join, leaf, open};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{ModuleCore, PageQuery};
use fs_kernel_interfaces::object::{ConditionSpec, Dispatch};
use fs_kernel_way::Caller;
use fs_rpc::{Guarded, Linked};
use guarded_support::client::{ports, run};
use guarded_support::held::Held;

fn linked_to<M: ModuleCore>(g: &Guarded<M>) -> Linked<M> {
    let seat = g.ports().seat(&Caller::made_up("alice", None), None);
    g.linked(Some(Rc::new(seat.expect("a seat"))))
}

/// `all(own, known)`: `known` is a kind both shelves offer, each with its own spy.
fn asked(own: &str) -> ConditionSpec {
    join("all", vec![leaf(own), leaf("known")])
}

fn query(own: &str) -> PageQuery {
    let mut q = PageQuery::default().only(asked(own));
    q.form = SHELF.into();
    q.limit = 50;
    q
}

fn built(seen: &Seen) -> usize {
    seen.facts.lock().expect("facts").len()
}

#[test]
fn two_linked_modules_on_one_thread_build_with_their_own_leaves() {
    run(async {
        let (a, b) = (Shelf::claiming(&["only-a"]), Shelf::claiming(&["only-b"]));
        let (sa, sb) = (a.seen.clone(), b.seen.clone());
        let (ga, gb) = (Held::new(a, ports()), Held::new(b, ports()));
        let (la, lb) = (linked_to(&ga), linked_to(&gb));
        let item = kind("Item");
        let (pa, pb) = futures::join!(
            la.page(&item, query("only-a")),
            lb.page(&item, query("only-b"))
        );
        assert_eq!(pa.expect("a").records.len(), 50);
        assert_eq!(pb.expect("b").records.len(), 50);
        // Two leaves, once without facts and once per record: nothing of one was built at the other.
        assert_eq!((built(&sa), built(&sb)), (102, 102));
        // The kind of the other module is no kind here, and nothing is built for the refused call.
        assert!(la.page(&kind("Item"), query("only-b")).await.is_err());
        assert!(lb.page(&kind("Item"), query("only-a")).await.is_err());
        assert_eq!((built(&sa), built(&sb)), (102, 102));
    });
}

async fn sent(c: &form_source::Client, own: &str) -> Option<usize> {
    let mut req = c.page_request();
    req.get().set_form(SHELF);
    req.get().set_limit(50);
    let mut spec = req.get().init_where();
    spec.set_kind("all");
    let mut parts = spec.init_parts(2);
    parts.reborrow().get(0).set_kind(own);
    parts.get(1).set_kind("known");
    let answer = req.send().promise.await.ok()?;
    let page = answer.get().expect("answer").get_page().expect("page");
    Some(page.get_records().expect("records").len() as usize)
}

#[test]
fn two_modules_over_their_capability_on_one_thread_build_with_their_own_leaves() {
    run(async {
        let (sa, a, _) = open(Shelf::claiming(&["only-a"]));
        let (sb, b, _) = open(Shelf::claiming(&["only-b"]));
        let (pa, pb) = futures::join!(sent(&a, "only-a"), sent(&b, "only-b"));
        assert_eq!((pa, pb), (Some(50), Some(50)));
        assert_eq!((built(&sa), built(&sb)), (102, 102));
        assert_eq!(sent(&a, "only-b").await, None);
        assert_eq!(sent(&b, "only-a").await, None);
        assert_eq!((built(&sa), built(&sb)), (102, 102));
    });
}
