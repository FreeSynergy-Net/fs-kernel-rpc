//! The rows NS5-NS11: the hand-over, the life of the service while it waits, and what it keeps.
//!
//! Pattern: Template Method steps (see `late_rows`).

use std::time::{Duration, Instant};

use fs_kernel_interfaces::owner::OwnerProblem;
use fs_rpc::ask_beat;

use super::OwnHello;
use super::calls::{Refused, client, hello, page, page_settled};
use super::rows::{NOT_SET_UP, UNAVAILABLE};
use super::running::{Running, WINDOW, block, until};
use super::scripted_owner::ScriptedOwner;
use crate::DoorStart;

/// The form the rows read after the hand-over (the first of the module's own; none: the empty name).
fn first<'a>(forms: &[&'a str]) -> &'a str {
    forms.first().copied().unwrap_or("")
}

/// Has the module's own door taken over? A page without the notice, or a refusal that is neither of the waiting ones.
async fn handed_over(running: &Running, form: &str) -> bool {
    let c = client(&running.socket).await;
    match page(&c.client, form).await {
        Ok(seen) => seen.notice.is_none(),
        Err(r) => r.problem != NOT_SET_UP && r.problem != UNAVAILABLE,
    }
}

/// NS5 and NS6.
pub(super) fn hand_over<S: DoorStart + Clone + Send + 'static>(
    start: &S,
    forms: &[&str],
    own: OwnHello<'_>,
) {
    let form = first(forms);
    let owner = ScriptedOwner::me_when_released();
    let running = Running::start(start, owner.clone(), &[]);
    block(async {
        // Made while the module waits (the source says `NoMe` until the row releases it: no count of asks to race with).
        let old = client(&running.socket).await;
        assert_eq!(
            page_settled(&old.client, form, UNAVAILABLE)
                .await
                .ok()
                .and_then(|s| s.notice)
                .map(|n| n.0)
                .as_deref(),
            Some("not-set-up-yet"),
            "NS5: the first connection meets the empty door"
        );
        owner.release();
        let mut done = false;
        let end = Instant::now() + Duration::from_secs(10);
        while !done {
            assert!(Instant::now() < end, "NS5: the hand-over never came");
            done = handed_over(&running, form).await;
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let new = client(&running.socket).await;
        let (level, provider) = hello(&new.client)
            .await
            .expect("NS5: the module's door answers hello");
        assert_eq!(
            (level, provider.as_str()),
            (own.level, own.provider),
            "NS5: not the module's own hello"
        );
        assert!(
            page(&new.client, form)
                .await
                .map_or_else(|r| r.problem != NOT_SET_UP, |s| s.notice.is_none()),
            "NS5"
        );
        // The old connection says: connect again.
        let again = hello(&old.client)
            .await
            .expect_err("NS6: an old connection is told");
        assert_eq!(again, Refused::new("disconnected", 0), "NS6");
    });
}

/// NS7: many windows without "me", the service lives and beats.
pub(super) fn never_exits<S: DoorStart + Clone + Send + 'static>(start: &S, forms: &[&str]) {
    let running = Running::start(
        start,
        ScriptedOwner::always(Err(OwnerProblem::NoMe {
            hint: "scripted".into(),
        })),
        &[],
    );
    block(async {
        let c = client(&running.socket).await;
        until("NS7", "20 asks", || running.owner.asked().0 >= 20).await;
        assert!(running.serving(), "NS7: the service ended");
        assert!(
            page(&c.client, first(forms)).await.is_ok(),
            "NS7: it still answers"
        );
        let pulse = ask_beat(
            &super::calls::reach_of(&running.socket),
            Duration::from_secs(2),
        )
        .await;
        assert!(pulse.is_ok(), "NS7: no heartbeat: {pulse:?}");
    });
}

/// NS8: a slow source never blocks a call.
pub(super) fn slow_source<S: DoorStart + Clone + Send + 'static>(start: &S, forms: &[&str]) {
    let owner = ScriptedOwner::always(Err(OwnerProblem::NoMe {
        hint: "scripted".into(),
    }))
    .slow(Duration::from_secs(1));
    let running = Running::start(start, owner, &[]);
    block(async {
        let c = client(&running.socket).await;
        until("NS8", "an ask under way", || running.owner.asked().0 >= 1).await;
        let began = Instant::now();
        let _ = page(&c.client, first(forms)).await;
        let took = began.elapsed();
        assert!(
            took < Duration::from_millis(200),
            "NS8: a call took {took:?} during an ask"
        );
    });
}

/// NS9: one ask in flight, at most one per window.
pub(super) fn one_ask_per_window<S: DoorStart + Clone + Send + 'static>(start: &S) {
    let owner = ScriptedOwner::always(Err(OwnerProblem::NoMe {
        hint: "scripted".into(),
    }));
    let running = Running::start(start, owner, &[]);
    block(async {
        let began = Instant::now();
        tokio::time::sleep(WINDOW * 15).await;
        let windows =
            u32::try_from(began.elapsed().as_millis() / WINDOW.as_millis()).unwrap_or(u32::MAX);
        let asked = running.owner.asked().0;
        assert!(
            asked <= windows + 1,
            "NS9: {asked} asks in {windows} windows"
        );
        assert_eq!(
            running.owner.most_at_once().0,
            1,
            "NS9: more than one ask at once"
        );
    });
}

/// NS10: a drift after the hand-over is logged once; the door stays the module's.
pub(super) fn kept_me<S: DoorStart + Clone + Send + 'static>(start: &S, forms: &[&str]) {
    let form = first(forms);
    let owner = ScriptedOwner::me_after(1)
        .then(Err(OwnerProblem::NoMe {
            hint: "scripted".into(),
        }))
        .then(Ok(ScriptedOwner::another_me()))
        .then(Ok(ScriptedOwner::me()));
    let running = Running::start(start, owner, &[]);
    block(async {
        until("NS10", "the drift line", || {
            running.log().contains("owner-changed")
        })
        .await;
        tokio::time::sleep(WINDOW * 10).await;
        let lines = running
            .log()
            .lines()
            .filter(|l| l.contains("owner-changed"))
            .count();
        assert_eq!(lines, 1, "NS10: {lines} drift lines");
        assert!(
            handed_over(&running, form).await,
            "NS10: the door is not the module's any more"
        );
    });
}

/// NS11: `--sample` never asks the source.
pub(super) fn sample_never_asks<S: DoorStart + Clone + Send + 'static>(start: &S) {
    let owner = ScriptedOwner::always(Ok(ScriptedOwner::me()));
    let running = Running::start(start, owner, &["--sample"]);
    block(async {
        tokio::time::sleep(WINDOW * 10).await;
        assert_eq!(
            running.owner.asked().0,
            0,
            "NS11: a sample asked the source"
        );
    });
}
