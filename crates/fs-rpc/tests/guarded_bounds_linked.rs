//! The borders of the door over the linked `Link` (S-6, P-2): the same rows as on the wire, where no wire reader asks
//! them first. The wire: `guarded_bounds.rs`.
//!
//! Pattern: Test; one table of rows.
#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

mod filter_support;
mod guarded_support;
mod reach_support;
mod typed_support;

use crate::typed_support::{key, kind, sight};
use fs_kernel_interfaces::module::RevisionToken;
use fs_kernel_interfaces::object::Keyed as _;
use std::rc::Rc;

use filter_support::{SHELF, Shelf, join, leaf};
use fs_kernel_interfaces::module::{ModuleCore, PageQuery, StepRef, Value};
use fs_kernel_interfaces::object::{Command, ConditionSpec, Dispatch, ProofAsk};
use fs_kernel_way::Caller;
use fs_rpc::handled::ReadForms;
use fs_rpc::{Guarded, Linked};
use guarded_support::client::{ports, run};
use guarded_support::held::Held;
use guarded_support::{CREATE, Notes, Rules};

const NAME: usize = 256;
const CURSOR: usize = 4096;
const ARGS: usize = 256;
const LIMIT: u32 = 1000;

fn long(len: usize) -> String {
    "x".repeat(len)
}

fn notes() -> Held<Notes> {
    Held::new(Notes::new(Rules::default()), ports())
}

fn linked_to<M: ModuleCore>(g: &Guarded<M>, who: &str) -> Linked<M> {
    let seat = g.ports().seat(&Caller::made_up(who, None), None);
    g.linked(Some(Rc::new(seat.expect("a seat"))))
}

/// A command whose text (or argument count) `what` is `len` long.
fn command(what: &str, len: usize) -> Command {
    let text = long(len);
    let of = |name: &str| if what == name { text.as_str() } else { "" };
    let mut c = Command::new(kind("Note"), "Create", &key(CREATE));
    c.what.record = (what == "record").then(|| text.clone());
    c.what.expect = (what == "expect")
        .then(|| RevisionToken::from_wire_text(&text))
        .flatten();
    c.what.step = Some(StepRef::new(of("run"), of("step")));
    let count = if what == "args" { len } else { 1 };
    let path = if what == "path" {
        text.as_str()
    } else {
        "text"
    };
    c.what.args = (0..count).map(|_| Value::new(path, "v")).collect();
    c
}

#[test]
fn a_linked_send_has_the_same_borders() {
    run(async {
        let g = notes();
        let link = linked_to(&g, "alice");
        let mut wrong = Vec::new();
        for (what, max) in [
            ("record", NAME),
            ("args", ARGS),
            ("path", NAME),
            ("expect", NAME),
            ("run", NAME),
            ("step", NAME),
        ] {
            let at = link.send(command(what, max)).await;
            if at.is_err_and(|r| r.kind().key() == "bad-arguments") {
                wrong.push(format!("{what}: {max} refused"));
            }
            let before = g.core().sent.borrow().len();
            let over = link.send(command(what, max + 1)).await;
            if !over.is_err_and(|r| r.kind().key() == "bad-arguments") {
                wrong.push(format!("{what}: {} taken", max + 1));
            }
            assert_eq!(
                before,
                g.core().sent.borrow().len(),
                "{what}: refused whole"
            );
        }
        assert_eq!(wrong, Vec::<String>::new());
    });
}

fn shelf() -> (Rc<filter_support::Seen>, Held<Shelf>) {
    let shelf = Shelf::new();
    (shelf.seen.clone(), Held::new(shelf, ports()))
}

fn query(what: &str, len: usize) -> PageQuery {
    let text = long(len);
    let of = |name: &str| {
        if what == name {
            text.clone()
        } else {
            String::new()
        }
    };
    let mut q = PageQuery::default();
    q.form = of("form");
    q.scope = of("scope");
    q.cursor = of("cursor");
    q
}

#[test]
fn a_linked_page_has_the_same_borders_and_the_limit_is_clamped_in_both() {
    run(async {
        let (seen, mut g) = shelf();
        let link = linked_to(&g, "alice");
        let mut wrong = Vec::new();
        for (what, max) in [("form", NAME), ("scope", NAME), ("cursor", CURSOR)] {
            if link.page(&kind("Item"), query(what, max)).await.is_err() {
                wrong.push(format!("{what}: {max} refused"));
            }
            let before = seen.pages.get();
            let over = link.page(&kind("Item"), query(what, max + 1)).await;
            if !over.is_err_and(|r| r.kind().key() == "bad-arguments") {
                wrong.push(format!("{what}: {} taken", max + 1));
            }
            if before != seen.pages.get() {
                wrong.push(format!("{what}: the module was asked"));
            }
        }
        for (asked, handed) in [(0, 0), (LIMIT, LIMIT), (u32::MAX, LIMIT)] {
            let mut q = PageQuery::default();
            q.limit = asked;
            link.page(&kind("Item"), q).await.expect("a page");
            if seen.limit.get() != handed {
                wrong.push(format!("linked limit {asked}: {}", seen.limit.get()));
            }
            let c = guarded_support::client::connect(&mut g, "alice");
            let mut req = c.page_request();
            req.get().set_limit(asked);
            req.send().promise.await.expect("a page");
            if seen.limit.get() != handed {
                wrong.push(format!("wire limit {asked}: {}", seen.limit.get()));
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    });
}

/// A `where` of `depth` levels.
fn deep(depth: usize) -> ConditionSpec {
    (1..depth).fold(leaf("known"), |part, _| join("not", vec![part]))
}

fn with_args(count: usize, path: &str, text: &str) -> ConditionSpec {
    let mut s = leaf("known");
    s.args = (0..count).map(|_| Value::new(path, text)).collect();
    s
}

/// P-2: the borders of a `where` are the same without a wire. Inside them the door answers as the form says.
#[test]
fn a_linked_where_passes_the_borders_of_the_wire() {
    run(async {
        let (seen, g) = shelf();
        let link = linked_to(&g, "alice");
        let wide = |n| join("all", vec![leaf("known"); n]);
        let t = |n| long(n);
        let rows = [
            ("depth", deep(8), deep(9)),
            ("far too deep", deep(8), deep(2_000)),
            ("nodes", wide(63), wide(64)),
            ("args", with_args(16, "a", "b"), with_args(17, "a", "b")),
            ("kind", leaf(&t(1024)), leaf(&t(1025))),
            (
                "name",
                with_args(1, &t(1024), "b"),
                with_args(1, &t(1025), "b"),
            ),
            (
                "text",
                with_args(1, "a", &t(1024)),
                with_args(1, "a", &t(1025)),
            ),
            ("below", deep(3), join("not", vec![leaf(&t(1025))])),
        ];
        let mut wrong = Vec::new();
        let item = kind("Item");
        let ask = |spec: ConditionSpec| {
            let mut q = PageQuery::default().only(spec);
            q.form = SHELF.into();
            link.page(&item, q)
        };
        for (what, at, over) in rows {
            if ask(at)
                .await
                .is_err_and(|r| r.detail().starts_with("where:"))
            {
                wrong.push(format!("{what}: at the border refused"));
            }
            let before = seen.pages.get();
            let answer = ask(over).await;
            if !answer.is_err_and(|r| r.status().code() == 400 && r.detail().starts_with("where:"))
            {
                wrong.push(format!("{what}: beyond the border not refused by it"));
            }
            if before != seen.pages.get() {
                wrong.push(format!("{what}: the module was asked"));
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    });
}

/// The record and the audience of a proof are caller texts too.
#[test]
fn a_proof_is_not_asked_for_an_over_long_record_or_audience() {
    run(async {
        let (seen, g) = shelf();
        let g = g.provable("Item", &ReadForms::new(SHELF, SHELF));
        let link = linked_to(&g, "alice");
        let ask = |record: &str, audience: &str| {
            let sight = sight("Item", record, "get");
            link.prove(ProofAsk::new(sight, audience))
        };
        let _ = ask(&long(NAME), "test.other").await;
        assert_eq!(seen.pages.get(), 1, "at the border the module is asked");
        assert!(ask(&long(NAME + 1), "test.other").await.is_err());
        assert_eq!(seen.pages.get(), 1, "beyond it the module is not asked");
        assert!(ask("r0003", &long(NAME + 1)).await.is_err());
        assert_eq!(seen.pages.get(), 1);
    });
}
