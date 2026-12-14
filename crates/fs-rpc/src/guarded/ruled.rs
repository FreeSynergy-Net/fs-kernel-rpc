//! The ONE place a ruling of the rights rules becomes a pass.
//!
//! Pattern: Facade - the door tells the rules what is asked and gets a yes or a refusal; it never reads a ruling itself.
//! Deviation: none; fail-closed, only [`Ruling::granted`] lets a call pass: a no, a nothing and a not-yet all stop it, and a
//! not-yet never waits.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::decision::Ruling;
use fs_kernel_interfaces::module::{Allowed, Ask, Refusal, RightsRules, Verdict};

/// The yes of `rules` for `ask`, or the refusal that stops the call. The only use of `granted()` in the door.
pub(super) fn grant(rules: &dyn RightsRules, ask: &Ask<'_>) -> Result<Allowed, Refusal> {
    let ruling = rules.decide(ask);
    ruling.clone().granted().ok_or_else(|| stop(&ruling))
}

/// Whether `rules` say yes to `ask`; every other answer is a no here.
pub(super) fn passes(rules: &dyn RightsRules, ask: &Ask<'_>) -> bool {
    grant(rules, ask).is_ok()
}

/// The refusal for a ruling that did not pass. Never a pass: every arm is a refusal.
fn stop(ruling: &Verdict) -> Refusal {
    match ruling {
        Ruling::No(denied) => Refusal::of(denied),
        Ruling::NotYet(pending) => Refusal::not_yet(pending),
        // A nothing is a rule without a say: nothing is allowed. A yes cannot reach here.
        Ruling::Nothing | Ruling::Yes(_) => Refusal::forbidden("denied"),
    }
}
