//! The version handshake of the client (`connect_matching`): an old server is replaced, a matching one is left alone, a
//! failed replacement is a typed error. Unix: the old server is a child process (this test binary), ended by SIGTERM.
#![cfg(unix)]

mod reach_support;
mod typed_support;
use reach_support::at;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use fs_kernel_interfaces::common_capnp::blob;
use fs_rpc::{
    Expected, HandshakeError, connect, connect_matching, connect_matching_with, stop_server,
};

mod handshake_support;
use handshake_support::*;

#[test]
fn helper_old_server() {
    old_server_main();
}

#[test]
fn stop_server_reports_an_old_server_as_unsupported() {
    let _one = ONE_AT_A_TIME.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("old.sock");
    let mut child = spawn_old_server(&socket);
    let rt = runtime();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let e = stop_server(&at(&socket)).await.unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::Unsupported, "{e}");
    });
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn an_old_server_without_control_is_replaced() {
    let _one = ONE_AT_A_TIME.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("a.sock");
    let mut old = spawn_old_server(&socket);
    let rt = runtime();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let called = AtomicBool::new(false);
        let starter = || {
            called.store(true, Ordering::SeqCst);
            start_new(&socket, "0.0.3");
            Ok(())
        };
        let c = connect_matching::<blob::Client>(&at(&socket), &Expected::new("0.0.3"), &starter)
            .await
            .unwrap();
        assert!(called.load(Ordering::SeqCst));
        assert_eq!(seven(&c.client).await, 7);
        drop(c);
        stop_server(&at(&socket)).await.unwrap();
        wait_gone(&socket).await;
    });
    assert!(old.wait().unwrap().success() || old.try_wait().unwrap().is_some());
}

#[test]
fn a_matching_server_is_not_interrupted() {
    let _one = ONE_AT_A_TIME.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("m.sock");
    start_first(&socket, "0.0.3");
    let rt = runtime();
    tokio::task::LocalSet::new().block_on(&rt, async {
        // A first client, held open across the second one.
        let began = Instant::now();
        let first = loop {
            match connect::<blob::Client>(&at(&socket)).await {
                Ok(c) => break c,
                Err(e) => {
                    assert!(began.elapsed() < Duration::from_secs(10), "no server: {e}");
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            }
        };
        let never = || -> std::io::Result<()> { panic!("a matching server must not be restarted") };
        let c = connect_matching::<blob::Client>(&at(&socket), &Expected::new("0.0.3"), &never)
            .await
            .unwrap();
        assert_eq!(seven(&c.client).await, 7);
        assert_eq!(seven(&first.client).await, 7);
        drop((c, first));
        stop_server(&at(&socket)).await.unwrap();
        wait_gone(&socket).await;
    });
}

#[test]
fn a_server_of_another_version_is_stopped_by_request_and_replaced() {
    let _one = ONE_AT_A_TIME.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("v.sock");
    start_first(&socket, "0.0.2");
    let rt = runtime();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let starter = || {
            start_new(&socket, "0.0.3");
            Ok(())
        };
        let c = connect_matching_with::<blob::Client>(
            &at(&socket),
            &Expected::new("0.0.3"),
            &starter,
            fast(),
        )
        .await
        .unwrap();
        assert_eq!(seven(&c.client).await, 7);
        drop(c);
        stop_server(&at(&socket)).await.unwrap();
        wait_gone(&socket).await;
    });
}

#[test]
fn a_failed_start_is_a_typed_error() {
    let _one = ONE_AT_A_TIME.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("f.sock");
    let mut old = spawn_old_server(&socket);
    let rt = runtime();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let starter = || Err(std::io::Error::other("no executable"));
        let e = connect_matching::<blob::Client>(&at(&socket), &Expected::new("0.0.3"), &starter)
            .await
            .err()
            .unwrap();
        match &e {
            HandshakeError::CannotRestart { running, cause, .. } => {
                assert_eq!(running.as_ref().unwrap().protocol, 0);
                assert!(
                    matches!(&**cause, fs_rpc::RestartCause::NotStarted(_)),
                    "{cause:?}"
                );
                assert!(cause.to_string().contains("no executable"), "{cause}");
                let coded = fs_rpc::RpcError::from(&e);
                assert_eq!(coded.message_key(), "rpc-error-cannot-restart");
                assert_eq!(
                    coded.param("step").and_then(fs_rpc::Param::as_text),
                    Some("start")
                );
            }
            other => panic!("{other}"),
        }
        assert_ne!(e.to_string(), "");
    });
    // The old server was ended by SIGTERM before the start failed.
    assert!(old.wait().is_ok());
}

#[test]
fn a_replacement_that_is_still_wrong_is_a_mismatch() {
    let _one = ONE_AT_A_TIME.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("w.sock");
    start_first(&socket, "0.0.2");
    let rt = runtime();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let starter = || {
            start_new(&socket, "0.0.2");
            Ok(())
        };
        let e = connect_matching::<blob::Client>(&at(&socket), &Expected::new("0.0.3"), &starter)
            .await
            .err()
            .unwrap();
        match e {
            HandshakeError::ServerMismatch { running, expected } => {
                assert_eq!(running.version, "0.0.2");
                assert_eq!(expected.version, "0.0.3");
            }
            other => panic!("{other}"),
        }
        stop_server(&at(&socket)).await.unwrap();
        wait_gone(&socket).await;
    });
}

/// A link whose caller has no pid: the system did not tell the process of the server, so it cannot be found through the link.
struct NoPid(Box<dyn fs_kernel_way::Link>);

impl tokio::io::AsyncRead for NoPid {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut *self.0).poll_read(cx, buf)
    }
}

impl tokio::io::AsyncWrite for NoPid {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        std::pin::Pin::new(&mut *self.0).poll_write(cx, buf)
    }
    fn poll_flush(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut *self.0).poll_flush(cx)
    }
    fn poll_shutdown(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut *self.0).poll_shutdown(cx)
    }
}

impl fs_kernel_way::Link for NoPid {
    fn caller(&self) -> Result<fs_kernel_way::Caller, fs_kernel_way::CallerError> {
        let real = self.0.caller()?;
        Ok(fs_kernel_way::Caller::made_up(real.id(), None))
    }
}

/// A way that reaches `real` whatever address it is asked for and hands out links that say no pid, so the process of the server
/// cannot be found through it, while the way itself still reaches the old server.
struct Redirect {
    real: std::path::PathBuf,
}

impl fs_kernel_way::Way for Redirect {
    fn address(&self, _: &fs_kernel_types::ProviderName) -> Option<fs_kernel_way::WayAddress> {
        None
    }

    fn listen(
        &self,
        _: &fs_kernel_way::WayAddress,
    ) -> futures::future::LocalBoxFuture<'_, std::io::Result<Box<dyn fs_kernel_way::Listener>>>
    {
        Box::pin(async { Err(std::io::ErrorKind::Unsupported.into()) })
    }

    fn connect(
        &self,
        _: &fs_kernel_way::WayAddress,
    ) -> futures::future::LocalBoxFuture<'_, std::io::Result<Box<dyn fs_kernel_way::Link>>> {
        let real = at(&self.real);
        Box::pin(async move {
            Ok(Box::new(NoPid(real.connect().await?)) as Box<dyn fs_kernel_way::Link>)
        })
    }
}

/// An old server that cannot be ended by a request, whose process cannot be found, and that still answers: it is "too old to
/// stop", never "gone while we looked". Hand mutant (killed here): the check `reach.connect().is_err()` replaced by `true`.
#[test]
fn a_live_old_server_whose_process_is_not_found_is_too_old_to_stop() {
    let _one = ONE_AT_A_TIME.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("t.sock");
    let mut old = spawn_old_server(&socket);
    let long = dir.path().join("x".repeat(200)).join("t.sock");
    let reach = fs_rpc::Reach::named(
        std::sync::Arc::new(Redirect {
            real: socket.clone(),
        }),
        &long.to_string_lossy(),
    );
    let rt = runtime();
    tokio::task::LocalSet::new().block_on(&rt, async {
        let starter = || Err(std::io::Error::other("must not start"));
        let e = connect_matching::<blob::Client>(&reach, &Expected::new("0.0.3"), &starter)
            .await
            .err()
            .unwrap();
        match &e {
            HandshakeError::CannotRestart { cause, .. } => assert!(
                matches!(&**cause, fs_rpc::RestartCause::TooOldToStop),
                "{cause:?}"
            ),
            other => panic!("{other}"),
        }
    });
    old.kill().unwrap();
    old.wait().unwrap();
}

/// The OS way, except for its instances: `find` hands over an instance whose `end` answers `refuse()` and writes down what it was
/// asked to expect.
struct Faked {
    refuse: fn() -> fs_kernel_way::EndRefused,
    asked: std::sync::Arc<std::sync::Mutex<Vec<fs_kernel_way::ExpectedProgram>>>,
}

struct FakeInstance {
    refuse: fn() -> fs_kernel_way::EndRefused,
    asked: std::sync::Arc<std::sync::Mutex<Vec<fs_kernel_way::ExpectedProgram>>>,
}

impl fs_kernel_way::Instance for FakeInstance {
    fn number_for_report(&self) -> Option<u32> {
        Some(4242)
    }

    fn end(
        &self,
        expected: &fs_kernel_way::ExpectedProgram,
    ) -> Result<(), fs_kernel_way::EndRefused> {
        self.asked.lock().unwrap().push(expected.clone());
        Err((self.refuse)())
    }
}

impl fs_kernel_way::Instances for Faked {
    fn find(
        &self,
        _: &fs_kernel_way::WayAddress,
    ) -> futures::future::LocalBoxFuture<
        '_,
        std::io::Result<Option<Box<dyn fs_kernel_way::Instance>>>,
    > {
        let instance = FakeInstance {
            refuse: self.refuse,
            asked: self.asked.clone(),
        };
        Box::pin(async move { Ok(Some(Box::new(instance) as Box<dyn fs_kernel_way::Instance>)) })
    }
}

impl fs_kernel_way::Way for Faked {
    fn address(&self, p: &fs_kernel_types::ProviderName) -> Option<fs_kernel_way::WayAddress> {
        reach_support::os_way().address(p)
    }

    fn instances(&self) -> &dyn fs_kernel_way::Instances {
        self
    }

    fn listen(
        &self,
        at: &fs_kernel_way::WayAddress,
    ) -> futures::future::LocalBoxFuture<'_, std::io::Result<Box<dyn fs_kernel_way::Listener>>>
    {
        let at = at.clone();
        Box::pin(async move { reach_support::os_way().listen(&at).await })
    }

    fn connect(
        &self,
        at: &fs_kernel_way::WayAddress,
    ) -> futures::future::LocalBoxFuture<'_, std::io::Result<Box<dyn fs_kernel_way::Link>>> {
        let at = at.clone();
        Box::pin(async move { reach_support::os_way().connect(&at).await })
    }
}

/// The handshake ends an old server through the instance of its way, expecting only the user (the server is older than the wire that
/// names its program), and what the instance refuses decides: `Unknown` (the system cannot prove it) is "too old to stop" and
/// nothing is started; another user is a refusal to terminate that names the reason. Hand mutants (killed here): `Unknown` goes on
/// as if the server ended; the handshake asks for a program file it cannot know; the refusal text is lost.
fn refused_by(
    refuse: fn() -> fs_kernel_way::EndRefused,
) -> (HandshakeError, Vec<fs_kernel_way::ExpectedProgram>, bool) {
    use fs_kernel_way::Way as _;
    let _one = ONE_AT_A_TIME.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("i.sock");
    let mut old = spawn_old_server(&socket);
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let way = Faked {
        refuse,
        asked: asked.clone(),
    };
    let _ = way.instances();
    let reach = fs_rpc::Reach::named(std::sync::Arc::new(way), &socket.to_string_lossy());
    let was_started = AtomicBool::new(false);
    let rt = runtime();
    let error = tokio::task::LocalSet::new().block_on(&rt, async {
        let starter = || {
            was_started.store(true, Ordering::SeqCst);
            Err(std::io::Error::other("must not start"))
        };
        connect_matching::<blob::Client>(&reach, &Expected::new("0.0.3"), &starter)
            .await
            .err()
            .unwrap()
    });
    let alive = old.try_wait().unwrap().is_none();
    old.kill().unwrap();
    old.wait().unwrap();
    let seen = asked.lock().unwrap().clone();
    assert!(!was_started.load(Ordering::SeqCst), "a server was started");
    (error, seen, alive)
}

#[test]
fn an_instance_the_system_cannot_prove_is_too_old_to_stop_and_nothing_is_started() {
    let (error, asked, alive) = refused_by(|| fs_kernel_way::EndRefused::Unknown);
    let HandshakeError::CannotRestart { cause, .. } = &error else {
        panic!("{error}")
    };
    assert!(
        matches!(&**cause, fs_rpc::RestartCause::TooOldToStop),
        "{cause:?}"
    );
    assert_eq!(asked, [fs_kernel_way::ExpectedProgram::SameUserOnly]);
    assert!(alive, "the server was ended");
}

#[test]
fn an_instance_of_another_user_is_a_refusal_to_terminate_with_its_reason() {
    let (error, _, _) = refused_by(|| fs_kernel_way::EndRefused::OtherUser);
    let HandshakeError::CannotRestart { cause, .. } = &error else {
        panic!("{error}")
    };
    let fs_rpc::RestartCause::CannotTerminate { pid, source } = &**cause else {
        panic!("{cause:?}")
    };
    assert_eq!(*pid, Some(4242));
    assert!(source.to_string().contains("another user"), "{source}");
}
