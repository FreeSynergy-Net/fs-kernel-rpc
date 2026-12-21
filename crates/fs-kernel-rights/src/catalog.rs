//! Rights rules by NAME: the catalog a data sheet points at.
//!
//! Pattern: Registry of Factory Methods - a sheet cannot write a rule, it only NAMES one; the maker of that name builds the rule
//! (a [`RightsRules`] object) for the installation owner. An unknown name is refused, so a host that reads the name at start
//! does not start on it (fail closed). Floors stay in code: a maker is code, a sheet is data. Deviation: none.
//! Extends: `fs_kernel_interfaces::module::RightsRules`

use fs_kernel_interfaces::module::RightsRules;
use fs_kernel_interfaces::object::{Keyed, Refused, Registry};
use fs_types::PersonRef;

use crate::owner::OwnerOnly;

/// The name of the first rule: only the owner, on a living connection, as a person.
pub const OWNER_ONLY: &str = "owner-only";

/// The name a sheet gave is no rule of this catalog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownRights;

/// Pattern: Factory Method - builds the rule of ONE name for the installation owner. Written once per rule; the key is its name.
pub trait RightsMaker: Keyed + Send + Sync {
    /// The rule for `owner`.
    fn make(&self, owner: &PersonRef) -> Box<dyn RightsRules>;
}

/// `owner-only`: [`OwnerOnly`] over the installation owner, no extra refusal.
struct OwnerOnlyMaker;

impl Keyed for OwnerOnlyMaker {
    fn key(&self) -> &str {
        OWNER_ONLY
    }
}

impl RightsMaker for OwnerOnlyMaker {
    fn make(&self, owner: &PersonRef) -> Box<dyn RightsRules> {
        Box::new(OwnerOnly::new(owner.clone()))
    }
}

/// Pattern: Registry - the rules a sheet may name.
pub struct RightsCatalog {
    makers: Registry<dyn RightsMaker>,
}

impl RightsCatalog {
    /// The catalog with the rules shipped today: `owner-only`.
    ///
    /// # Panics
    /// Never in practice: a new registry has a free key.
    #[must_use]
    pub fn standard() -> Self {
        let mut makers: Registry<dyn RightsMaker> = Registry::new();
        makers
            .register(Box::new(OwnerOnlyMaker))
            .expect("a new registry has free keys");
        Self { makers }
    }

    /// Add a rule of another name (a module package that brings its own, later).
    ///
    /// # Errors
    /// [`Refused`]: the name is taken.
    pub fn with(mut self, maker: Box<dyn RightsMaker>) -> Result<Self, Refused> {
        self.makers.register(maker)?;
        Ok(self)
    }

    /// The rule named `name` for `owner`.
    ///
    /// # Errors
    /// [`UnknownRights`]: the catalog has no such name (the host does not start).
    pub fn rules(
        &self,
        name: &str,
        owner: &PersonRef,
    ) -> Result<Box<dyn RightsRules>, UnknownRights> {
        self.makers
            .get(name)
            .map(|maker| maker.make(owner))
            .ok_or(UnknownRights)
    }
}
