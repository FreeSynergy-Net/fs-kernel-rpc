//! Rows A1-A10 of the AI seat (card MCP-1, M1c): the seat the door makes when a connection NARROWS itself to an AI, held to the
//! standing profile `seat.ai.reader`, asked at step (2b) and at the read path.
//!
//! Pattern: Test double (Fake) - ports over a fixed person, the profile from shipped data (`AiReaderProfile`), the switch and
//! STOP KI as cells the test flips; the module is the recording notes module of `guarded_support`.
//! Counter-proofs (mutants, run by hand once): no gate at the call (A7b), a write let through for a listed key (A3), the
//! default marks of secrets that drop nothing (A9).

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::object::ProfileRef;
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::Utc;

use super::ai_seat_support::*;
use super::guarded_support::CREATE;
use super::guarded_support::client::{ALICE, run};
use super::{AiName, AiReaderProfile, NoPermits, Ports, Shipped};
use fs_kernel_way::Caller;

#[test]
fn a1_a_narrowed_connection_is_a_bot_of_the_connections_person_in_no_run() {
    run(async {
        let (_, seat) = ai_seat(&Host::on()).await;
        let cx = seat.context();
        assert_eq!(cx.actor(), Actor::Bot);
        assert!(!cx.in_person());
        assert_eq!(cx.person(), &person(ALICE));
        // The stamp carries the standing profile (the reserved name, which no run of a caller can carry); no module seat.
        assert_eq!(cx.run().map(ProfileRef::name), Some(super::AI_READER));
        assert!(cx.module_seat().is_none());
        assert_eq!(seat.ai().map(AiName::as_str), Some("claude-strategy"));
    });
}

#[test]
fn a2_narrowing_only_removes_rights() {
    run(async {
        let host = Host::on();
        let ports = host.ports();
        let (mine, seat) = ai_seat(&host).await;
        // Narrowing again to the same name stays narrowed; to another name is refused (no way to be somebody else).
        assert!(mine.narrow_to_ai(&caller(), &seat, name()).await.is_some());
        let other = AiName::parse("other").expect("a name");
        assert!(mine.narrow_to_ai(&caller(), &seat, other).await.is_none());
        // A seat of a module or of a run holds other rights: it never narrows into an AI seat.
        let module = ports
            .seat_attested(
                &caller(),
                None,
                Some(super::Attested::Module(
                    fs_kernel_types::CheckedName::parse("group").expect("a name"),
                )),
            )
            .expect("a module seat");
        assert!(
            ports
                .narrow_to_ai(&caller(), &module, name())
                .await
                .is_none()
        );
    });
}

#[test]
fn a3_a_write_word_is_refused_whatever_the_profile_lists() {
    run(async {
        let (ports, seat) = ai_seat(&Host::on()).await;
        for key in [WRITE, CREATE] {
            assert_eq!(detail(asked(&ports, &seat, key).await), "ai-read-only");
        }
        // The words of the wrapper that are no read: watch, revert, start a run.
        for key in ["change.watch", "change.revert", "run.start"] {
            let no = ports.clears(&seat, key, Utc::from_millis(0)).await;
            assert_eq!(detail(no), "ai-read-only", "{key}");
        }
    });
}

#[test]
fn a4_a_people_only_word_is_refused() {
    run(async {
        let (ports, seat) = ai_seat(&Host::on()).await;
        assert_eq!(detail(asked(&ports, &seat, SEAL).await), "human-only");
    });
}

#[test]
fn a5_an_unlisted_word_is_refused_and_a_listed_read_answers() {
    run(async {
        let (ports, seat) = ai_seat(&Host::on()).await;
        let no = detail(asked(&ports, &seat, UNLISTED).await);
        assert!(no.contains("seat.ai.reader"), "{no}");
        let listed = asked(&ports, &seat, LIST).await;
        assert!(listed.is_ok(), "{listed:?}");
        // `form.read` opens every form of the module: it is no word of an AI seat, and the shipped list of this test lists it on purpose.
        let read = ports.clears(&seat, "form.read", Utc::from_millis(0)).await;
        assert_eq!(detail(read), "ai-read-only");
    });
}

#[test]
fn a6_a_missing_profile_gives_no_seat() {
    run(async {
        let ports = Ports::new(
            |_: &Caller| Actor::Person,
            super::FixedPerson(person(ALICE)),
        )
        .with_ai_switch(|| true)
        .with_stop_ki(|| false);
        let person = ports.seat(&caller(), None).expect("a person seat");
        assert!(
            ports
                .narrow_to_ai(&caller(), &person, name())
                .await
                .is_none()
        );
    });
}

#[test]
fn a7_the_switch_off_or_stop_ki_gives_no_seat_at_once() {
    run(async {
        let host = Host::on();
        let (ports, seat) = ai_seat(&host).await;
        let person = ports.seat(&caller(), None).expect("a person seat");
        assert!(asked(&ports, &seat, LIST).await.is_ok());
        // STOP KI pulled: the seat that exists is refused at its next call, and no new one is made.
        host.stop_ki.set(true);
        assert_eq!(detail(asked(&ports, &seat, LIST).await), "ai-off");
        assert!(
            ports
                .narrow_to_ai(&caller(), &person, name())
                .await
                .is_none()
        );
        assert!(
            ports
                .seat_attested(&caller(), None, Some(super::Attested::Ai(name())))
                .is_none()
        );
        host.stop_ki.set(false);
        assert!(asked(&ports, &seat, LIST).await.is_ok());
        // The switch off: the same.
        host.mcp_on.set(false);
        assert_eq!(detail(asked(&ports, &seat, LIST).await), "ai-off");
        assert!(
            ports
                .narrow_to_ai(&caller(), &person, name())
                .await
                .is_none()
        );
        // Nobody wired a switch: off (fail closed).
        let bare = Ports::new(|_: &Caller| Actor::Person, super::FixedPerson(person_of()));
        assert!(
            bare.seat_attested(&caller(), None, Some(super::Attested::Ai(name())))
                .is_none()
        );
    });
}

/// The floors of `fs.mcp.enabled` (the door keeps only the VALUE; the key name is the owner's data): each default is closed ON ITS
/// OWN, so no other closed floor hides a default that turned open. Everything else is wired open (a profile, the switch or STOP
/// KI as the case needs), and the one default left alone must still give no seat. Hand mutants: `AiOff::on` answers `true`,
/// `Ports::new` starts with a switch that is on (row 1); STOP KI defaults to free (row 2).
fn open_ports() -> Ports {
    Ports::new(
        |_: &Caller| Actor::Person,
        super::FixedPerson(person(ALICE)),
    )
    .with_permits(Shipped(
        NoPermits,
        AiReaderProfile::from_lines(SHIPPED).expect("a list"),
    ))
}

async fn seat_made(ports: &Ports) -> bool {
    let person = ports.seat(&caller(), None).expect("a person seat");
    ports
        .narrow_to_ai(&caller(), &person, name())
        .await
        .is_some()
}

#[test]
fn a8_the_switch_defaults_to_no_even_when_everything_else_is_open() {
    use super::{AiOff, AiSwitch};
    assert!(!AiOff.on(), "the default switch is off");
    run(async {
        // A profile, STOP KI free, but nobody wired the switch: no seat.
        assert!(!seat_made(&open_ports().with_stop_ki(|| false)).await);
        // Control: the same with the switch wired ON gives the seat (the row can fail only because of the switch).
        assert!(seat_made(&open_ports().with_stop_ki(|| false).with_ai_switch(|| true)).await);
    });
}

#[test]
fn a9_stop_ki_defaults_to_pulled_even_when_the_switch_says_yes() {
    run(async {
        // A profile and the switch ON, but nobody said STOP KI is free: pulled, no seat.
        assert!(!seat_made(&open_ports().with_ai_switch(|| true)).await);
    });
}
