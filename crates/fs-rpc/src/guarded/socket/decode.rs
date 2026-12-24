//! The answers of a neighbour, read off the wire and cut to what a read link gives.
//!
//! Pattern: Adapter - Cap'n Proto to the contract's values, the client side of `wire.rs`. A page is read as
//! `published.rs` cuts it for a linked neighbour: no command key, no count.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use capnp::ErrorKind;
use fs_kernel_interfaces::formsource_capnp::{
    HiddenReason as WireReason, form_source, node, record_view,
};
use fs_kernel_interfaces::module::{
    AnsweredType, HiddenField, HiddenReason, Notice, Page, RecordView, Refusal, RevisionToken,
    Value, kinds,
};
use fs_kernel_interfaces::object::{Keyed as _, Node, TreeAsk};

use crate::problem::Problem;
use fs_kernel_types::CheckedName as _;

/// The connection itself is lost: the peer went away (`Disconnected`), or capnp reports a transport failure that is not a refusal
/// the neighbour's door wrote (no problem on it) and not "not implemented". A refusal of the door means the connection is alive.
pub(super) fn connection_lost(error: &capnp::Error) -> bool {
    error.kind == ErrorKind::Disconnected
        || (error.kind != ErrorKind::Unimplemented && Problem::from_error(error).is_none())
}

/// What a failed call means. A neighbour that waits for "me" (or for its own person source) has not read yet:
/// `not-ready`, never "no way to it".
pub(super) fn refusal(error: &capnp::Error) -> Refusal {
    let lost = || Refusal::from_wire("unavailable", 503, "neighbour-failed", None);
    if error.kind == ErrorKind::Unimplemented {
        return Refusal::from_wire("unsupported", 501, "", None);
    }
    let Some(problem) = Problem::from_error(error) else {
        return lost();
    };
    let Some(word) = problem.problem_type.strip_prefix("form-source-") else {
        return lost();
    };
    let waits = [kinds::NOT_SET_UP_YET.key(), kinds::UNAVAILABLE.key()];
    if waits.contains(&word) {
        return Refusal::from_wire("not-ready", 503, &problem.detail, None);
    }
    Refusal::from_wire(word, problem.status, &problem.detail, None)
}

fn text(r: capnp::Result<capnp::text::Reader<'_>>) -> capnp::Result<String> {
    Ok(r?.to_string()?)
}

fn reason(r: Result<WireReason, capnp::NotInSchema>) -> HiddenReason {
    match r {
        Ok(WireReason::Sensitive) => HiddenReason::Sensitive,
        _ => HiddenReason::NoRight,
    }
}

fn record(r: record_view::Reader<'_>) -> capnp::Result<RecordView> {
    let mut out = RecordView::default();
    out.id = text(r.get_id())?;
    out.revision = RevisionToken::from_wire_text(&text(r.get_revision())?);
    for h in r.get_hidden()? {
        out.hidden.push(HiddenField::new(
            &text(h.get_path())?,
            reason(h.get_reason()),
        ));
    }
    for v in r.get_values()? {
        out.values
            .push(Value::new(&text(v.get_path())?, &text(v.get_text())?));
    }
    Ok(out)
}

pub(super) fn page(r: form_source::page_results::Reader<'_>) -> capnp::Result<Page> {
    let wire = r.get_page()?;
    let mut out = Page::default();
    for one in wire.get_records()? {
        out.records.push(record(one)?);
    }
    if wire.has_notice() {
        let notice = wire.get_notice()?;
        out.notice = Notice::from_wire(&text(notice.get_kind())?, &text(notice.get_text())?);
    }
    out.answered = AnsweredType::read(&text(r.get_type())?);
    let next = r.get_next()?.get_opaque()?;
    std::str::from_utf8(next)
        .map_err(|e| capnp::Error::failed(e.to_string()))?
        .clone_into(&mut out.next);
    Ok(out)
}

/// The depth of the tree is bounded by the reader of Cap'n Proto (its nesting limit).
pub(super) fn node(r: node::Reader<'_>) -> capnp::Result<Node> {
    let mut out = Node::new(&text(r.get_kind())?, &text(r.get_id())?);
    out.role = text(r.get_role())?;
    out.more = text(r.get_more())?;
    for v in r.get_values()? {
        out.values
            .push(Value::new(&text(v.get_path())?, &text(v.get_text())?));
    }
    for h in r.get_hidden()? {
        out.hidden.push(HiddenField::new(
            &text(h.get_path())?,
            reason(h.get_reason()),
        ));
    }
    for child in r.get_children()? {
        out.children.push(node(child)?);
    }
    Ok(out)
}

/// What `ask` asked for, of the answer of a neighbour: a root of another kind is refused, a node of another kind is
/// absent, and of the fields only the asked ones stay.
pub(super) fn shown(mut root: Node, ask: &TreeAsk) -> Result<Node, Refusal> {
    if root.kind != ask.kind.as_str() {
        return Err(Refusal::forbidden("not-read"));
    }
    keep(&mut root, ask);
    Ok(root)
}

fn keep(node: &mut Node, ask: &TreeAsk) {
    node.values.retain(|v| ask.asked.shows(&v.path));
    node.hidden.retain(|h| ask.asked.shows(&h.path));
    node.children.retain(|c| c.kind == ask.kind.as_str());
    for child in &mut node.children {
        keep(child, ask);
    }
}

#[cfg(test)]
mod lost_tests {
    use super::connection_lost;
    use crate::problem::Problem;
    use capnp::{Error, ErrorKind};

    fn error(kind: ErrorKind) -> Error {
        Error {
            kind,
            extra: "scripted".into(),
        }
    }

    #[test]
    fn a_transport_failure_of_any_kind_loses_the_connection() {
        assert!(connection_lost(&error(ErrorKind::Disconnected)));
        assert!(connection_lost(&error(ErrorKind::Failed)));
        assert!(connection_lost(&error(ErrorKind::Overloaded)));
    }

    #[test]
    fn a_refusal_of_the_door_or_a_missing_method_keeps_the_connection() {
        let refused = Problem::new("form-source-forbidden", "Forbidden", "no", 403).into_error();
        assert!(!connection_lost(&refused));
        assert!(!connection_lost(&error(ErrorKind::Unimplemented)));
    }
}
