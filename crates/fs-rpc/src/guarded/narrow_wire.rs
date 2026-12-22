//! The wire method `narrowToAi`: a NEW connection of the same module, bound to the narrowed (AI) seat of this one.
//!
//! Pattern: Proxy (protection) with attenuation - the new [`Conn`] holds the seat [`Ports::narrow_to_ai`] made; the one that was
//! asked keeps its own seat, so nothing is swapped. A narrowed `Conn` has no call that leads to a wider seat: its seat is
//! fixed when it is made, and narrowing from an AI seat only gives the same name again.
//! Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::rc::Rc;

use fs_kernel_interfaces::module::{ModuleCore, Refusal};

use super::ai::AiName;
use super::conn_state::Conn;
use super::exits::leaving;
use super::wire::{NAME, bad_arguments};

impl<M: ModuleCore> Conn<M> {
    /// The connection of the AI `name`, narrowed from this one.
    ///
    /// # Errors
    /// `bad-arguments` 400: `name` is no name of an AI. `forbidden` 403 `no-person`: this connection has no seat.
    /// `forbidden` 403 `not-narrowed`: the seat may not be narrowed (a run, a module seat, another AI), or the switch is off,
    /// STOP KI is pulled, or the profile `seat.ai.reader` does not exist; one answer for all of them.
    pub(super) async fn narrowed(&self, name: &str) -> Result<Self, Refusal> {
        NAME.admit(name.len())?;
        let name = AiName::parse(name).map_err(|_| bad_arguments("not the name of an AI"))?;
        let seat = self
            .seat
            .as_deref()
            .ok_or_else(|| leaving(Refusal::forbidden("no-person")))?;
        let caller = seat
            .caller
            .as_ref()
            .ok_or_else(|| leaving(Refusal::forbidden("not-narrowed")))?;
        let narrowed = self
            .ports
            .narrow_to_ai(caller, seat, name)
            .await
            .ok_or_else(|| leaving(Refusal::forbidden("not-narrowed")))?;
        Ok(Self {
            core: self.core.clone(),
            hub: self.hub.clone(),
            clock: self.clock.clone(),
            seat: Some(Rc::new(narrowed)),
            ports: self.ports.clone(),
            forms: self.forms.clone(),
            cursors: self.cursors.clone(),
            reads: self.reads.clone(),
            blob_limits: self.blob_limits,
        })
    }
}
