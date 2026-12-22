//! S-8: the detail of a refusal (a rule's reason is one) leaves the door bounded, in length and in characters.
//!
//! Pattern: Test (in-process, one `LocalSet` per test): the wire, the linked link and the two exits of the ports.
#![allow(clippy::result_large_err)]

mod guarded_support;
mod reach_support;
mod typed_support;

use crate::typed_support::{key, keys, kind};
use fs_kernel_interfaces::module::kinds;
use std::rc::Rc;

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{PageQuery, Refusal};
use fs_kernel_interfaces::object::{
    Budget, Command, DEPTH, Dispatch, Frame, Permit, Permits, ProfileRef, Reply, SECONDS, STEPS,
};
use fs_kernel_types::Utc;
use fs_kernel_way::Caller;
use fs_rpc::{Problem, START_COMMAND};
use guarded_support::client::*;
use guarded_support::held::Held;
use guarded_support::{CREATE, Notes, declaration};

type Door = Held<Notes>;

async fn linked_detail_page(g: &Door) -> String {
    let seat = g.ports().seat(&Caller::made_up("alice", None), None);
    let mut query = PageQuery::default();
    "notes@1.0.0".clone_into(&mut query.form);
    let page = g.linked(seat.map(Rc::new)).page(&kind("Note"), query).await;
    page.expect_err("refused").detail().to_owned()
}

/// The detail of a refused `invoke` and of a refused linked `send`, and of a refused `page` of both links.
async fn details(g: &Door, c: &form_source::Client) -> [String; 4] {
    let mut req = c.invoke_request();
    req.get().set_command(CREATE);
    let answer = req.send().promise.await.expect("answered");
    let problem = answer.get().unwrap().get_problem().unwrap();
    let invoke = problem.get_detail().unwrap().to_string().unwrap();
    let seat = g.ports().seat(&Caller::made_up("alice", None), None);
    let send = g
        .linked(seat.map(Rc::new))
        .send(Command::new(kind("Note"), "Create", &key(CREATE)))
        .await;
    let mut req = c.page_request();
    req.get().set_form("notes@1.0.0");
    let e = req.send().promise.await.err().expect("refused");
    let page = Problem::from_error(&e).expect("a problem").detail;
    let here = linked_detail_page(g).await;
    [
        invoke,
        send.expect_err("refused").detail().to_owned(),
        page,
        here,
    ]
}

#[test]
fn s8_a_detail_of_a_module_leaves_bounded() {
    run(async {
        let (mut g, rules) = notes();
        let alice = connect(&mut g, "alice");
        // 2 bytes each: the cut falls inside a character at 512 after the one byte in front.
        let long = format!("a{}", "ä".repeat(600));
        let cut = format!("a{}", "ä".repeat(255));
        for (sent, left) in [
            (long.as_str(), cut.as_str()),
            (
                "a\u{1b}[2Jb\nc\0d\u{202e}e\u{2066}f\u{2028}g",
                "a [2Jb c d e f g",
            ),
        ] {
            // A reason of the rules is a checked code since 0.7.0: it cannot be long or carry control characters. Only what a
            // module says (`page_refusal`) is free text, and it leaves bounded.
            rules.refuse_all.lock().unwrap().replace("no-way".into());
            g.core().spy.page_refusal.replace(Some(sent.into()));
            let seen = details(&g, &alice).await;
            assert_eq!(seen[..2], ["no-way", "no-way"].map(str::to_owned));
            assert_eq!(seen[2..], [left; 2].map(str::to_owned));
        }
    });
}

/// A store of profiles: `starts` may start runs; any other one refuses with a long detail.
struct Long;

impl Permits for Long {
    fn permit<'a>(&'a self, asked: &'a ProfileRef) -> Reply<'a, Permit> {
        let answer = if asked.name() == "starts" {
            let budget = Budget::of([(STEPS, 9), (SECONDS, 3600), (DEPTH, 9)]);
            Ok(Permit::of(keys([START_COMMAND]), Vec::new(), budget).expect("a permit"))
        } else {
            Err(Refusal::saying(&kinds::REJECTED, &"x".repeat(9000)))
        };
        Box::pin(std::future::ready(answer))
    }
}

/// S-8 at the two exits of the ports a module's own contract asks.
#[test]
fn s8_the_ports_bound_the_detail_too() {
    run(async {
        let ports = ports().with_permits(Long);
        let at = Utc::from_millis(0);
        let me = Caller::made_up("alice", None);
        let by = ports.seat(&me, None).expect("a seat");
        let first = |name: &'static str| {
            let profile = ProfileRef::named(name).expect("a name");
            ports.start_run(&by, profile, Frame::new("w", name), at)
        };
        let broken = first("broken").await.expect("a first run");
        let seat = ports.seat(&me, Some(broken)).expect("a seat");
        let declared = declaration();
        let no = ports.clears_declared(&seat, &declared, CREATE, at).await;
        assert_eq!(no.expect_err("no").detail().len(), 512, "clears");
        let starts = first("starts").await.expect("a first run");
        let seat = ports.seat(&me, Some(starts)).expect("a seat");
        let child = ProfileRef::named("broken").expect("a name");
        let no = ports
            .start_run(&seat, child, Frame::new("w", "child"), at)
            .await;
        assert_eq!(no.err().expect("no").detail().len(), 512, "start");
    });
}
