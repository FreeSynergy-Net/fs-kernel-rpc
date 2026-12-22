//! The rules of the notes module of the tests (owners, a cutoff, setters; every ask is recorded).
//!
//! Pattern: Test double (Spy + Fake) - split from `mod.rs` (300-line rule).
#![allow(dead_code, clippy::collapsible_if)]

use crate::typed_support::{no, yes};
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use fs_kernel_interfaces::decision::Decide;
use fs_kernel_interfaces::module::{
    Allowed, Ask, Context, Denied, HiddenReason, RightsRules, Verdict,
};
use fs_kernel_types::{PersonRef, Utc};
use fs_rpc::READ_COMMAND;

use super::{CREATE, SET};

/// One question the rules were asked.
#[derive(Clone, Debug)]
pub struct Asked {
    pub command: String,
    pub record: Option<String>,
    pub at: Utc,
    pub person: PersonRef,
    pub claimed_program: String,
}

#[derive(Clone, Default)]
pub struct Rules {
    pub owners: Arc<Mutex<HashMap<String, PersonRef>>>,
    pub asked: Arc<Mutex<Vec<Asked>>>,
    /// A rule "the right ends": a change at or after this time is refused (preparation of user 66).
    pub cutoff: Arc<Mutex<Option<Utc>>>,
    pub revert_ok: Arc<AtomicBool>,
    /// Persons who may run `note.set` on any record although they do not own it (a right to change, not to see).
    pub setters: Arc<Mutex<Vec<PersonRef>>>,
    /// Records the rules refuse `form.read` (the read right; any other record may be read).
    pub unreadable: Arc<Mutex<Vec<String>>>,
    /// Set: every ask is refused with this reason.
    pub refuse_all: Arc<Mutex<Option<String>>>,
    /// Set: every ask gets exactly this ruling (a nothing, a not-yet ...).
    pub ruling: Arc<Mutex<Option<Verdict>>>,
}

impl<'a> Decide<Ask<'a>> for Rules {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'a>) -> Verdict {
        self.asked.lock().unwrap().push(Asked {
            command: ask.command.into(),
            record: ask.record.map(Into::into),
            at: ask.at,
            person: ask.who.person().clone(),
            claimed_program: ask.who.claimed().program.clone(),
        });
        if let Some(ruling) = self.ruling.lock().unwrap().clone() {
            return ruling;
        }
        if let Some(reason) = self.refuse_all.lock().unwrap().as_deref() {
            return no(reason);
        }
        if let Some(cutoff) = *self.cutoff.lock().unwrap() {
            if ask.at >= cutoff {
                return no("right-ended");
            }
        }
        match ask.command {
            READ_COMMAND => match ask.record {
                Some(r) if self.unreadable.lock().unwrap().iter().any(|u| u == r) => no("no-read"),
                _ => yes(),
            },
            CREATE => yes(),
            SET if self.setters.lock().unwrap().contains(ask.who.person()) => yes(),
            "change.revert" if self.revert_ok.load(Ordering::SeqCst) => yes(),
            "change.revert" => no("no-revert"),
            _ => match ask
                .record
                .and_then(|r| self.owners.lock().unwrap().get(r).cloned())
            {
                Some(owner) if &owner == ask.who.person() => yes(),
                Some(_) => no("not-owner"),
                None => no("unknown-record"),
            },
        }
    }
}

impl RightsRules for Rules {
    fn hidden(&self, who: &Context, record: &str, field: &str) -> Option<HiddenReason> {
        // No record named: nothing is known to be hidden (the wrapper must not rely on this: it blanks the field itself).
        if record.is_empty() {
            return None;
        }
        let owners = self.owners.lock().unwrap();
        (field == "secret" && owners.get(record) != Some(who.person()))
            .then_some(HiddenReason::NoRight)
    }
}
