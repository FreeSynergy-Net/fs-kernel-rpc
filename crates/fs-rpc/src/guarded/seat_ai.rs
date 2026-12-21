//! Narrowing a connection to an AI seat.
//!
//! Pattern: Factory Method ([`Ports::narrow_to_ai`], one more way to make a [`Seat`], one-way: it only removes rights).
//! Deviation: none; split from `seat.rs` (300-line rule).

use fs_kernel_interfaces::object::ProfileRef;

use super::ai::{AI_READER, AiName};
use super::attested::Attested;
use super::ports::{AllBots, Ports};
use super::seat::Seat;
use crate::transport::Caller;

impl Ports {
    /// NARROW the connection of `from` to the AI `name`: the seat of a bot standing for the PERSON of the connection (never more than that person's own seat), held to the standing profile
    /// `seat.ai.reader` (read at every call, from data). Narrowing only removes rights, so the way is one-way:
    /// - `from` must be a plain connection (no run, no module seat, no standing) or an AI seat of the SAME name; any other is
    ///   `None` (a seat with other rights is never turned into this one, and one AI never becomes another);
    /// - `None` as well when the switch is off, STOP KI is pulled, `caller` has no known person, or the profile does not exist
    ///   (the store has no `seat.ai.reader`).
    ///
    /// There is no call that turns an AI seat back into another seat.
    pub async fn narrow_to_ai(&self, caller: &Caller, from: &Seat, name: AiName) -> Option<Seat> {
        let plain =
            from.run.is_none() && from.standing.is_none() && from.context().module_seat().is_none();
        if !(plain || from.ai.as_ref() == Some(&name)) {
            return None;
        }
        let profile = ProfileRef::named(AI_READER).ok()?;
        self.permits.permit(&profile).await.ok()?;
        self.seat_asking(&AllBots, caller, None, Some(Attested::Ai(name)))
    }
}
