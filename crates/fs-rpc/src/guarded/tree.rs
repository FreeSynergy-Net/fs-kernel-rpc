//! `tree`, served ONCE by the door from the module's `page`: no module writes a tree.
//!
//! Pattern: Template Method (fixed walk; the form's relation `= parent <channel>` and the module's page are the parts that
//! vary) over Composite (`Node`). Deviation: the door matches the parent channel itself, on the CUT records - a hidden
//! parent field is no edge, and no condition of anybody is ever handed to a module.
//!
//! A node is a record exactly as the read door gives it; every module page the walk reads is a read of its own (profile,
//! budget of a run, rules). What the asker may not see is absent and answers like what is not there.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::kinds;
use std::collections::{HashMap, HashSet};

use fs_kernel_interfaces::forms::{self, Relation};
use fs_kernel_interfaces::module::{ModuleCore, PageQuery, RecordView, Refusal};
use fs_kernel_interfaces::object::{Node, TreeAsk};
use fs_kernel_types::CheckedName as _;

use super::conn_state::Conn;
use super::tree_cursors::{Asker, GoOn, TreeCursors};
use super::wire::{CURSOR, NAME, PAGE_LIMIT, bad_arguments};
use crate::page::check_answer;

/// The most levels below the root one answer holds, whatever is asked.
pub(super) const TREE_MAX_DEPTH: u32 = 16;
/// The most nodes below the root one answer holds.
pub(super) const TREE_MAX_NODES: usize = 1024;
/// The most children of one node one answer holds.
pub(super) const TREE_MAX_CHILDREN: usize = 128;
/// The most module pages, and records, one tree reads. A larger set is refused: a tree that silently lacks children
/// would look complete.
const MAX_PAGES: usize = 64;
const MAX_RECORDS: usize = 4096;
/// How a child hangs on its parent.
const ROLE: &str = "child";

/// The parent channel of the form `key`; `None`: its trees are the root alone.
fn parent_channel(key: &str) -> Option<&'static str> {
    let (name, version) = forms::parse_key(key)?;
    forms::find(name, &version)?
        .relations
        .iter()
        .find_map(|relation| match relation {
            Relation::Parent { channel } => Some(channel.as_str()),
            _ => None,
        })
}

/// The ONE parent a record names. Several values are no parent: the door does not pick one.
fn parent_of<'a>(record: &'a RecordView, channel: &str) -> Option<&'a str> {
    let mut named = record.values.iter().filter(|v| v.path == channel);
    let one = named.next()?;
    named.next().is_none().then_some(one.text.as_str())
}

/// The borders of an ask, the same for both links.
fn admit(ask: &TreeAsk) -> Result<(), Refusal> {
    for name in [ask.kind.as_str(), &ask.root, &ask.form] {
        NAME.admit(name.len())?;
    }
    CURSOR.admit(ask.after.len())?;
    if ask.root.is_empty() {
        return Err(bad_arguments("a tree has a root"));
    }
    Ok(())
}

/// One walk over the records the asker was given.
struct Walk<'a> {
    ask: &'a TreeAsk,
    asker: Asker,
    cursors: &'a TreeCursors,
    records: HashMap<&'a str, &'a RecordView>,
    /// Per parent id its children, in the order of the module.
    children: HashMap<&'a str, Vec<&'a str>>,
    shown: HashSet<&'a str>,
    left: usize,
    weight: usize,
}

impl<'a> Walk<'a> {
    /// The node of `record`, narrowed to what was asked: the asker never gets more than that.
    fn node(&mut self, record: &RecordView) -> Node {
        let mut node = Node::of_record(self.ask.kind.as_str(), record);
        node.values.retain(|v| self.ask.asked.shows(&v.path));
        node.hidden.retain(|h| self.ask.asked.shows(&h.path));
        self.weight += node.id.len() + node.kind.len();
        self.weight += node
            .values
            .iter()
            .map(|v| v.path.len() + v.text.len())
            .sum::<usize>();
        self.weight += node.hidden.iter().map(|h| h.path.len()).sum::<usize>();
        node
    }

    /// Hang the children of `id` on `node`, `level` levels below the root, starting after the child `after`.
    fn grow(
        &mut self,
        node: &mut Node,
        id: &'a str,
        level: u32,
        after: Option<&str>,
    ) -> Result<(), Refusal> {
        let all = self.children.get(id).map_or(&[][..], Vec::as_slice);
        let from = match after {
            None => 0,
            Some(last) => {
                1 + all
                    .iter()
                    .position(|c| *c == last)
                    .ok_or_else(|| bad_arguments("the cursor of this tree is outdated"))?
            }
        };
        let rest: Vec<&'a str> = all[from..].to_vec();
        if rest.is_empty() || level >= self.ask.depth {
            return Ok(());
        }
        if level >= TREE_MAX_DEPTH {
            // The door's cut, not the asker's: it is said.
            node.more = self.cursors.keep(&self.asker, self.ask, id, after);
            return Ok(());
        }
        let take = rest.len().min(TREE_MAX_CHILDREN).min(self.left);
        self.left -= take;
        // All of this level first: what is shown here is a reference further down.
        let mut below = Vec::with_capacity(take);
        for child in &rest[..take] {
            let fresh = self.shown.insert(child);
            let mut made = match self.records.get(child).copied() {
                Some(record) if fresh => self.node(record),
                _ => {
                    self.weight += child.len();
                    Node::new(self.ask.kind.as_str(), child)
                }
            };
            ROLE.clone_into(&mut made.role);
            below.push((made, *child, fresh));
        }
        if take < rest.len() {
            let last = take.checked_sub(1).map(|i| rest[i]).or(after);
            node.more = self.cursors.keep(&self.asker, self.ask, id, last);
        }
        for (mut made, child, fresh) in below {
            if fresh {
                self.grow(&mut made, child, level + 1, None)?;
            }
            node.children.push(made);
        }
        Ok(())
    }
}

impl<M: ModuleCore> Conn<M> {
    /// The records of `form` this asker is given, through the ONE read door. `only`: stop as soon as that record is there.
    async fn gather(&self, form: &str, only: Option<&str>) -> Result<Vec<RecordView>, Refusal> {
        let mut records = Vec::new();
        let mut cursor = String::new();
        for _ in 0..MAX_PAGES {
            let mut query = PageQuery::default();
            form.clone_into(&mut query.form);
            query.cursor = std::mem::take(&mut cursor);
            query.limit = PAGE_LIMIT;
            let mut page = self.page_steps(query).await?;
            records.append(&mut page.records);
            let found = only.is_some_and(|id| records.iter().any(|r| r.id == id));
            if found || page.next.is_empty() {
                return Ok(records);
            }
            if records.len() >= MAX_RECORDS {
                break;
            }
            cursor = page.next;
        }
        Err(Refusal::saying(&kinds::UNSUPPORTED, "too large for a tree"))
    }

    /// The tree of `ask`, for the wire and for the linked link.
    ///
    /// # Errors
    /// `bad-arguments` 400: beyond the borders, or a cursor that is not of this asker and this ask.
    /// `not-found` 404: no root this asker is given (not there and not allowed answer the same).
    /// `unsupported` 501: more records than one tree reads. Or what the read door or the module says.
    pub(super) async fn tree_steps(&self, ask: TreeAsk) -> Result<Node, Refusal> {
        let Some(seat) = self.seat.as_deref() else {
            return Err(Refusal::forbidden("no-person"));
        };
        admit(&ask)?;
        let asker = Asker::of(seat);
        let GoOn(after) = if ask.after.is_empty() {
            GoOn::default()
        } else {
            self.cursors
                .take_up(&asker, &ask)
                .ok_or_else(|| bad_arguments("not a cursor of this tree"))?
        };
        let channel = parent_channel(&ask.form).filter(|_| ask.depth > 0);
        let only = channel.is_none().then_some(ask.root.as_str());
        let records = self.gather(&ask.form, only).await?;
        let mut walk = Walk {
            ask: &ask,
            asker,
            cursors: &self.cursors,
            records: HashMap::new(),
            children: HashMap::new(),
            shown: HashSet::new(),
            left: TREE_MAX_NODES,
            weight: 0,
        };
        for record in &records {
            if walk.records.contains_key(record.id.as_str()) {
                continue;
            }
            walk.records.insert(&record.id, record);
            if let Some(parent) = channel.and_then(|c| parent_of(record, c)) {
                walk.children.entry(parent).or_default().push(&record.id);
            }
        }
        let Some(root) = walk.records.get(ask.root.as_str()).copied() else {
            return Err(Refusal::saying(&kinds::NOT_FOUND, "not-found"));
        };
        walk.shown.insert(&root.id);
        let mut node = walk.node(root);
        walk.grow(&mut node, &root.id, 0, after.as_deref())?;
        check_answer(walk.weight).map_err(|_| Refusal::forbidden("too-large"))?;
        Ok(node)
    }
}
