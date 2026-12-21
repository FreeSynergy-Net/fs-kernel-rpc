//! A kind as the words need it: its resolved description, the words it joined, its rules and its owned parts.
//!
//! Pattern: Value Object - built ONCE at start of the host (from the resolved description and the declared kind of the package),
//! shared by `Arc`, never changed. A kind name never appears in code: it is the data inside.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use fs_kernel_interfaces::object::{
    ConditionMaker, ConditionSpec, Registry, register_combinators, register_record_leaves,
};
use fs_types::{BasicRules, BasicType, CheckedName as _, PartName, TypeDescription};

use crate::basic;
use crate::nature::{Nature, Provider};
use crate::problem::{KindProblem, check_dimensions};

/// The words a kind with an own door (person with its anchor, vault entries, accounts) can never join: a copy, a link or an archive
/// of such a record would walk around its door. A [`Nature`] of the kind (derived) or [`ResolvedKind::reserved_for_its_door`] (added by
/// the sheet) strikes them, whatever order the kind joins in; nothing brings them back.
const NOT_FOR_RESERVED: [&str; 5] = ["clone", "link", "unlink", "archive", "unarchive"];

/// One rule of a word: a condition over the facts, and the NAME of the text object that says why it refused.
#[derive(Clone, Debug)]
pub struct Rule {
    pub(crate) spec: ConditionSpec,
    pub(crate) says: String,
}

/// Pattern: Value Object - what a word needs to know about the kind it works for.
#[derive(Clone)]
pub struct ResolvedKind {
    description: TypeDescription,
    words: BTreeSet<String>,
    rules: BTreeMap<String, Vec<Rule>>,
    owned: Vec<String>,
    secret: Vec<String>,
    rederived: Vec<String>,
    linking: Vec<String>,
    reserved: bool,
    natures: BTreeSet<Nature>,
    names: Option<PartName>,
    makers: Arc<Registry<dyn ConditionMaker>>,
    basic: Arc<BasicRules>,
}

impl ResolvedKind {
    /// The kind of `description` (already resolved, parents' fields first); it joins no word yet. It cannot fail and does NOT
    /// check the dimensions of its measure fields: a host start uses [`Self::try_new`].
    ///
    /// # Panics
    /// Never in practice: the five leaves and four combinators have free keys in a new registry.
    #[must_use]
    pub fn new(description: TypeDescription) -> Self {
        Self::with_rules(description, basic::shared_standard())
    }

    /// Like [`Self::new`], but fail loud: the standard dimension registry must build, and every `measure` field that names a
    /// dimension must find it there. The host start path uses THIS, never `new` (which cannot fail and would only refuse every
    /// create with such a field at run time).
    ///
    /// # Errors
    /// The registry does not build, or a measure field names a dimension it lacks ([`KindProblem`] names the field and the dimension).
    pub fn try_new(description: TypeDescription) -> Result<Self, KindProblem> {
        let basic = Arc::new(basic::try_standard()?);
        check_dimensions(&description, &basic)?;
        Ok(Self::with_rules(description, basic))
    }

    /// The kind checks typed values against `basic` (a host's own rules and dimension registry) instead of the standard ones.
    /// For the COMPOSITION ROOT only: a host that passes weaker rules weakens the checks of every kind it resolves.
    /// It does not check the dimensions of the fields; a host that must not start with a bad one uses [`Self::try_with_basic`].
    #[must_use]
    pub fn with_basic(mut self, basic: Arc<BasicRules>) -> Self {
        self.basic = basic;
        self
    }

    /// Like [`Self::with_basic`], but fail loud: every `measure` field that names a dimension must find it in the registry of `basic`.
    ///
    /// # Errors
    /// A measure field names a dimension `basic` lacks ([`KindProblem`] names the field and the dimension).
    pub fn try_with_basic(self, basic: Arc<BasicRules>) -> Result<Self, KindProblem> {
        check_dimensions(&self.description, &basic)?;
        Ok(self.with_basic(basic))
    }

    fn with_rules(description: TypeDescription, basic: Arc<BasicRules>) -> Self {
        let mut makers: Registry<dyn ConditionMaker> = Registry::new();
        register_combinators(&mut makers).expect("a new registry has free keys");
        register_record_leaves(&mut makers).expect("a new registry has free keys");
        Self {
            description,
            words: BTreeSet::new(),
            rules: BTreeMap::new(),
            owned: Vec::new(),
            secret: Vec::new(),
            rederived: Vec::new(),
            linking: Vec::new(),
            reserved: false,
            natures: BTreeSet::new(),
            names: None,
            makers: Arc::new(makers),
            basic,
        }
    }

    /// The kind joined the function word `word` (`create`, `restore` ...), through the sets it joined.
    #[must_use]
    pub fn joining(mut self, word: &str) -> Self {
        self.words.insert(word.into());
        self
    }

    /// The kind refuses `word` unless `spec` answers yes; a refusal carries the text object `says`.
    #[must_use]
    pub fn ruling(mut self, word: &str, spec: ConditionSpec, says: &str) -> Self {
        self.rules.entry(word.into()).or_default().push(Rule {
            spec,
            says: says.into(),
        });
        self
    }

    /// The reference field `field` holds parts this record OWNS: they go with it into the trash, back, and out.
    #[must_use]
    pub fn owning(mut self, field: &str) -> Self {
        self.owned.push(field.into());
        self
    }

    /// The field `field` holds a secret: a clone leaves it empty (and says so). A field of basic type `secret` counts without this.
    #[must_use]
    pub fn keeping_secret(mut self, field: &str) -> Self {
        self.secret.push(field.into());
        self
    }

    /// The field `field` holds rights, audience or a share: a clone never copies it (the place the copy lands in derives it again).
    #[must_use]
    pub fn rederiving(mut self, field: &str) -> Self {
        self.rederived.push(field.into());
        self
    }

    /// The reference field `field` may hold LINKS to existing objects (its `target` says which kind; empty: any). A field of the
    /// sheet that is not listed here is never linked into.
    #[must_use]
    pub fn linking(mut self, field: &str) -> Self {
        self.linking.push(field.into());
        self
    }

    /// The kind has an own door (an anchor, a vault, an account): `clone`, `link`, `unlink`, `archive` and `unarchive` are
    /// absent on it for good, even when the kind joins them.
    #[must_use]
    pub fn reserved_for_its_door(mut self) -> Self {
        self.reserved = true;
        self
    }

    /// The kind IS `nature` (anchor, account, vault, a secret record): the five shared words are absent on it BY NATURE, derived here,
    /// so a sheet that forgets [`Self::reserved_for_its_door`] still has them absent. A nature is only ever added (tighten-only).
    #[must_use]
    pub fn being(mut self, nature: Nature) -> Self {
        self.natures.insert(nature);
        self
    }

    /// The kind is provided by a module of this identity: its nature (anchor, account, vault) is DERIVED from it, never from a sheet
    /// line. The host passes the identity of the module it resolves the kind for; `Provider::Records` adds nothing.
    #[must_use]
    pub fn provided_by(mut self, provider: Provider) -> Self {
        if let Some(nature) = provider.nature() {
            self.natures.insert(nature);
        }
        self
    }

    /// The fields that hold a secret, DERIVED: every field of basic type `secret`, and every field marked [`Self::keeping_secret`].
    /// The host cannot forget one.
    pub fn secret_fields(&self) -> impl Iterator<Item = &str> + '_ {
        self.description
            .fields
            .iter()
            .filter(|f| f.basic == BasicType::Secret)
            .map(|f| f.name.as_str())
            .chain(self.secret.iter().map(String::as_str))
    }

    /// The natures the kind has.
    pub fn natures(&self) -> impl Iterator<Item = Nature> + '_ {
        self.natures.iter().copied()
    }

    /// The resolved description.
    #[must_use]
    pub fn description(&self) -> &TypeDescription {
        &self.description
    }

    /// Whether the kind joined `word`.
    #[must_use]
    pub fn joins(&self, word: &str) -> bool {
        self.words.contains(word)
            && !((self.reserved || !self.natures.is_empty()) && NOT_FOR_RESERVED.contains(&word))
    }

    /// The type field that names a record of this kind (the sheet's `names`).
    ///
    /// # Errors
    /// The description has no such field: the kind is not built (fail closed, at build).
    pub fn naming(mut self, field: PartName) -> Result<Self, PartName> {
        if self.description.find_field(field.as_str()).is_none() {
            return Err(field);
        }
        self.names = Some(field);
        Ok(self)
    }

    /// The field that names a record, if the sheet said one.
    #[must_use]
    pub fn names(&self) -> Option<&PartName> {
        self.names.as_ref()
    }

    /// The reference fields whose parts the record owns.
    #[must_use]
    pub fn owned_fields(&self) -> &[String] {
        &self.owned
    }

    /// The function words the kind joined, in order.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.words
            .iter()
            .map(String::as_str)
            .filter(|w| self.joins(w))
    }

    /// The condition kinds its rules use (nested parts included) that no maker of the kind knows. A host that finds one does not
    /// start: such a rule would refuse every write at run time instead of at start (fail closed, early).
    #[must_use]
    pub fn unknown_makers(&self) -> Vec<String> {
        fn walk(spec: &ConditionSpec, known: &Registry<dyn ConditionMaker>, out: &mut Vec<String>) {
            if known.get(spec.kind.as_str()).is_none() && !out.contains(&spec.kind) {
                out.push(spec.kind.clone());
            }
            for part in &spec.parts {
                walk(part, known, out);
            }
        }
        let mut out = Vec::new();
        for rule in self.rules.values().flatten() {
            walk(&rule.spec, &self.makers, &mut out);
        }
        out
    }

    /// The rules a word must pass: its own, and for `unarchive` FIRST those of `archive` (the same right by default; a kind may
    /// tighten `unarchive` with rules of its own, never loosen it below `archive`; never left open).
    pub(crate) fn rules_for(&self, word: &str) -> impl Iterator<Item = &Rule> {
        let shared = if word == "unarchive" { "archive" } else { "" };
        [shared, word]
            .into_iter()
            .filter(|w| !w.is_empty())
            .flat_map(|w| self.rules.get(w).into_iter().flatten())
    }

    pub(crate) fn holds_secret(&self, field: &str) -> bool {
        self.secret_fields().any(|f| f == field)
    }

    pub(crate) fn rederived(&self) -> &[String] {
        &self.rederived
    }

    pub(crate) fn links_into(&self, field: &str) -> bool {
        self.linking.iter().any(|f| f == field)
    }

    pub(crate) fn owned(&self) -> &[String] {
        &self.owned
    }

    pub(crate) fn makers(&self) -> &Registry<dyn ConditionMaker> {
        &self.makers
    }
}

impl ResolvedKind {
    pub(crate) fn basic(&self) -> &BasicRules {
        &self.basic
    }
}
