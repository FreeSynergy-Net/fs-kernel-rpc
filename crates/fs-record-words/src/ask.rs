//! Asking the rules of a kind: the facts are built here, by the word, and nowhere else.
//!
//! Pattern: Interpreter over facts - a rule is a [`ConditionSpec`] of the kind; the facts are what the word read (`stored`), what
//! the checked edit would make (`proposed`) and what the stamp says about the sender. They never mix, and nothing a caller wrote
//! reaches them (an argument named `about.` is refused earlier). The rule is asked through a bus that refuses everything.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, Value, kinds};
use fs_kernel_interfaces::object::{Answer, FACT_ANCHOR, FACT_SENDER_KIND, Stamped, field_fact};

use crate::anchor;
use crate::bus::NoBus;
use crate::word_key::WordKey;
use crate::{Fields, ResolvedKind, Stored};

/// The facts of one state: every field of the description, `""` for a field with no value (so "present" says no, not open).
fn state(kind: &ResolvedKind, of: &str, fields: &Fields) -> Vec<Value> {
    kind.description()
        .fields
        .iter()
        .map(|field| {
            let text = fields
                .get(&field.name)
                .map(|v| v.join(","))
                .unwrap_or_default();
            Value::new(&field_fact(of, &field.name), &text)
        })
        .collect()
}

/// Ask every rule of `word`; the first that does not say `Yes` refuses with its text object (`Open` counts as `No`).
pub(crate) async fn ask(
    kind: &ResolvedKind,
    word: &WordKey,
    stored: Option<&Stored>,
    proposed: Option<&Fields>,
    sent: &Stamped,
) -> Result<(), Refusal> {
    let mut rules = kind.rules_for(word).peekable();
    if rules.peek().is_none() {
        return Ok(());
    }
    let mut facts = Vec::new();
    if let Some(stored) = stored {
        facts.extend(state(kind, "stored", &stored.fields));
        facts.push(Value::new(
            FACT_ANCHOR,
            if stored.anchor { "yes" } else { "no" },
        ));
        facts.extend(anchor::facts(kind, stored));
    }
    if let Some(proposed) = proposed {
        facts.extend(state(kind, "proposed", proposed));
    }
    facts.push(Value::new(
        FACT_SENDER_KIND,
        if sent.who().in_person() {
            "person"
        } else {
            "other"
        },
    ));
    for rule in rules {
        let bound = rule.spec.about(&facts)?;
        let maker = kind
            .makers()
            .get(rule.spec.kind.as_str())
            .ok_or_else(|| Refusal::saying(&kinds::BAD_ARGUMENTS, "unknown-part"))?;
        let condition = maker.make(&bound, kind.makers())?;
        if condition.fulfilled(&NoBus, sent.at()).await != Answer::Yes {
            return Err(Refusal::saying(&kinds::FORBIDDEN, &rule.says));
        }
    }
    Ok(())
}
