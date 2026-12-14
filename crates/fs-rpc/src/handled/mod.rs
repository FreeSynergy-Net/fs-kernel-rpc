//! One generic module core over handler objects (OM-4): no module writes its own `apply`, and none writes `get`, `list` or `search`.
//!
//! Pattern: Front Controller ([`Handled`]: `apply` is a lookup by command key) over a Registry of Command handlers
//! (`fs_kernel_interfaces::object::Handlers`); the module supplies its [`Parts`] ONCE (Strategy): the reading half
//! (`ModuleRead`) plus handlers, unit of work and revert.
//!
//! The generic core stamps NOTHING: [`Guarded`](crate::Guarded) is the one place that makes a `Stamped`, for every module
//! core, hand written or generic.
//!
//! The order of a change, each step in ONE place:
//! 1. context from the connection - `Guarded`;
//! 2. the command is declared, else `unknown-command` 404 - `Guarded` (`Declaration::admit`);
//! 3. declared human-only and the sender is a bot or a run: `forbidden` - the same call;
//! 4. a declared read word leaves the order here: the read door answers it (`guarded/read_words.rs`), `apply` never sees it
//!    (`unsupported` 501 for a kind the module made not [`readable`](crate::Guarded::readable));
//! 5. the seat's profile, then the module's rules, with ONE instant - `Guarded`;
//! 6. the stamp: kind and activity of the declaration, the trail of the run, that instant - `Guarded`;
//! 7. the handler, on ONE unit of work - HERE; a `step` used before, record and report are the module's, as before.
//!
//! Reading: the function words of the set `records.read` are NOT handlers of a module and not handlers in this registry.
//! They are [`ReadWord`] objects that turn a command into a query of the [`PageDoor`] - the same screened door a window reads
//! through - so a read command can never show or count more than the window does (function sets, rule 3).
//!
//! Deliberately NOT here: a handler of any module, rights, a store, forms, the generic `create` / `update` / `delete` (they
//! need the module's fields and rules), trash and versions (texts cut T-3), the default tree (OM-7), redeeming proofs (OE-3).

mod core;
mod parts;
mod read;
mod words;

pub use self::core::Handled;
pub use self::parts::Parts;
pub use self::read::{PageDoor, ReadForms, ReadWord};
pub(crate) use self::words::word;
