//! Rows of the way port (additive step a): the traits are object safe, the Null way refuses everything, an address is only what
//! its way made. The OS ways run the same rows when they implement the traits (step b).
//!
//! Pattern: Test (a fake way proves the shape; the Null Object is checked against it).

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use fs_types::{CheckedName as _, ProviderName};
use futures::future::LocalBoxFuture;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

use super::{Arrival, Link, Listener, NullWay, Way, WayAddress};
use crate::transport::{Caller, CallerError};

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
