//! Rows NS7 to NS11: the service over time - it never exits, never blocks, asks once at a time, keeps "me", does not ask in a sample.
//!
//! Pattern: Test (one function per row). Timings keep a wide margin: they prove "not blocked", not speed.

use std::time::{Duration, Instant};

use fs_interfaces::module::kinds;
use fs_interfaces::object::Keyed;

use super::client::{block_on, page, until, up};
use super::harness::Env;

const PROBE: &str = "kit.probe@1.0";

/// NS7: twenty windows of `NoMe`: the service still serves and its heartbeat still beats; it wrote nothing (it did not give up).
pub(super) fn ns7(env: &Env) {
    block_on(async {
        let connection = up(&env.socket).await;
        until("NS7: twenty asks", async || env.owner.asked().times() >= 20).await;
        let got = page(&connection.client, PROBE).await;
        assert!(
            got.noticed(kinds::NOT_SET_UP_YET.key()),
            "NS7: still serving: {got:?}"
        );
        let beat = fs_rpc::ask_beat(&env.socket, Duration::from_secs(2)).await;
        assert!(beat.is_ok(), "NS7: the heartbeat beats: {beat:?}");
        assert_eq!(
            env.lines.text(),
            "",
            "NS7: a waiting service says nothing and does not exit"
        );
    });
}

/// NS8: a source that takes 5 s is under way, and a page still answers in less than a second.
pub(super) fn ns8(env: &Env) {
    block_on(async {
        let connection = up(&env.socket).await;
        until("NS8: an ask is under way", async || {
            env.owner.asked().times() >= 1
        })
        .await;
        let began = Instant::now();
        let got = page(&connection.client, PROBE).await;
        assert!(
            began.elapsed() < Duration::from_secs(1),
            "NS8: the serving thread answered while the source was slow ({:?}): {got:?}",
            began.elapsed()
        );
        assert!(
            matches!(got, super::client::Got::Refused(_)),
            "NS8: before the first answer a read fails closed, it is answered: {got:?}"
        );
    });
}

/// NS9: one ask in flight, at most one per window.
pub(super) fn ns9(env: &Env) {
    block_on(async {
        let _connection = up(&env.socket).await;
        let began = Instant::now();
        tokio::time::sleep(Duration::from_millis(600)).await;
        let windows = began.elapsed().as_millis() / env.every.while_waiting().as_millis().max(1);
        let asked = u128::from(env.owner.asked().times());
        assert_eq!(
            env.owner.most_at_once().times(),
            1,
            "NS9: never two asks at once"
        );
        assert!(
            asked >= 2,
            "NS9: the source is asked again and again: {asked}"
        );
        assert!(
            asked <= windows + 1,
            "NS9: {asked} asks in {windows} windows"
        );
    });
}

/// NS10: after the hand-over the source drifts: the door stays the module's, ONE `owner-changed` line, and no more asks.
pub(super) fn ns10(env: &Env) {
    let opener = env.gate.clone().expect("NS10 runs with a gated source");
    block_on(async {
        let _early = up(&env.socket).await;
        opener.open();
        until("NS10: the drift is told", async || {
            env.lines.with("owner-changed") >= 1
        })
        .await;
        let settled = env.owner.asked();
        tokio::time::sleep(env.every.after_found().unwrap_or_default() * 10).await;
        assert_eq!(
            env.lines.with("owner-changed"),
            1,
            "NS10: one line only: {}",
            env.lines.text()
        );
        assert!(
            env.lines.text().contains("restart"),
            "NS10: the line says to restart"
        );
        assert_eq!(
            env.owner.asked(),
            settled,
            "NS10: after the drift nobody asks again"
        );
        let now = up(&env.socket).await;
        let got = page(&now.client, PROBE).await;
        assert!(
            got.is_the_module(),
            "NS10: the door stays the module's: {got:?}"
        );
    });
}

/// NS11: `--sample` never asks the source.
pub(super) fn ns11(env: &Env) {
    block_on(async {
        tokio::time::sleep(env.every.while_waiting() * 10).await;
        assert_eq!(
            env.owner.asked().times(),
            0,
            "NS11: a sample never asks the source"
        );
    });
}
