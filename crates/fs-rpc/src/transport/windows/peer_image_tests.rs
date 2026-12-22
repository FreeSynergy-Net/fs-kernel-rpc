//! The image of the caller on a real pipe with a real child: proven at the accept, from the same handle as the pid.
//! Pattern: Test (the child is PowerShell, a program other than this test program).

use super::super::endpoint::{Accepted, Endpoint};
use super::super::peer::CallerSource;
use super::tests::unique;
use super::{Windows, bind_socket};

/// A real child (PowerShell, a program other than this test) opens the client end of the pipe and keeps it open.
struct PipeChild(std::process::Child);

impl PipeChild {
    fn connect_to(path: &std::path::Path) -> Self {
        let name = path.to_string_lossy().replace(r"\\.\pipe\", "");
        let script = format!(
            "$c = New-Object System.IO.Pipes.NamedPipeClientStream('.', '{name}', 'InOut'); $c.Connect(20000); Start-Sleep 30"
        );
        Self(
            std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                .spawn()
                .unwrap(),
        )
    }
}

impl Drop for PipeChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn is_powershell(image: &fs_kernel_trusted_path::ImagePath) -> bool {
    image
        .as_path()
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("powershell.exe"))
}

/// The image of the caller is the program file of the REAL child that opened the pipe (not this test program), proven at the accept.
#[tokio::test]
async fn the_caller_carries_the_image_of_a_proven_peer() {
    let path = unique("peer-image");
    let bound = bind_socket(&path).await.unwrap();
    let _child = PipeChild::connect_to(&path);
    let Accepted::Peer(served) = Windows::accept(&bound).await.unwrap() else {
        panic!("the child is this user");
    };
    let caller = served.caller().unwrap();
    let image = caller.peer_image().expect("a proven peer has an image");
    assert!(is_powershell(image), "{image:?}");
    assert!(!image.is_same_file_as(
        &fs_kernel_trusted_path::ImagePath::from_path(&std::env::current_exe().unwrap()).unwrap()
    ));
}

/// A process that began after the accept moment is not the peer: no pid and no image (refused by the bound, fail closed).
#[tokio::test]
async fn a_process_that_began_after_the_accept_has_no_image() {
    let path = unique("peer-late");
    let bound = bind_socket(&path).await.unwrap();
    let before_child = fs_kernel_trusted_path::ConnectedAt::now();
    let _child = PipeChild::connect_to(&path);
    let Accepted::Peer(served) = Windows::accept(&bound).await.unwrap() else {
        panic!("the child is this user");
    };
    // Judged against a moment from before the child began: the child cannot be that connection's peer.
    let caller = served.accepted_at(before_child).caller().unwrap();
    assert_eq!(caller.peer_image(), None);
    assert_eq!(caller.pid(), None);
}
