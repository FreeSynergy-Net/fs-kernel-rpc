//! A request to stop belongs to one run of one serving: the next run on the same `Stop` is not ended by it, and the
//! `Stop` of another serving in the same process never hears it.

mod reach_support;
mod typed_support;
use reach_support::at;
use std::time::{Duration, Instant};

use capnp_rpc::new_client;
use fs_kernel_interfaces::common_capnp::blob;
use fs_rpc::{ServerIdentity, Serving, Shared, run_until_signal_serving};

struct NoBlob;
impl blob::Server for NoBlob {}

fn run(path: &std::path::Path, serving: Serving) {
    run_until_signal_serving(&at(path), serving, || async move {
        let root: blob::Client = new_client(NoBlob);
        Ok(Shared(root.client))
    })
    .unwrap();
}

#[test]
fn a_stop_request_ends_one_run_and_not_the_next() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.sock");
    let serving = Serving::new(ServerIdentity::default());
    serving.stop.request();
    run(&path, serving.clone()); // ended by the request made before it
    let stop = serving.stop.clone();
    let later = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        stop.request();
    });
    let began = Instant::now();
    run(&path, serving);
    assert!(
        began.elapsed() >= Duration::from_millis(300),
        "the second run ended at once, by the request of the first"
    );
    later.join().unwrap();
}

#[test]
fn a_stop_request_never_ends_another_serving_of_the_process() {
    let dir = tempfile::tempdir().unwrap();
    let other = Serving::new(ServerIdentity::default());
    let one = Serving::new(ServerIdentity::default());
    let (stop_other, stop_one) = (other.stop.clone(), one.stop.clone());
    let path = dir.path().join("other.sock");
    let running = std::thread::spawn(move || run(&path, other));
    stop_one.request();
    run(&dir.path().join("one.sock"), one);
    std::thread::sleep(Duration::from_millis(300));
    assert!(!running.is_finished(), "ended by the stop of another one");
    stop_other.request();
    running.join().unwrap();
}
