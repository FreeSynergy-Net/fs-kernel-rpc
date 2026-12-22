//! Until the wire has `prove` and `redeem` (OE-2) NO proof is issued or redeemed over a socket, also not for a module
//! that proves a kind to its linked callers.
//!
//! Pattern: Test (a real Unix socket). The contract on the wire ends at `invokeWithBlob` (`@12`): a call past it is
//! `unimplemented`. When OE-2 appends the two methods, this test turns red and the peer check has to be there first.
#![cfg(unix)]
#![allow(clippy::field_reassign_with_default, clippy::unused_async_trait_impl)]

mod guarded_support;
mod reach_support;
mod typed_support;

use capnp::any_pointer;
use capnp::capability::FromClientHook;
use capnp::traits::HasTypeId;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_rpc::handled::ReadForms;
use fs_rpc::{Guarded, connect, serve_callers};
use guarded_support::client::{ports, run};
use guarded_support::{Notes, Rules};
use reach_support::at;

/// The first method id the wire does not have.
const PAST_THE_LAST: u16 = 13;

#[test]
fn a_socket_connection_has_no_method_for_a_proof() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("proofs.sock");
    run(async {
        let g = Guarded::new(Notes::new(Rules::default()), ports());
        let g = g.provable("Note", &ReadForms::new("rows@1", "one@1"));
        let socket = at(&path).listen().await.expect("bound");
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::task::spawn_local(serve_callers(socket, g, async {
            let _ = stopped.await;
        }));
        let there = connect::<form_source::Client>(&at(&path))
            .await
            .expect("there");
        there
            .client
            .hello_request()
            .send()
            .promise
            .await
            .expect("control: the contract is served");
        let raw: capnp::capability::Client =
            FromClientHook::new(there.client.client.hook.add_ref());
        for method in PAST_THE_LAST..PAST_THE_LAST + 4 {
            let call = raw.new_call::<any_pointer::Owned, any_pointer::Owned>(
                <form_source::Client as HasTypeId>::TYPE_ID,
                method,
                None,
            );
            let error = call.send().promise.await.err().expect("not served");
            assert_eq!(error.kind, capnp::ErrorKind::Unimplemented, "@{method}");
        }
        drop(there);
        let _ = stop.send(());
        server.await.expect("joined").expect("served");
    });
}
