//! Rows NS1 to NS6: what a client sees before "me", and at the hand-over.
//!
//! Pattern: Test (one function per row; each names its row in every message).

use fs_interfaces::module::{Notice, kinds};
use fs_interfaces::object::Keyed;

use super::client::{Got, block_on, hello, invoke, invoke_if, page, revert, the_rest, until, up};
use super::harness::Env;

/// The kind word of the notice and of the refusal before "me", and the name of the shared text: the contract's, said once.
fn waiting() -> (&'static str, String) {
    (
        kinds::NOT_SET_UP_YET.key(),
        Notice::not_set_up_yet().text().as_str().to_owned(),
    )
}

/// The probe form: any name does, the empty door does not look at it.
const PROBE: &str = "kit.probe@1.0";

/// NS1: before "me" every form reads empty with the code.
pub(super) fn ns1(env: &Env) {
    block_on(async {
        let (kind, text) = waiting();
        let connection = up(&env.socket).await;
        let c = &connection.client;
        until("NS1: the first answer of the source is heard", async || {
            page(c, PROBE).await.noticed(kind)
        })
        .await;
        for form in &env.forms {
            let Got::Page(seen) = page(c, form).await else {
                panic!("NS1: the page of {form} must be an empty page");
            };
            assert!(
                seen.records == 0 && seen.next_empty && !seen.has_total,
                "NS1 {form}: no records, no cursor, no total: {seen:?}"
            );
            assert_eq!(
                seen.notice,
                Some((kind.to_owned(), text.clone())),
                "NS1 {form}"
            );
        }
    });
}

/// NS2: before "me" every write and every other call is refused, and nothing is stored.
pub(super) fn ns2(env: &Env) {
    block_on(async {
        let (kind, _) = waiting();
        let connection = up(&env.socket).await;
        let c = &connection.client;
        until("NS2: the first answer of the source is heard", async || {
            page(c, PROBE).await.noticed(kind)
        })
        .await;
        let mut calls = vec![("revert".to_owned(), revert(c).await)];
        for command in &env.commands {
            calls.push((format!("invoke {command}"), invoke(c, command).await));
            calls.push((format!("invokeIf {command}"), invoke_if(c, command).await));
        }
        calls.extend(
            the_rest(c)
                .await
                .into_iter()
                .map(|(n, g)| (n.to_owned(), g)),
        );
        for (what, got) in calls {
            assert!(got.refused_as(kind, 503), "NS2 {what}: {got:?}");
        }
        let stored = std::fs::read_dir(&env.data).map_or(0, Iterator::count);
        assert_eq!(stored, 0, "NS2: the data folder holds nothing before me");
    });
}

/// NS3: before "me" `hello` says level 1 and the provider of the module.
pub(super) fn ns3(env: &Env) {
    block_on(async {
        let connection = up(&env.socket).await;
        let said = hello(&connection.client).await.expect("NS3: hello answers");
        assert_eq!(said, (1, env.provider.clone()), "NS3");
    });
}

/// NS4: any other problem fails closed: a read AND every write are `unavailable` 503 with the code of the problem.
pub(super) fn ns4(env: &Env, code: &str) {
    block_on(async {
        let connection = up(&env.socket).await;
        let c = &connection.client;
        until("NS4: the source was asked twice", async || {
            env.owner.asked().times() >= 2
        })
        .await;
        let mut calls = vec![
            ("page".to_owned(), page(c, PROBE).await),
            ("revert".to_owned(), revert(c).await),
        ];
        for command in &env.commands {
            calls.push((format!("invoke {command}"), invoke(c, command).await));
            calls.push((format!("invokeIf {command}"), invoke_if(c, command).await));
        }
        for (what, got) in calls {
            let Got::Refused(r) = &got else {
                panic!("NS4 {what}: refused, never an empty page or a notice: {got:?}");
            };
            assert!(got.refused_as("unavailable", 503), "NS4 {what}: {got:?}");
            assert_eq!(r.detail, code, "NS4 {what}");
        }
    });
}

/// NS5: after the source says "me", a NEW connection is the module's own door, without a restart.
pub(super) fn ns5(env: &Env) {
    let opener = env.gate.clone().expect("NS5 runs with a gated source");
    block_on(async {
        let (kind, _) = waiting();
        let before = up(&env.socket).await;
        until("NS5: the empty door answers first", async || {
            page(&before.client, PROBE).await.noticed(kind)
        })
        .await;
        opener.open();
        until("NS5: a new connection reaches the module", async || {
            let now = up(&env.socket).await;
            page(&now.client, PROBE).await.is_the_module()
        })
        .await;
        // The module's own door decides what an undeclared command is: not "not set up yet", not "unavailable".
        let now = up(&env.socket).await;
        let got = invoke(&now.client, "kit.undeclared").await;
        assert!(
            got.is_the_module(),
            "NS5: the module's own door answers a write: {got:?}"
        );
    });
}

/// NS6: a connection made before the hand-over is told "connect again" on its next call.
pub(super) fn ns6(env: &Env) {
    let opener = env.gate.clone().expect("NS6 runs with a gated source");
    block_on(async {
        let (kind, _) = waiting();
        let old = up(&env.socket).await;
        until("NS6: the empty door answers first", async || {
            page(&old.client, PROBE).await.noticed(kind)
        })
        .await;
        opener.open();
        until("NS6: a new connection reaches the module", async || {
            let now = up(&env.socket).await;
            page(&now.client, PROBE).await.is_the_module()
        })
        .await;
        let c = &old.client;
        assert!(
            page(c, PROBE).await.lost(),
            "NS6: page of the old connection"
        );
        assert!(
            invoke(c, "kit.undeclared").await.lost(),
            "NS6: invoke of the old connection"
        );
        assert!(
            hello(c)
                .await
                .is_err_and(|e| e.kind == capnp::ErrorKind::Disconnected),
            "NS6: hello"
        );
    });
}
