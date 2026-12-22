//! The caller's side of `invokeWithBlob` for the rows of `guarded_blob.rs`: a served `Blob` that counts what is asked of it.
//!
//! Pattern: Test double (Spy + Fake) - the capability the caller serves; a lying or stalling sender is a field away.
#![allow(
    dead_code,
    clippy::unused_async_trait_impl,
    clippy::must_use_candidate,
    clippy::missing_panics_doc
)]

use std::cell::Cell;
use std::rc::Rc;

use fs_kernel_interfaces::common_capnp::blob;
use fs_kernel_interfaces::formsource_capnp::form_source;

/// How often the door asked, shared between the served capability and the test.
#[derive(Default)]
pub struct Asked {
    pub sizes: Cell<u32>,
    pub reads: Cell<u32>,
    pub clock_ms: std::sync::Arc<std::sync::atomic::AtomicI64>,
}

/// The bytes a caller serves.
pub struct Served {
    pub data: Vec<u8>,
    /// What `size` says; `None` = the real length.
    pub says: Option<u64>,
    /// A sender that ignores the asked length and answers everything from the offset.
    pub greedy: bool,
    /// Every read moves the fake clock by this much (a sender that trickles).
    pub tick_ms: i64,
    /// Every answer takes this long (tokio time; use with `start_paused`).
    pub delay_ms: u64,
    pub asked: Rc<Asked>,
}

impl Served {
    pub fn of(data: &[u8]) -> (Self, Rc<Asked>) {
        let asked = Rc::new(Asked::default());
        let served = Self {
            data: data.to_vec(),
            says: None,
            greedy: false,
            tick_ms: 0,
            delay_ms: 0,
            asked: asked.clone(),
        };
        (served, asked)
    }
}

impl blob::Server for Served {
    async fn size(
        self: Rc<Self>,
        _: blob::SizeParams,
        mut results: blob::SizeResults,
    ) -> Result<(), capnp::Error> {
        self.asked.sizes.set(self.asked.sizes.get() + 1);
        tokio::time::sleep(std::time::Duration::from_millis(self.delay_ms)).await;
        let mut out = results.get();
        out.set_bytes(self.says.unwrap_or(self.data.len() as u64));
        out.set_media_type("text/plain");
        Ok(())
    }

    async fn read(
        self: Rc<Self>,
        params: blob::ReadParams,
        mut results: blob::ReadResults,
    ) -> Result<(), capnp::Error> {
        self.asked.reads.set(self.asked.reads.get() + 1);
        tokio::time::sleep(std::time::Duration::from_millis(self.delay_ms)).await;
        self.asked
            .clock_ms
            .fetch_add(self.tick_ms, std::sync::atomic::Ordering::SeqCst);
        let p = params.get()?;
        let start = usize::try_from(p.get_offset())
            .unwrap_or(usize::MAX)
            .min(self.data.len());
        let end = if self.greedy {
            self.data.len()
        } else {
            start
                .saturating_add(p.get_length() as usize)
                .min(self.data.len())
        };
        results.get().set_data(&self.data[start..end]);
        Ok(())
    }
}

/// What `invokeWithBlob` answered.
#[derive(Debug)]
pub struct Sent {
    pub failed: bool,
    pub kind: String,
    pub status: u16,
}

/// `invokeWithBlob` of `command` (no record, no arguments) with `served` as the source.
pub async fn send(c: &form_source::Client, command: &str, served: Served) -> Sent {
    let mut req = c.invoke_with_blob_request();
    req.get().set_command(command);
    req.get().set_source(capnp_rpc::new_client(served));
    let r = req
        .send()
        .promise
        .await
        .expect("invokeWithBlob is answered, a refusal is in the answer");
    let a = r.get().unwrap();
    let p = a.get_problem().unwrap();
    Sent {
        failed: a.get_failed(),
        kind: p.get_type().unwrap().to_string().unwrap(),
        status: p.get_status(),
    }
}
