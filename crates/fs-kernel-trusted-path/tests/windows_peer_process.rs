//! The process on the other end of a real named pipe: the client end and the server end are this very test program, so
//! the id, the program file and the owner are known. Pattern: Test.
#![cfg(windows)]

use std::fs::{File, OpenOptions};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::ptr::null;

use fs_kernel_trusted_path::ConnectedAt;
use fs_kernel_trusted_path::windows::PeerProcess;
use fs_kernel_trusted_path::windows::sid::{Sid, my_owners};
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
use windows_sys::Win32::System::Pipes::{CreateNamedPipeW, PIPE_TYPE_BYTE, PIPE_WAIT};

/// A pipe with one server end and one client end, both in this process.
fn pipe_pair(tag: &str) -> (File, File) {
    let name = format!(
        r"\\.\pipe\fs-kernel-trusted-path-peerproc-{}-{tag}",
        std::process::id()
    );
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let server = unsafe {
        CreateNamedPipeW(
            wide.as_ptr(),
            PIPE_ACCESS_DUPLEX,
            PIPE_TYPE_BYTE | PIPE_WAIT,
            1,
            4096,
            4096,
            0,
            null(),
        )
    };
    assert_ne!(
        server,
        INVALID_HANDLE_VALUE,
        "{}",
        std::io::Error::last_os_error()
    );
    let server = unsafe { File::from_raw_handle(server) };
    let client = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&name)
        .unwrap();
    (server, client)
}

fn exe_name() -> String {
    std::env::current_exe()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_ascii_lowercase()
}

#[test]
fn the_client_of_a_pipe_is_known_by_id_program_file_and_owner() {
    let (server, _client) = pipe_pair("client");
    let peer = PeerProcess::of_client(&server).unwrap();
    assert_eq!(peer.pid().number(), std::process::id());
    assert_eq!(
        peer.image()
            .as_path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_ascii_lowercase(),
        exe_name()
    );
    let me = my_owners().unwrap().remove(0);
    assert!(peer.runs_as(&me));
    assert!(peer.owner().equals(&me));
}

#[test]
fn the_server_of_a_pipe_is_known_too_and_a_wrong_owner_is_refused() {
    let (_server, client) = pipe_pair("server");
    assert!(client.as_raw_handle() != INVALID_HANDLE_VALUE);
    let peer = PeerProcess::of_server(&client).unwrap();
    assert_eq!(peer.pid().number(), std::process::id());
    assert!(!peer.runs_as(&Sid::from_text("S-1-1-0").unwrap()));
    assert!(!peer.runs_as(&Sid::from_text("S-1-5-18").unwrap()));
}

#[test]
fn a_handle_that_is_no_pipe_gives_no_peer() {
    let file = tempfile::tempfile().unwrap();
    assert!(PeerProcess::of_client(&file).is_err());
    assert!(PeerProcess::of_server(&file).is_err());
}

#[test]
fn the_judge_only_variants_know_the_peer_too() {
    let (server, client) = pipe_pair("judge");
    let of_client = PeerProcess::of_client_to_judge(&server).unwrap();
    let of_server = PeerProcess::of_server_to_judge(&client).unwrap();
    assert_eq!(of_client.pid().number(), std::process::id());
    assert_eq!(of_server.pid().number(), std::process::id());
    assert!(of_client.runs_as(&my_owners().unwrap().remove(0)));
}

#[test]
fn a_real_pipe_peer_passes_the_proof() {
    let (server, _client) = pipe_pair("proof");
    assert!(PeerProcess::of_client(&server).is_ok());
}

#[test]
fn a_server_that_names_the_accept_moment_still_proves_a_real_client() {
    // The accept moment is taken when the connection is made; this process began long before it.
    let (server, _client) = pipe_pair("since");
    let accepted = ConnectedAt::now();
    let judged = PeerProcess::of_client_to_judge_since(&server, accepted).unwrap();
    assert_eq!(judged.pid().number(), std::process::id());
    assert!(PeerProcess::of_client_since(&server, accepted).is_ok());
}
