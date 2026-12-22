//! The `sees` step of a write (OE-4b): the DOOR shows every object a `sees` parameter names, a module never does.
//!
//! Pattern: Template Method step in two phases - first everything that uses nothing up (the call is complete and
//! unambiguous, own records are read, the proofs for the others are there), then the redeems. Deviation: "own kind" and
//! "kind of another module" are a closed pair, told apart in this one place.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::{ModuleCore, Refusal, Sees, Value};
use fs_kernel_interfaces::object::{
    Command, ObjectRef, PROVABLE, Proven, Sight, Stamped, not_shown,
};
use fs_kernel_types::{CheckedName as _, KindName};

use super::super::conn_state::Conn;
use super::super::own_words::own_words;
use super::super::{READ_COMMAND, Seat};
use super::receive::shown;

/// Pattern: Value Object - the proofs that came BESIDE an invocation. They are never part of it: nothing that is stamped,
/// and so nothing a module can store, log or replay, holds one.
pub(in super::super) struct Beside(Command);

impl Beside {
    /// The proofs of a command of a linked link.
    pub(in super::super) fn of(proofs: Vec<Proven>) -> Self {
        // A command that is only the carrier: `Command::proof_for` is the ONE rule how a proof is picked.
        let mut carrier = carrier();
        carrier.proofs = proofs;
        Self(carrier)
    }

    /// No proofs: a socket carries none (until OE-2).
    pub(in super::super) fn nothing() -> Self {
        Self::of(Vec::new())
    }
}

/// A command that only carries proofs: it names a command of the wrapper itself (it is never sent, stamped or read for
/// anything but its proofs).
fn carrier() -> Command {
    let facts = own_words()
        .get(READ_COMMAND)
        .expect("the wrapper declares its own read word");
    Command::new(facts.kind.clone(), &facts.activity, &facts.key)
}

/// The (kind, record) the call names for `fact`; `None` = the parameter has no value, so there is nothing to see.
///
/// `not-shown`: a value without a kind; or the parameter or its kind given twice - the module could read another one
/// than the door showed.
fn named<'a>(args: &'a [Value], fact: &Sees) -> Result<Option<(&'a str, &'a str)>, Refusal> {
    let all = |name: &str| {
        let of = args.iter().filter(|a| a.path == name);
        of.map(|a| a.text.as_str()).collect::<Vec<_>>()
    };
    let records = all(&fact.param);
    if records.iter().all(|record| record.is_empty()) {
        return Ok(None);
    }
    match (records.as_slice(), all(&fact.kind_in).as_slice()) {
        (&[record], &[kind]) if !kind.is_empty() => Ok(Some((kind, record))),
        _ => Err(not_shown()),
    }
}

impl<M: ModuleCore> Conn<M> {
    /// Is `kind` one of this module's own: it proves it, or a command of it is for it.
    fn own_kind(&self, kind: &str) -> bool {
        let declared = self.core.declared();
        self.forms.borrow().contains_key(kind)
            || declared
                .keys()
                .filter_map(|key| declared.get(key))
                .any(|facts| facts.kind.as_str() == kind)
    }

    /// The LAST step before `apply`, after profile and rules let the command through. A record of an own kind is asked at
    /// the own read door and takes no proof; a record of another module takes the proof named for its parameter, redeemed
    /// at the owner of the KIND, for the actor and person of the seat. No proof is redeemed before every parameter passed
    /// what uses nothing up.
    ///
    /// # Errors
    /// `not-shown`: not shown, whatever the reason; `bad-arguments` 400: more proofs than a command carries, or two for
    /// one parameter.
    pub(in super::super) async fn show(
        &self,
        seat: &Seat,
        stamped: &Stamped,
        sees: &[Sees],
        beside: &Beside,
    ) -> Result<(), Refusal> {
        let (cx, at) = (stamped.who(), stamped.at());
        let mut others = Vec::new();
        for fact in sees {
            let Some((kind, record)) = named(&stamped.command().what.args, fact)? else {
                continue;
            };
            // A kind that is no kind name names nothing the door could show.
            let kind = KindName::parse(kind).map_err(|_| not_shown())?;
            let form = self.forms.borrow().get(kind.as_str()).cloned();
            if let Some(form) = form {
                self.read_door(cx, &kind, form, record, at).await?;
                continue;
            }
            // An own kind without a record form has no read door; it is never asked of anyone else. A run has no proofs.
            if self.own_kind(kind.as_str()) || seat.run().is_some() {
                return Err(not_shown());
            }
            beside.0.proof_for(&fact.param)?;
            let sight =
                Sight::new(&ObjectRef::new(kind, record), PROVABLE[0]).map_err(|_| not_shown())?;
            others.push((fact.param.as_str(), sight));
        }
        for (param, sight) in others {
            let owners = self.ports.owners.as_ref();
            let (actor, person) = (cx.actor(), cx.person().clone());
            shown(owners, &beside.0, param, sight, actor, person).await?;
        }
        Ok(())
    }
}
