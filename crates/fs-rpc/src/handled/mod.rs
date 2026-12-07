//! One generic module core over handler objects (OM-4): no module writes its own `apply`, and none writes `get`, `list` or `search`.
//!
//! Pattern: Front Controller ([`Handled`]: `apply` is a lookup by command key) over a Registry of Command handlers
//! (`fs_interfaces::object::Handlers`); the module supplies its [`Parts`] ONCE (Strategy). Deviation: [`Parts`] repeats the
//! reading methods of `ModuleCore`, because that trait cannot be split from here; when `fs-interfaces` splits it, [`Parts`]
//! becomes the reading half plus the three methods that are new.
//!
//! It lives in THIS crate because it stamps: a handler gets a `Stamped`, and only a crate that holds the connection may make
//! one (gate, `Command::stamped_by_connection`). [`Handled`] is the second door of that gate, so it is closed by
//! construction (Pattern: Factory Method on the wrapper + a ledger of issued seats): its one constructor is
//! [`Guarded::handled`](crate::Guarded::handled), and `apply` stamps only a context whose connection a seat of the wrapper's
//! ports made and that still lives. A context built by hand gets `forbidden` and no stamp.
//!
//! The order of a change (F-4) with this core, each step in ONE place:
//! 1. context from the connection - `Guarded`;
//! 2. the command is declared, else `unknown-command` 404 - HERE today (after step 4); it moves in front of step 4 when
//!    `Guarded` can ask a module for its declaration (a delta of `fs-interfaces`, not decided here);
//! 3. declared human-only and the sender is a bot - not built (same delta); until then the module's rules refuse it;
//! 4. the seat's profile, then the module's rules - `Guarded`;
//! 5. a `step` used before - the unit of work of the module (its store), as today;
//! 6. the handler, on ONE unit of work - HERE;
//! 7. record and 8. report - the unit of work and the feed of the module, as today.
//!
//! Reading: the function words of the set `records.read` are NOT handlers of a module and not handlers in this registry.
//! They are [`ReadWord`] objects that turn a command into a query of the [`PageDoor`] - the same screened door a window reads
//! through - so a read command can never show or count more than the window does (function sets, rule 3).
//!
//! Deliberately NOT here: a handler of any module, rights, a store, forms, the generic `create` / `update` / `delete` (they
//! need the module's fields and rules), trash and versions (texts cut T-3), the default tree (OM-7), redeeming proofs (OE-3).

mod core;
mod facts;
mod parts;
mod read;

pub use self::core::Handled;
pub use self::facts::CommandFacts;
pub use self::parts::Parts;
pub use self::read::{PageDoor, ReadForms, ReadWord};
