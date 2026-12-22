//! A golden capture of the wire: the exact bytes the door puts on the stream, compared with files that are checked in.
//!
//! Pattern: Test double (Spy) + Golden master - a `Tap` records both directions of an in-process stream; the bytes are cut into
//! the Cap'n Proto messages (the segment table says where one ends) and written as text, one hex line per message, so a review
//! can read a change. A move of the crate (a rename, a clock, a way) that does not change the wire leaves every file as it is.
//!
//! Determinism: the door runs on a single-threaded `LocalSet` over a `tokio::io::duplex`, with no clock and no random id in a
//! frame (the fixtures use fixed persons, fixed record ids and fixed times). Nothing is masked: a frame that varies would be a
//! finding, and the compare says so.
//!
//! Regenerate (by hand, never in CI): `FS_RPC_GOLDEN_WRITE=1 cargo test -p fs-rpc --test golden_wire`. The writer refuses to run
//! when the variable `CI` is set, so CI only ever compares.
#![allow(dead_code)]

mod frames;

use std::cell::RefCell;
use std::io;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};

use capnp::message::ReaderOptions;
use capnp_rpc::rpc_twoparty_capnp::Side;
use capnp_rpc::{RpcSystem, twoparty};
use fs_kernel_interfaces::formsource_capnp::form_source;
use tokio::io::{AsyncRead, AsyncWrite, DuplexStream, ReadBuf};
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};

/// What went over the stream, per direction.
#[derive(Default)]
pub struct Tapped {
    /// Client to server.
    pub sent: Vec<u8>,
    /// Server to client.
    pub received: Vec<u8>,
}

/// A stream that remembers what passes.
struct Tap {
    inner: DuplexStream,
    seen: Rc<RefCell<Tapped>>,
}

impl AsyncRead for Tap {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let polled = Pin::new(&mut self.inner).poll_read(cx, buf);
        if let Poll::Ready(Ok(())) = &polled {
            let fresh = buf.filled()[before..].to_vec();
            self.seen.borrow_mut().received.extend_from_slice(&fresh);
        }
        polled
    }
}

impl AsyncWrite for Tap {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        let polled = Pin::new(&mut self.inner).poll_write(cx, data);
        if let Poll::Ready(Ok(n)) = &polled {
            self.seen.borrow_mut().sent.extend_from_slice(&data[..*n]);
        }
        polled
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// One connection to a door, and the tap on its stream.
pub struct Wire {
    pub client: form_source::Client,
    seen: Rc<RefCell<Tapped>>,
}

/// Serve `bootstrap` (the capability a door gave for a caller) on one end of a stream, and connect the other end through a tap.
/// Must run on a `LocalSet`.
pub fn over_wire(bootstrap: capnp::capability::Client) -> Wire {
    let (near, far) = tokio::io::duplex(1 << 20);
    let (r, w) = tokio::io::split(far);
    let network = twoparty::VatNetwork::new(
        r.compat(),
        w.compat_write(),
        Side::Server,
        ReaderOptions::default(),
    );
    let server = RpcSystem::new(Box::new(network), Some(bootstrap));
    tokio::task::spawn_local(async move {
        let _ = server.await;
    });
    let seen = Rc::new(RefCell::new(Tapped::default()));
    let tap = Tap {
        inner: near,
        seen: seen.clone(),
    };
    let (r, w) = tokio::io::split(tap);
    let network = twoparty::VatNetwork::new(
        r.compat(),
        w.compat_write(),
        Side::Client,
        ReaderOptions::default(),
    );
    let mut rpc = RpcSystem::new(Box::new(network), None);
    let client: form_source::Client = rpc.bootstrap(Side::Server);
    tokio::task::spawn_local(async move {
        let _ = rpc.await;
    });
    Wire { client, seen }
}

impl Wire {
    /// Let everything under way arrive, then compare the capture with the file `name`, or write it (see the module doc).
    pub async fn matches_golden(&self, name: &str) {
        for _ in 0..200 {
            tokio::task::yield_now().await;
        }
        let tapped = self.seen.borrow();
        let text = frames::render(name, &tapped);
        frames::compare(name, &text);
    }

    /// As `matches_golden`, for a refusal: the last answer frame must carry exactly `reason` at its end, and a file named
    /// `refusal_forbidden_<reason>` must be that reason, so a name and its content cannot drift apart.
    pub async fn matches_refusal(&self, name: &str, reason: &str) {
        self.matches_golden(name).await;
        let shown = frames::last_reply_gloss(&self.seen.borrow());
        assert!(
            shown.ends_with(reason),
            "{name}: the answer frame says `{shown}`, not `{reason}`"
        );
        if let Some(word) = name.strip_prefix("refusal_forbidden_") {
            assert_eq!(
                word,
                reason.replace('-', "_"),
                "{name}: name and reason differ"
            );
        }
    }
}
