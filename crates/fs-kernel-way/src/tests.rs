//! Rows of the way port (additive step a): the traits are object safe, the Null way refuses everything, an address is only what
//! its way made. The OS ways run the same rows when they implement the traits (step b).
//!
//! Pattern: Test (a fake way proves the shape; the Null Object is checked against it).

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use fs_kernel_types::{CheckedName as _, ProviderName};
use futures::future::LocalBoxFuture;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

use crate::{Arrival, CompanionPart, EndRefused, Link, Listener, NullWay, Way, WayAddress};
use crate::{Caller, CallerError};

/// A link that cannot say who it is: the door must drop it (checked in step b), here only that the error travels.
struct Nameless;
impl AsyncRead for Nameless {
    fn poll_read(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        _: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}
impl AsyncWrite for Nameless {
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, b: &[u8]) -> Poll<io::Result<usize>> {
        Poll::Ready(Ok(b.len()))
    }
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}
impl Link for Nameless {
    fn caller(&self) -> Result<Caller, CallerError> {
        Err(CallerError::Credentials(io::Error::other("no credentials")))
    }
}

struct Fake;
struct FakeListener;
impl Listener for FakeListener {
    fn accept(&self) -> LocalBoxFuture<'_, io::Result<Arrival<Box<dyn Link>>>> {
        Box::pin(std::future::ready(Ok(Arrival::Peer(
            Box::new(Nameless) as Box<dyn Link>
        ))))
    }
}
impl Way for Fake {
    fn address(&self, program: &ProviderName) -> Option<WayAddress> {
        Some(WayAddress::of_way(format!("fake:{program}")))
    }
    fn listen(&self, _: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Listener>>> {
        Box::pin(std::future::ready(Ok(
            Box::new(FakeListener) as Box<dyn Listener>
        )))
    }
    fn connect(&self, _: &WayAddress) -> LocalBoxFuture<'_, io::Result<Box<dyn Link>>> {
        Box::pin(std::future::ready(Ok(Box::new(Nameless) as Box<dyn Link>)))
    }
}

#[test]
fn a_way_is_object_safe_and_a_link_that_cannot_name_its_caller_says_so() {
    let way: Box<dyn Way> = Box::new(Fake);
    let at = way
        .address(&ProviderName::parse("notes").unwrap())
        .expect("an address");
    assert_eq!(at.text(), "fake:notes");
    futures::executor::block_on(async {
        let listener = way.listen(&at).await.expect("a listener");
        let Ok(Arrival::Peer(link)) = listener.accept().await else {
            panic!("a peer came")
        };
        let Err(error) = link.caller() else {
            panic!("no caller can be read from a nameless link")
        };
        assert_eq!(error.code(), "caller-credentials");
    });
}

#[test]
fn the_null_way_has_no_address_and_refuses_every_listen_and_connect() {
    let way: &dyn Way = &NullWay;
    assert_eq!(way.address(&ProviderName::parse("notes").unwrap()), None);
    let at = WayAddress::of_way("anywhere");
    futures::executor::block_on(async {
        for refused in [
            way.listen(&at).await.err().expect("listen is refused"),
            way.connect(&at).await.err().expect("connect is refused"),
        ] {
            assert_eq!(refused.kind(), io::ErrorKind::Unsupported);
            assert!(refused.to_string().contains("way-unsupported"), "{refused}");
        }
    });
}

/// The second place of a server is made by the way from a closed word: the default appends the word to the address, one place per
/// word, never the work address, and the Null way has none. Hand mutants (killed here): the default answers the work place; two
/// words give one place (`Lease` maps to the beat place); the null way answers a place.
#[test]
fn the_second_place_is_made_by_the_way_from_a_closed_word_and_the_null_way_has_none() {
    let at = WayAddress::of_way("/run/u/p.sock");
    let way: &dyn Way = &Fake;
    let place = |part| way.companion(&at, part).expect("a place");
    assert_eq!(place(CompanionPart::Beat).text(), "/run/u/p.sock.beat");
    assert_eq!(place(CompanionPart::Lease).text(), "/run/u/p.sock.lease");
    assert_eq!(place(CompanionPart::Log).text(), "/run/u/p.sock.log");
    assert_ne!(place(CompanionPart::Beat), place(CompanionPart::Lease));
    assert_ne!(place(CompanionPart::Lease), place(CompanionPart::Log));
    assert_ne!(place(CompanionPart::Beat), at);
    for part in [
        CompanionPart::Beat,
        CompanionPart::Lease,
        CompanionPart::Log,
    ] {
        assert_eq!((&NullWay as &dyn Way).companion(&at, part), None);
    }
}

/// A way with no instances finds none (so nothing is ended), and a system with no stop request says `Unsupported`. Hand mutants
/// (killed here): the null instances claim an instance; the null stop signal registers.
#[test]
fn a_way_without_instances_finds_none_and_without_a_stop_request_says_unsupported() {
    let way: &dyn Way = &NullWay;
    let at = WayAddress::of_way("/run/u/p.sock");
    let found = futures::executor::block_on(way.instances().find(&at)).expect("no error");
    assert!(found.is_none());
    let Err(refused) = way.stop_signal().register() else {
        panic!("the null way has a stop request")
    };
    assert_eq!(refused.kind(), io::ErrorKind::Unsupported);
}

/// The reasons an instance is not ended each say so in words (no empty text), and `Unknown` is not the system's error.
#[test]
fn every_refusal_to_end_an_instance_says_why() {
    for refused in [
        EndRefused::Unknown,
        EndRefused::OtherUser,
        EndRefused::OtherProgram,
        EndRefused::ThisProcess,
        EndRefused::System(io::Error::other("x")),
    ] {
        assert_ne!(refused.to_string(), "");
    }
}
