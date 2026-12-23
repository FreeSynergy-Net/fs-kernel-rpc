//! The Windows transport against real pipes: the rights, the check of both ends, a caller that hangs up, many callers at once.
//! Pattern: Test (a user that is somebody else cannot be made here, so the check is tried on processes that are not ours).

use std::os::windows::io::{AsRawHandle, RawHandle};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use windows_sys::Win32::Security::Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT};
use windows_sys::Win32::Security::{
    ACL, ACL_SIZE_INFORMATION, AclSizeInformation, DACL_SECURITY_INFORMATION, GetAclInformation,
};

use super::name::{companion_stem, encode, pipe_name};
use super::{accept, bind_socket, connect, prepare_data_dir};
use fs_kernel_trusted_path::windows::sid;
use fs_kernel_way::{Arrival, CallerError, CallerSource};

/// A handle that is no pipe.
struct NoPipe;

impl AsRawHandle for NoPipe {
    fn as_raw_handle(&self) -> RawHandle {
        INVALID_HANDLE_VALUE
    }
}

pub(super) fn unique(tag: &str) -> PathBuf {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    PathBuf::from(format!(
        r"\\.\pipe\freesynergy-test-{tag}-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::SeqCst)
    ))
}

#[test]
fn the_name_carries_the_sid_and_different_texts_never_meet() {
    let sid = sid::my_sid_text().unwrap();
    assert!(sid.starts_with("S-1-"));
    let a = pipe_name(&sid, std::path::Path::new("a b"));
    assert_ne!(a, pipe_name(&sid, std::path::Path::new("a_b")));
    assert_ne!(encode("A"), encode("a_"));
    assert_ne!(encode("Ab"), encode("ab"));
    let long = "x".repeat(400);
    assert!(encode(&long).len() <= 120);
    assert_ne!(encode(&long), encode(&format!("{long}y")));
    assert!(!companion_stem(&a).contains("pipe"));
}

#[test]
fn a_process_of_this_user_is_recognised_and_one_that_cannot_be_looked_at_is_not() {
    assert!(sid::process_is_me(std::process::id()));
    // 0 is the idle process, 4 the system: not this user.
    assert!(!sid::process_is_me(0));
    assert!(!sid::process_is_me(4));
}

#[tokio::test]
async fn the_pipe_is_open_to_this_user_alone_and_both_ends_check_the_other() {
    let path = unique("rights");
    let bound = bind_socket(&path).await.unwrap();
    // One entry in the list of rights: this user.
    let mut acl: *mut ACL = std::ptr::null_mut();
    let mut descriptor = std::ptr::null_mut();
    let handle = bound.next.lock().await.as_ref().unwrap().as_raw_handle();
    let code = unsafe {
        GetSecurityInfo(
            handle,
            SE_KERNEL_OBJECT,
            DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut acl,
            std::ptr::null_mut(),
            &raw mut descriptor,
        )
    };
    assert_eq!(code, 0);
    let mut size = ACL_SIZE_INFORMATION {
        AceCount: 0,
        AclBytesInUse: 0,
        AclBytesFree: 0,
    };
    let ok = unsafe {
        GetAclInformation(
            acl,
            (&raw mut size).cast(),
            u32::try_from(size_of::<ACL_SIZE_INFORMATION>()).unwrap(),
            AclSizeInformation,
        )
    };
    assert_ne!(ok, 0);
    assert_eq!(size.AceCount, 1);

    let (client, accepted) = tokio::join!(connect(&path), accept(&bound));
    let client = client.unwrap(); // the client found the server to be this user
    assert!(sid::server_is_me(&client));
    let Arrival::Peer(served) = accepted.unwrap() else {
        panic!("the caller is this user and must be served");
    };
    assert!(sid::client_is_me(&served));
}

#[tokio::test]
async fn a_caller_that_hangs_up_before_the_accept_does_not_end_the_server() {
    let path = unique("hangup");
    let bound = bind_socket(&path).await.unwrap();
    // Connects and hangs up before anybody accepted.
    drop(connect(&path).await.unwrap());
    // Skipped, or taken as a connection that is closed already: what matters is that it is no error that ends the server.
    let first = accept(&bound).await;
    assert!(first.is_ok(), "{:?}", first.err());
    // The next caller is served, on a new instance.
    let (client, accepted) = tokio::join!(connect(&path), accept(&bound));
    let mut client = client.unwrap();
    let Arrival::Peer(mut served) = accepted.unwrap() else {
        panic!("not served after a caller hung up");
    };
    client.write_all(b"x").await.unwrap();
    let mut byte = [0_u8; 1];
    served.read_exact(&mut byte).await.unwrap();
    assert_eq!(&byte, b"x");
}

#[tokio::test]
async fn many_callers_at_once_all_find_an_instance() {
    let path = unique("many");
    let bound = bind_socket(&path).await.unwrap();
    let clients = async {
        let all = (0..24).map(|_| connect(&path));
        futures::future::join_all(all).await
    };
    let accepting = async {
        let mut served = Vec::new();
        while served.len() < 24 {
            if let Arrival::Peer(s) = accept(&bound).await.unwrap() {
                served.push(s);
            }
        }
        served
    };
    let (results, served) = tokio::join!(clients, accepting);
    assert!(
        results.iter().all(Result::is_ok),
        "{:?}",
        results
            .iter()
            .filter_map(|c| c.as_ref().err())
            .collect::<Vec<_>>()
    );
    assert_eq!(served.len(), 24);
}

#[tokio::test]
async fn a_second_start_on_the_same_name_is_refused() {
    let path = unique("twice");
    let _first = bind_socket(&path).await.unwrap();
    let error = bind_socket(&path).await.err().unwrap();
    assert_eq!(error.kind(), std::io::ErrorKind::AddrInUse);
}

#[test]
fn the_data_folder_is_made_private_and_comes_back_without_the_prefix_of_the_long_form() {
    let dir = std::env::temp_dir().join(format!("fs-interfaces-data-{}", std::process::id()));
    let made = prepare_data_dir(&dir).unwrap();
    assert!(!made.to_string_lossy().starts_with(r"\\?\"));
    // Again, now that it exists: still ours.
    prepare_data_dir(&dir).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Windows counterpart of the Unix peer-credential tests: the caller of a real pipe is this user, by SID; the name is the
/// account name the system gives for that SID (or `None`), never a made-up one (the passwd lookup of Unix does not exist here).
#[tokio::test]
async fn the_caller_of_a_pipe_is_this_user_by_sid_with_the_account_name_of_the_system() {
    let path = unique("caller");
    let bound = bind_socket(&path).await.unwrap();
    let (client, accepted) = tokio::join!(connect(&path), accept(&bound));
    let _client = client.unwrap();
    let Arrival::Peer(served) = accepted.unwrap() else {
        panic!("the caller is this user and must be served");
    };
    let caller = served.caller().unwrap();
    assert_eq!(caller.id(), sid::my_sid_text().unwrap());
    assert!(caller.id().starts_with("S-1-"));
    assert_eq!(caller.name().map(str::to_owned), sid::my_account_name());
    if let Some(name) = caller.name() {
        assert!(
            !name.is_empty() && !name.contains('\\'),
            "name {name:?} is not a bare account name"
        );
    }
    // Asked again for the next connection, the answer is the same user.
    let (client2, accepted2) = tokio::join!(connect(&path), accept(&bound));
    let _client2 = client2.unwrap();
    let Arrival::Peer(served2) = accepted2.unwrap() else {
        panic!("second caller must be served");
    };
    assert_eq!(served2.caller().unwrap().id(), caller.id());
}

/// The system cannot tell who is on a handle that is no pipe: the answer is the error with its code, never a made-up user.
#[test]
fn a_handle_the_system_cannot_ask_gives_the_credentials_error_not_a_default_user() {
    let err = sid::client_caller(&NoPipe).unwrap_err();
    let err = CallerError::Credentials(err);
    assert_eq!(err.code(), "caller-credentials");
}

/// The two checks of the heartbeat (production values) are not "always yes": a handle that is no pipe is nobody's friend.
#[test]
fn the_checks_of_the_heartbeat_say_no_for_a_handle_that_is_no_pipe() {
    assert!(!super::beat::CLIENT_IS_ME(INVALID_HANDLE_VALUE));
    assert!(!super::beat::SERVER_IS_ME(INVALID_HANDLE_VALUE));
}

/// Ends the server of the pipe at `path` through its instance handle, expecting the program file `exe`.
async fn end_at(
    path: &std::path::Path,
    exe: &std::path::Path,
) -> Result<(), fs_kernel_way::EndRefused> {
    use fs_kernel_way::{ExpectedProgram, Instances as _};

    let at = fs_kernel_way::WayAddress::of_way(path.to_string_lossy());
    let instance = super::WindowsWay
        .find(&at)
        .await
        .expect("a server answers")
        .expect("an instance");
    instance.end(&ExpectedProgram::ProgramFile(exe.to_owned()))
}

#[tokio::test]
async fn the_server_is_never_ended_when_it_is_this_process_or_another_program() {
    use fs_kernel_way::EndRefused;

    // One pipe per try: a pipe instance that a client has used and left is not offered to the next client.
    let (path, other_path, empty_path) = (unique("end"), unique("end-other"), unique("end-none"));
    let _bound = bind_socket(&path).await.unwrap();
    let _bound_other = bind_socket(&other_path).await.unwrap();
    let _bound_none = bind_socket(&empty_path).await.unwrap();
    let me = std::env::current_exe().unwrap();
    // The server of the pipe is this very process: even with the right owner and program file it is not ended.
    assert!(matches!(
        end_at(&path, &me).await,
        Err(EndRefused::ThisProcess)
    ));
    // Another program file than the server runs: refused before anything else (and this test is still here to see it).
    let other = std::path::Path::new(r"C:\Windows\System32\ping.exe");
    assert!(matches!(
        end_at(&other_path, other).await,
        Err(EndRefused::OtherProgram)
    ));
    // A refused end is refused again on the second call (the handle is consumed by the first; "ended already" would be a lie).
    {
        use fs_kernel_way::{ExpectedProgram, Instances as _};
        let twice = unique("end-twice");
        let _bound_twice = bind_socket(&twice).await.unwrap();
        let at = fs_kernel_way::WayAddress::of_way(twice.to_string_lossy());
        let instance = super::WindowsWay.find(&at).await.unwrap().unwrap();
        let expect = ExpectedProgram::ProgramFile(other.to_owned());
        assert!(matches!(
            instance.end(&expect),
            Err(EndRefused::OtherProgram)
        ));
        assert!(matches!(
            instance.end(&expect),
            Err(EndRefused::OtherProgram)
        ));
    }
    // Nothing named: no program to expect.
    assert!(matches!(
        end_at(&empty_path, std::path::Path::new("")).await,
        Err(EndRefused::System(_))
    ));
}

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
