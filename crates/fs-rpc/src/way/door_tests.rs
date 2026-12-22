//! The door's floor over ANY listener of a way: a link is served only when the door reads an own-user caller from it, whatever the
//! listener said; and the real Unix way listens, connects and names its caller.
//!
//! Pattern: Test (a scripted listener hands over made-up links; the Unix rows use a real socket in a private folder). Hand mutants
//! are listed on the rows; B2 of Advisor1: a listener that hands over a FOREIGN peer must not get it served.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use capnp::capability::Client;
use capnp_rpc::new_client;
use fs_kernel_interfaces::tasks_capnp::tasks;
use futures::future::LocalBoxFuture;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

use crate::serve_idle::{ServeOptions, accept_loop};
use crate::transport::{PerConnection, bootstrap_for, own_user_id};
use fs_kernel_way::{Arrival, Link, Listener};
use fs_kernel_way::{Caller, CallerError};

/// A link that says it is `id` (or nobody, when `id` is `None`).
struct Told(Option<String>);

impl AsyncRead for Told {
    fn poll_read(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        _: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}
impl AsyncWrite for Told {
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
impl Link for Told {
    fn caller(&self) -> Result<Caller, CallerError> {
        match &self.0 {
            Some(id) => Ok(Caller::made_up(id.clone(), None)),
            None => Err(CallerError::Credentials(io::Error::other("no credentials"))),
        }
    }
}

/// A listener that hands over the scripted links, one per accept, then waits for ever.
struct Scripted(RefCell<VecDeque<Told>>);

impl Listener for Scripted {
    fn accept(&self) -> LocalBoxFuture<'_, io::Result<Arrival<Box<dyn Link>>>> {
        Box::pin(async move {
            let next = self.0.borrow_mut().pop_front();
            match next {
                Some(link) => Ok(Arrival::Peer(Box::new(link) as Box<dyn Link>)),
                None => std::future::pending().await,
            }
        })
    }
}

#[derive(Default)]
struct Log {
    built: usize,
    refused: Vec<&'static str>,
}

struct Nothing;
impl tasks::Server for Nothing {}

impl PerConnection for Log {
    fn bootstrap(&mut self, _: &Caller) -> Client {
        self.built += 1;
        let root: tasks::Client = new_client(Nothing);
        root.client
    }
    fn refused(&mut self, why: &CallerError) {
        self.refused.push(why.code());
    }
}

/// Serve the scripted links through the door and report what the program was asked.
fn served(links: Vec<Told>) -> Log {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let listener = Scripted(RefCell::new(links.into()));
        let mut per = Log::default();
        accept_loop(
            &listener,
            |link| bootstrap_for(link, &mut per),
            tokio::time::sleep(Duration::from_millis(100)),
            ServeOptions::default(),
        )
        .await
        .unwrap();
        per
    })
}

/// B2: the listener hands over a FOREIGN peer and the door still drops it, with a refusal and no capability built. Hand mutant
/// (killed here): `bootstrap_for` trusts the listener and builds for any caller.
#[test]
fn a_foreign_peer_handed_over_by_the_listener_is_dropped_by_the_door() {
    let log = served(vec![Told(Some("4000000001".into()))]);
    assert_eq!(log.built, 0, "a capability was built for another user");
    assert_eq!(log.refused, ["caller-credentials"]);
}

/// A link that cannot say who it is is dropped too (hand mutant: a default caller stands in for the missing one).
#[test]
fn a_link_that_cannot_name_its_caller_is_dropped_by_the_door() {
    let log = served(vec![Told(None)]);
    assert_eq!(log.built, 0);
    assert_eq!(log.refused, ["caller-credentials"]);
}

/// The control: the same door serves a link of this user, so the rows above fail only because of the caller.
#[test]
fn a_link_of_this_user_is_served_by_the_door() {
    let Some(me) = own_user_id() else { return };
    let log = served(vec![Told(Some(me))]);
    assert_eq!(log.built, 1);
    assert_eq!(log.refused.len(), 0);
}

#[cfg(unix)]
mod unix {
    //! The real Unix way over a private folder.

    use std::io;

    use crate::transport::{UnixWay, own_user_id};
    use fs_kernel_way::{Arrival, Way, WayAddress};

    fn run<F: std::future::Future>(f: F) -> F::Output {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        tokio::task::LocalSet::new().block_on(&rt, f)
    }

    /// m6: a second listen at a taken address refuses with `AddrInUse` and leaves the first listener and its socket alone.
    /// Then a client reaches the FIRST listener, and the link names this user (the way reads `SO_PEERCRED`).
    #[test]
    fn a_second_listen_leaves_the_first_and_a_connected_link_names_this_user() {
        let dir = tempfile::tempdir().unwrap();
        let at = WayAddress::of_way(dir.path().join("w.sock").to_string_lossy());
        run(async {
            let way = UnixWay;
            let first = way.listen(&at).await.expect("the first listen");
            let Err(second) = way.listen(&at).await else {
                panic!("a second listen took the place of a live server")
            };
            assert_eq!(second.kind(), io::ErrorKind::AddrInUse);
            let client = way.connect(&at).await.expect("the first listener answers");
            let Arrival::Peer(server) = first.accept().await.expect("an arrival") else {
                panic!("a peer of this user came")
            };
            let caller = server.caller().expect("the caller of a socket is read");
            assert_eq!(Some(caller.id().to_owned()), own_user_id());
            drop((client, server));
        });
    }

    #[test]
    fn nothing_listens_and_connect_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let at = WayAddress::of_way(dir.path().join("none.sock").to_string_lossy());
        run(async {
            assert!(UnixWay.connect(&at).await.is_err());
        });
    }
}

#[cfg(windows)]
mod windows {
    //! The real named-pipe way (W1 of Advisor1 and Advisor2): the door serves nobody if the SID text of the caller it reads from a
    //! pipe differs in form from the SID text of this process (`own_user_id`), so the row compares the two on a real pipe.

    use std::io;

    use fs_kernel_trusted_path::windows::sid;

    use crate::transport::{WindowsWay, own_user_id};
    use fs_kernel_way::{Arrival, Way, WayAddress};

    fn run<F: std::future::Future>(f: F) -> F::Output {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        tokio::task::LocalSet::new().block_on(&rt, f)
    }

    /// A second listen at a taken name refuses with `AddrInUse` and leaves the first alone; both ends of a real pipe say who is on
    /// the other end, and the text is the SID text of this process, character for character (what `bootstrap_for` compares).
    #[test]
    fn both_ends_of_a_real_pipe_name_this_user_by_the_text_the_door_compares() {
        let name = format!(r"\\.\pipe\freesynergy-test-way-{}", std::process::id());
        run(async {
            let way = WindowsWay;
            let at = WayAddress::of_way(name);
            let first = way.listen(&at).await.expect("the first listen");
            let Err(second) = way.listen(&at).await else {
                panic!("a second listen took the name of a live server")
            };
            assert_eq!(second.kind(), io::ErrorKind::AddrInUse);
            let (outbound, arrival) = tokio::join!(way.connect(&at), first.accept());
            let outbound = outbound.expect("the first listener answers");
            let Arrival::Peer(inbound) = arrival.expect("an arrival") else {
                panic!("a peer of this user came")
            };
            let me = sid::me()
                .expect("this process has a user")
                .user
                .text()
                .expect("a SID text");
            let from_client = inbound.caller().expect("the caller of a pipe is read");
            assert_eq!(
                from_client.id(),
                me,
                "the door compares this text with own_user_id"
            );
            assert_eq!(own_user_id().as_deref(), Some(me.as_str()));
            let from_server = outbound.caller().expect("the server of a pipe is read");
            assert_eq!(
                from_server.id(),
                me,
                "the client sees this user as the server"
            );
        });
    }
}
