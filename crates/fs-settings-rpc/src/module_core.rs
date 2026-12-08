//! The settings as a module of the contract `module_v1`: the form `fields-in-groups@1.0.0`, the commands `value.set` and `value.reset`.
//!
//! Pattern: Template Method (steps) - `SettingsCore` delivers only reading and changing, the order check -> change -> report stands
//! once in `fs_rpc::Guarded`; Strategy - [`SettingsRules`] are its rights. Deviation: not a Template Method in the strict sense (the
//! wrapper is generic, there is no base class).
//!
//! It keeps nothing of its own: it reads and writes through the port `SettingsStore` (via `fs_settings::Settings`). Who may READ
//! what is the job of [`SettingsRules`], asked by the wrapper before `page`, so the view of a page is the one of a person. A WRITE
//! is asked again at the target: the owner only, then `Surface::writable` with the context of the seat (no bot, no run) in the
//! scope the module was opened for. A LOCKED setting is a state of the data:
//! the write rules of fs-settings say it (403 `forbidden`, `settings.locked: <reason>`; also `settings.global-only`, and 422
//! `invalid` `settings.does-not-fit`). Level 1: no `write_by` log in settings, so no
//! `changes`, no `revert`, no feed (undo through the own log of settings is a card).

#![allow(clippy::unused_async_trait_impl, clippy::unnecessary_literal_bound)] // the trait is async and says `&str`
#![allow(clippy::result_large_err)] // `Refusal` is the one error type of the contract `ModuleCore`

mod apply;

use std::sync::{Arc, LazyLock};

use fs_interfaces::forms::parse_key;
use fs_interfaces::module::{
    Blob, ChangeFeed, ChangePage, ChangesQuery, Context, Declaration, ModuleRead, Page, PageQuery,
    Refusal, RightsRules,
};
use fs_module::{CommandKind, declaration, read_commands};
use fs_settings::{
    Actor, Catalog, NoSystem, ProgramName, Settings, SettingsStore, Surface, WriteScope,
};
use fs_types::PersonRef;

use crate::caller::scoped;
use crate::identity::os_user_of_module;
use crate::module_rows::{FORM, refuse, row};
use crate::module_rules::SettingsRules;
use crate::service::blocking;

/// The level this module speaks (no `write_by` log in settings).
pub const LEVEL: u32 = 1;
/// The commands: set the own value / take it back (the layer below applies again).
pub const SET: &str = "value.set";
/// See [`SET`].
pub const RESET: &str = "value.reset";
/// The declaration of the two commands as DATA of this crate (`data/commands.json`, written by hand until the emitter makes it).
const COMMANDS: &str = include_str!("../data/commands.json");
/// Made once. The file is part of this crate and tested, so a broken one never leaves the build: a module without a
/// declaration must not start.
static DECLARED: LazyLock<Declaration> = LazyLock::new(|| {
    let commands = read_commands(COMMANDS, |_| CommandKind::Record).expect("data/commands.json");
    declaration(&commands).expect("data/commands.json declares completely")
});
const DEFAULT_PAGE: usize = 100;
const MAX_PAGE: usize = 1000;

/// Pattern: Template Method (steps) - the settings of one program as a module; see the module doc.
///
/// Called directly `page` is the view of a PERSON and checks no right: serve it ONLY through `fs_rpc::Guarded` with [`SettingsRules`]
/// (never hand it out bare). Its store calls are sync and may block, so `page` and `apply` run them on the blocking pool (as the hub
/// does), with the OS user of the connection set for exactly that call, so the change log names who changed (the same value as via the hub).
pub struct SettingsCore<S: SettingsStore> {
    settings: Arc<Settings>,
    rules: SettingsRules,
    store: Arc<S>,
    /// Where a change goes: said by the place the module was opened, never by a command.
    scope: WriteScope,
    /// Whose settings these are: only this person changes them.
    owner: PersonRef,
}

impl<S: SettingsStore + 'static> SettingsCore<S> {
    /// The settings of `owner` for `program` with `catalog` in `store`; the rules are made of the catalog (its `human_only` keys).
    #[must_use]
    pub fn new(program: ProgramName, catalog: Catalog, store: Arc<S>, owner: PersonRef) -> Self {
        let rules = SettingsRules::of(&catalog);
        let scope = WriteScope::Program(program.clone());
        let settings = Arc::new(Settings::open(
            program,
            catalog,
            store.clone(),
            Arc::new(NoSystem),
        ));
        Self {
            settings,
            rules,
            store,
            scope,
            owner,
        }
    }

    /// The same module opened for `scope`: `Global` for the settings program (`manage`). Without it a change goes to the own
    /// program (`open(program)`), the narrower one; a scope that names another program writes nothing (`settings.no-right`).
    #[must_use]
    pub fn writing(mut self, scope: WriteScope) -> Self {
        self.scope = scope;
        self
    }

    /// The store the module reads and writes through.
    #[must_use]
    pub fn store(&self) -> &Arc<S> {
        &self.store
    }

    /// The window of a page: (skip, size); a cursor is a number as text.
    fn window(query: &PageQuery) -> Result<(usize, usize), Refusal> {
        let skip = if query.cursor.is_empty() {
            0
        } else {
            query
                .cursor
                .parse()
                .map_err(|_| refuse("bad-arguments", 400, "bad cursor"))?
        };
        let size = match query.limit {
            0 => DEFAULT_PAGE,
            n => usize::try_from(n).unwrap_or(MAX_PAGE).min(MAX_PAGE),
        };
        Ok((skip, size))
    }

    /// Runs the sync store calls `f` on the blocking pool with the OS user of the connection (`cx.caller`) set for exactly that call.
    async fn off<T: Send + 'static>(
        &self,
        cx: &Context,
        f: impl FnOnce(&Settings) -> Result<T, Refusal> + Send + 'static,
    ) -> Result<T, Refusal> {
        let (settings, user) = (self.settings.clone(), os_user_of_module(cx.caller()));
        blocking(move || scoped(user, || f(&settings)))
            .await
            .map_err(|_| refuse("unavailable", 503, "store call failed"))?
    }

    /// One page of the view of a person (reads again first: another program may have written since, the view is cached per stamp).
    fn read_page(settings: &Settings, skip: usize, size: usize) -> Page {
        settings.refresh();
        // The view of a person: who may see what is the question of the rules, asked by the wrapper (see the module doc).
        let surface = Surface::new(settings, Actor::Person);
        let all = surface.list();
        let may = [SET.to_owned(), RESET.to_owned()];
        let rows: Vec<_> = all
            .iter()
            .enumerate()
            .skip(skip)
            .take(size)
            .filter_map(|(i, d)| Some(row(d, &surface.get(&d.key).ok()?, i, &may)))
            .collect();
        let mut page = Page::default();
        page.total = Some(all.len() as u64);
        if skip + size < all.len() {
            page.next = (skip + size).to_string();
        }
        page.records = rows;
        page
    }

    /// The scope: empty = the settings of this program; its own name is the same.
    fn check_scope(&self, scope: &str) -> Result<(), Refusal> {
        if scope.is_empty() || scope == self.settings.program().as_str() {
            Ok(())
        } else {
            Err(refuse("unknown-scope", 404, "no such program"))
        }
    }
}

impl<S: SettingsStore + 'static> ModuleRead for SettingsCore<S> {
    fn declared(&self) -> &Declaration {
        &DECLARED
    }

    fn level(&self) -> u32 {
        LEVEL
    }

    fn provider(&self) -> &str {
        "settings"
    }

    fn rules(&self) -> &dyn RightsRules {
        &self.rules
    }

    async fn page(&self, cx: &Context, query: PageQuery) -> Result<Page, Refusal> {
        if !parse_key(&query.form).is_some_and(|(n, v)| n == FORM && (v.major, v.minor) == (1, 0)) {
            return Err(refuse("unknown-form", 404, "no such form"));
        }
        self.check_scope(&query.scope)?;
        let (skip, size) = Self::window(&query)?;
        self.off(cx, move |settings| {
            Ok(Self::read_page(settings, skip, size))
        })
        .await
    }

    async fn blob(&self, _cx: &Context, _record: &str, _field: &str) -> Result<Blob, Refusal> {
        Err(refuse("unsupported", 501, "settings have no binary field"))
    }

    async fn changes(&self, _cx: &Context, _query: ChangesQuery) -> Result<ChangePage, Refusal> {
        Ok(ChangePage::default())
    }

    /// The scopes of `page`: none, or the program itself. The contract's default refuses every scope.
    async fn resolve_scope(
        &self,
        _cx: &Context,
        _form: &str,
        scope: &str,
    ) -> Result<String, Refusal> {
        self.check_scope(scope)?;
        Ok(scope.to_owned())
    }

    fn feed(&self, _sink: ChangeFeed) {
        // Level 1: no change feed (a program that writes through the store is told by the stamp, not here).
    }
}

#[cfg(test)]
mod tests {
    use fs_interfaces::module::CommandFacts;

    use super::{DECLARED, RESET, SET};

    /// The data file declares exactly the two commands of `apply`: kind `Setting`, `Update`, for bots too, no read word.
    #[test]
    fn the_data_declares_set_and_reset() {
        assert_eq!(DECLARED.keys().collect::<Vec<_>>(), [RESET, SET]);
        for key in [SET, RESET] {
            assert_eq!(
                DECLARED.get(key),
                Some(&CommandFacts::new(key, "Setting", "Update"))
            );
        }
    }
}
