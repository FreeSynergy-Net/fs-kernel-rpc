//! A program ends itself in order with the `Stop` of its serving, on every system.

mod reach_support;
mod typed_support;
use capnp_rpc::new_client;
use fs_kernel_interfaces::common_capnp::blob;
use fs_kernel_way::CompanionPart;
use fs_rpc::{ServerIdentity, Serving, Shared, run_until_signal_serving};
use reach_support::at;

struct NoBlob;
impl blob::Server for NoBlob {}

#[test]
fn a_request_to_stop_ends_the_serving_cleanly_even_when_it_came_before() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(30));
        eprintln!("watchdog: the test hangs");
        std::process::exit(101);
    });
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.sock");
    // Before the server runs: remembered.
    let serving = Serving::new(ServerIdentity::default());
    serving.stop.request();
    run_until_signal_serving(&at(&path), serving, || async move {
        let root: blob::Client = new_client(NoBlob);
        Ok(Shared(root.client))
    })
    .unwrap();
    assert!(!path.exists());
}

#[test]
fn a_file_of_the_socket_has_the_extension_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let reach = at(dir.path().join("x.sock"));
    for (part, word) in [(CompanionPart::Lease, "lease"), (CompanionPart::Log, "log")] {
        let file = std::path::PathBuf::from(reach.companion(part).expect("a place").text());
        assert_eq!(file.extension().and_then(|e| e.to_str()), Some(word));
        assert!(file.parent().is_some_and(std::path::Path::exists));
    }
}
