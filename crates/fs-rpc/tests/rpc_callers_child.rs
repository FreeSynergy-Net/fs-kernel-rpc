//! The pid is the one of the PEER, measured by the kernel: a client in a child process (this very test binary, started again)
//! connects to the server of this process; the server must see the child's pid, not its own.
//! Pattern: Mutant-proof (a server that answers its own pid fails here, the same-process tests cannot tell).
#![cfg(unix)]

mod callers_support;
mod reach_support;
mod typed_support;

use callers_support::{Server, call_as};

const SOCKET: &str = "FS_RPC_CALLERS_CHILD_SOCKET";

#[test]
fn the_pid_is_the_one_of_the_client_process() {
    if let Some(path) = std::env::var_os(SOCKET) {
        // Child mode: only the client side.
        call_as(std::path::Path::new(&path), "child");
        return;
    }
    let server = Server::start();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "the_pid_is_the_one_of_the_client_process"])
        .env(SOCKET, &server.path)
        .spawn()
        .unwrap();
    let child_pid = child.id();
    assert!(child.wait().unwrap().success());
    let seen = server.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    assert_ne!(child_pid, std::process::id());
    assert_eq!(seen[0].0.pid(), Some(child_pid));
}
