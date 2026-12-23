//! What the caller of an accepted pipe connection carries: the pid of its process and the moment of the accept.
//! Pattern: Test (the client is this very process).

use super::tests::unique;
use super::{accept, bind_socket, connect};
use fs_kernel_way::{Arrival, CallerSource};

#[tokio::test]
async fn the_caller_of_a_pipe_carries_the_pid_of_its_process_as_information() {
    let path = unique("pid");
    let bound = bind_socket(&path).await.unwrap();
    let client = connect(&path).await.unwrap();
    let Arrival::Peer(served) = accept(&bound).await.unwrap() else {
        panic!("the client is this user");
    };
    let caller = served.caller().unwrap();
    assert_eq!(caller.pid(), Some(std::process::id()));
    drop(client);
}

#[tokio::test]
async fn an_accepted_connection_carries_the_moment_it_was_accepted() {
    let path = unique("accept-moment");
    let bound = bind_socket(&path).await.unwrap();
    let before = fs_kernel_trusted_path::ConnectedAt::now();
    let client = connect(&path).await.unwrap();
    let Arrival::Peer(served) = accept(&bound).await.unwrap() else {
        panic!("the client is this user");
    };
    let after = fs_kernel_trusted_path::ConnectedAt::now();
    let at = served.connected_at();
    assert!(
        before <= at && at <= after,
        "{before:?} <= {at:?} <= {after:?}"
    );
    // The caller of the connection carries it on, and this very process (older than the accept) is still its proven pid.
    let caller = served.caller().unwrap();
    assert_eq!(caller.connected_at(), Some(at));
    assert_eq!(caller.pid(), Some(std::process::id()));
    drop(client);
}
