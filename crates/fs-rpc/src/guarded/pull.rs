//! The bytes a caller serves WITH a command, pulled by the door inside limits.
//!
//! Pattern: Protection Proxy - [`Limited`] stands between the module and the caller's `Blob` capability (the
//! [`PulledBlob`] port): size first, a ceiling before the first byte, every byte counted, a deadline on the whole pull.
//! Deviation: none. The proxy buffers nothing: a chunk goes from the caller to the module, never kept by the door.
//!
//! The source is a possibly hostile peer. Once it has failed, lied or run out of time the proxy is FUSED: every later call
//! answers the same refusal and the capability is not asked again. The time of the pull is read from the door's [`Clock`]
//! (never the system), so a test can stall a sender without sleeping; only the wire adapter [`ClientBlob`] puts a timer on a
//! call that never answers.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::cell::{Cell, RefCell};
use std::time::Duration;

use fs_kernel_interfaces::common_capnp::blob;
use fs_kernel_interfaces::module::kinds;
use fs_kernel_interfaces::module::{PulledBlob, PulledSize, Refusal};
use fs_kernel_types::Utc;

use super::wire::{NAME, bad_arguments};

use std::sync::Arc;

use crate::page::clamp_read;
use fs_kernel_types::Clock;

/// The most bytes ONE blob may have for the door, whatever a sheet declares (the floor of the door: no data lifts it).
pub const DOOR_BLOB_MAX_BYTES: u64 = 256 * 1024 * 1024;
/// The longest the door lets ONE pull take, whatever a sheet declares.
pub const DOOR_BLOB_MAX_TIME: Duration = Duration::from_secs(600);

/// Pattern: Value Object - what the door allows ONE pull: the ceiling in bytes and the time for the whole pull. They are
/// DOOR-WIDE: the host sets them on the door ([`Guarded::with_blob_limits`]) from its own data, held to the floors of the door. A
/// tighter ceiling of one blob field is NOT known to the door: the module enforces it on `PulledBlob::size` before it reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlobLimits {
    max_bytes: u64,
    deadline: Duration,
}

impl BlobLimits {
    /// The limits a sheet declares, checked against the floors of the door.
    ///
    /// # Errors
    /// `bad-arguments`: a limit of zero, a ceiling above [`DOOR_BLOB_MAX_BYTES`] or a deadline above [`DOOR_BLOB_MAX_TIME`]. A sheet
    /// that declares more is refused when it is read; the door never cuts it down quietly.
    pub fn new(max_bytes: u64, deadline: Duration) -> Result<Self, Refusal> {
        if max_bytes == 0 || max_bytes > DOOR_BLOB_MAX_BYTES {
            return Err(bad_arguments("the byte ceiling of a blob is out of bounds"));
        }
        if deadline.is_zero() || deadline > DOOR_BLOB_MAX_TIME {
            return Err(bad_arguments("the deadline of a blob is out of bounds"));
        }
        Ok(Self {
            max_bytes,
            deadline,
        })
    }

    /// The ceiling in bytes.
    #[must_use]
    pub fn max_bytes(&self) -> u64 {
        self.max_bytes
    }

    /// The time for the whole pull.
    #[must_use]
    pub fn deadline(&self) -> Duration {
        self.deadline
    }
}

enum Pull {
    Fresh,
    Open {
        size: PulledSize,
        started: Utc,
        delivered: u64,
        ended: bool,
    },
    Fused(Box<Refusal>),
}

/// Pattern: Protection Proxy - a [`PulledBlob`] held to [`BlobLimits`].
pub(super) struct Limited<S: PulledBlob> {
    source: S,
    limits: BlobLimits,
    clock: Arc<dyn Clock>,
    pull: RefCell<Pull>,
}

impl<S: PulledBlob> Limited<S> {
    pub(super) fn new(source: S, limits: BlobLimits, clock: Arc<dyn Clock>) -> Self {
        Self {
            source,
            limits,
            clock,
            pull: RefCell::new(Pull::Fresh),
        }
    }

    /// End the pull for good with `refusal`, which is also what every later call answers.
    fn fuse(&self, refusal: Refusal) -> Refusal {
        *self.pull.borrow_mut() = Pull::Fused(Box::new(refusal.clone()));
        refusal
    }

    fn rejected(&self, why: &str) -> Refusal {
        self.fuse(Refusal::saying(&kinds::REJECTED, why))
    }

    /// The pull took longer than it may.
    fn late(&self, started: Utc) -> Result<(), Refusal> {
        let spent =
            u64::try_from(self.clock.now().millis().saturating_sub(started.millis())).unwrap_or(0);
        if Duration::from_millis(spent) > self.limits.deadline {
            return Err(self.rejected("the blob took too long"));
        }
        Ok(())
    }

    fn fused(&self) -> Result<(), Refusal> {
        match &*self.pull.borrow() {
            Pull::Fused(refusal) => Err(Refusal::clone(refusal)),
            _ => Ok(()),
        }
    }
}

impl<S: PulledBlob> PulledBlob for Limited<S> {
    /// Asked of the capability ONCE; the answer is kept. A size above the ceiling ends the pull here, before a byte is read.
    async fn size(&self) -> Result<PulledSize, Refusal> {
        self.fused()?;
        if let Pull::Open { size, .. } = &*self.pull.borrow() {
            return Ok(size.clone());
        }
        let started = self.clock.now();
        let Ok(size) = self.source.size().await else {
            return Err(self.rejected("the blob has no size"));
        };
        if size.bytes > self.limits.max_bytes {
            return Err(self.fuse(Refusal::saying(&kinds::TOO_LARGE, "the blob is too large")));
        }
        self.late(started)?;
        *self.pull.borrow_mut() = Pull::Open {
            size: size.clone(),
            started,
            delivered: 0,
            ended: false,
        };
        Ok(size)
    }

    /// Every range is read ONCE: a range read again counts twice in `delivered` and ends as an overrun (`rejected` 422); a module
    /// that needs a second look keeps the bytes it has. Never more than the declared size is asked of the source, and never more than it was asked is taken from it. At the declared
    /// end ONE byte more is asked, once: a source that has it lied (`rejected` 422).
    async fn read(&self, offset: u64, length: u32) -> Result<Vec<u8>, Refusal> {
        let declared = self.size().await?.bytes;
        let Pull::Open { started, .. } = *self.pull.borrow() else {
            return Err(Refusal::forbidden("blob-not-open"));
        };
        self.late(started)?;
        let (probe, ask) = if offset >= declared {
            (true, 1)
        } else {
            let left = declared - offset;
            (
                false,
                u32::try_from(left)
                    .unwrap_or(u32::MAX)
                    .min(clamp_read(length)),
            )
        };
        if probe && matches!(&*self.pull.borrow(), Pull::Open { ended: true, .. }) {
            return Ok(Vec::new());
        }
        if ask == 0 {
            return Ok(Vec::new());
        }
        let at = if probe { declared } else { offset };
        let Ok(data) = self.source.read(at, ask).await else {
            return Err(self.rejected("the blob failed"));
        };
        if data.len() as u64 > u64::from(ask) {
            return Err(self.rejected("the blob answered more than it was asked"));
        }
        if probe {
            if !data.is_empty() {
                return Err(self.rejected("the blob is longer than it declared"));
            }
            if let Pull::Open { ended, .. } = &mut *self.pull.borrow_mut() {
                *ended = true;
            }
            self.late(started)?;
            return Ok(data);
        }
        let over = {
            let mut pull = self.pull.borrow_mut();
            let Pull::Open { delivered, .. } = &mut *pull else {
                return Err(Refusal::forbidden("blob-not-open"));
            };
            *delivered = delivered.saturating_add(data.len() as u64);
            *delivered > declared
        };
        if over {
            return Err(self.rejected("the blob delivered more than it declared"));
        }
        self.late(started)?;
        Ok(data)
    }
}

/// Pattern: Adapter - the `Blob` capability of the caller as a [`PulledBlob`]. A call that does not answer within the deadline of
/// the pull ends as `rejected` 422. ONE end instant for the whole pull (the one timer: at the wire, never in [`Limited`]), so
/// two calls that each fit the deadline but not together are refused too.
pub(super) struct ClientBlob {
    client: blob::Client,
    window: Duration,
    /// The ONE end instant of the pull, set at the first call; every call waits only for what is left of it.
    end: Cell<Option<tokio::time::Instant>>,
}

impl ClientBlob {
    pub(super) fn new(client: blob::Client, limits: &BlobLimits) -> Self {
        Self {
            client,
            window: limits.deadline(),
            end: Cell::new(None),
        }
    }

    /// The end instant of the whole pull (fixed by the first call).
    fn end(&self) -> tokio::time::Instant {
        if let Some(end) = self.end.get() {
            return end;
        }
        let end = tokio::time::Instant::now() + self.window;
        self.end.set(Some(end));
        end
    }
}

fn stalled() -> Refusal {
    Refusal::saying(&kinds::REJECTED, "the blob did not answer")
}

fn malformed() -> Refusal {
    Refusal::saying(&kinds::REJECTED, "the blob media type is malformed")
}

fn broken(_: capnp::Error) -> Refusal {
    Refusal::saying(&kinds::REJECTED, "the blob failed")
}

impl PulledBlob for ClientBlob {
    async fn size(&self) -> Result<PulledSize, Refusal> {
        let ask = self.client.size_request().send().promise;
        let answer = tokio::time::timeout_at(self.end(), ask)
            .await
            .map_err(|_| stalled())?
            .map_err(broken)?;
        let said = answer.get().map_err(broken)?;
        let claimed = said.get_media_type().map_err(broken)?;
        // A claim longer than any name is no claim (the service measures the type itself).
        let claimed = if claimed.len() > NAME.max {
            ""
        } else {
            claimed.to_str().map_err(|_| malformed())?
        };
        Ok(PulledSize::new(said.get_bytes(), claimed))
    }

    async fn read(&self, offset: u64, length: u32) -> Result<Vec<u8>, Refusal> {
        let mut req = self.client.read_request();
        req.get().set_offset(offset);
        req.get().set_length(length);
        let answer = tokio::time::timeout_at(self.end(), req.send().promise)
            .await
            .map_err(|_| stalled())?
            .map_err(broken)?;
        let data = answer.get().map_err(broken)?.get_data().map_err(broken)?;
        // Before the copy: a hostile answer up to the message limit is never copied.
        if data.len() as u64 > u64::from(length) {
            return Err(Refusal::saying(
                &kinds::REJECTED,
                "the blob answered more than it was asked",
            ));
        }
        Ok(data.to_vec())
    }
}
