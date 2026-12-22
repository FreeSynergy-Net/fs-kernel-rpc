//! What clears a `page` for a seat: `form.read` for everyone but an AI seat; for an AI seat the read word of the form's KIND.
//!
//! Pattern: Strategy by seat (one place picks the word asked; the steps after it are the same for every seat).
//! Deviation: none. An AI seat is never cleared by `form.read`, which would open EVERY form of the module; a form of no
//! readable kind is refused `ai-read-only`.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::{ModuleCore, Refusal};
use fs_kernel_types::{CheckedName as _, Utc};

use super::conn_state::Conn;
use super::{Ports, READ_COMMAND};

impl<M: ModuleCore> Conn<M> {
    /// Step (2b) of a read of `form`: `form.read` on a seat that is no AI; on an AI seat the profile must list a read word
    /// (`get`, `list` or `search`) of the kind whose forms (`Guarded::readable`) include `form`.
    ///
    /// # Errors
    /// `ai-read-only` (`forbidden`): the form belongs to no readable kind. `forbidden`: no word of the kind clears.
    pub(super) async fn read_clears(&self, form: &str, at: Utc) -> Result<(), Refusal> {
        let Some(seat) = self.seat.as_deref() else {
            return self.seat_clears(READ_COMMAND, at).await;
        };
        if seat.ai().is_none() {
            return self.seat_clears(READ_COMMAND, at).await;
        }
        let words = self.words_of_form(form);
        if words.is_empty() {
            return Err(Refusal::forbidden("ai-read-only"));
        }
        self.any_word_clears(&self.ports, seat, &words, at).await
    }

    /// The `(kind, functions)` of the read words that read `form`: the list form answers `list` and `search`, the record form `get`.
    fn words_of_form(&self, form: &str) -> Vec<(String, &'static str)> {
        let mut words = Vec::new();
        for (kind, forms) in self.reads.borrow().iter() {
            if forms.list == form {
                words.push((kind.clone(), "list"));
                words.push((kind.clone(), "search"));
            }
            if forms.record == form {
                words.push((kind.clone(), "get"));
            }
        }
        words
    }

    async fn any_word_clears(
        &self,
        ports: &Ports,
        seat: &super::Seat,
        words: &[(String, &'static str)],
        at: Utc,
    ) -> Result<(), Refusal> {
        let declared = self.core.declared();
        let mut last = Refusal::forbidden("ai-read-only");
        for key in declared.keys() {
            let Some(facts) = declared.get(key) else {
                continue;
            };
            let wanted = words.iter().any(|(kind, function)| {
                facts.kind.as_str() == kind && facts.reads.as_deref() == Some(function)
            });
            if !wanted {
                continue;
            }
            match ports.clears_declared(seat, declared, key, at).await {
                Ok(()) => return Ok(()),
                Err(no) => last = no,
            }
        }
        Err(last)
    }
}
