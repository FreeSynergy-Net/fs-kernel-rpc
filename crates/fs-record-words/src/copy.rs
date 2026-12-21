//! The values the copy, link and archive words and their port methods use.
//!
//! Pattern: Value Object - small checked values (`Source`, `Derived`, `Target`) and the two shapes of one copy (`CopyOf`, `PartCopy`)
//! so a unit makes the owner, the parts and the provenance in ONE batch. Deviation: none.

use fs_kernel_interfaces::object::KindName;

use crate::Fields;

/// The id of a record a copy was made from; never empty (checked once, here).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source(String);

impl Source {
    /// The source `id`; `None` for an empty id.
    #[must_use]
    pub fn new(id: &str) -> Option<Self> {
        (!id.is_empty()).then(|| Self(id.into()))
    }

    /// The id.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a reader may know of where a record was copied from (`prov:wasDerivedFrom`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Derived {
    /// Not a copy.
    #[default]
    Nothing,
    /// A copy of this record, and the reader may see it.
    From(Source),
    /// A copy of a record the reader may not see: "not available", WITHOUT its id.
    Withheld,
}

/// The layer a record lives in: a record of the asker's own, or one a package ships.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Layer {
    /// The asker's own record (every record a word writes).
    #[default]
    Own,
    /// Shipped by a package; a clone of it is ONE own record.
    Shipped,
}

/// An existing object a link names, as the unit may show it to the asker (it is readable, not in the trash).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Target {
    /// The kind of the object (the holder's sheet says which kinds it accepts).
    pub kind: KindName,
}

impl Target {
    /// A visible object of `kind`.
    #[must_use]
    pub fn of(kind: KindName) -> Self {
        Self { kind }
    }
}

/// One owned part copied with its owner: the unit makes a new record and puts its id into `field` of the new owner.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PartCopy {
    /// The owner's field that holds the part.
    pub field: String,
    /// The part it is a copy of.
    pub from: Source,
    /// The values of the new part.
    pub fields: Fields,
}

impl PartCopy {
    /// A copy of `from` with `fields`, held in `field` of the new owner.
    #[must_use]
    pub fn new(field: &str, from: Source, fields: Fields) -> Self {
        Self {
            field: field.into(),
            from,
            fields,
        }
    }
}

/// A whole copy: a NEW record of the asker's (owner, rights and audience made by the unit from the default of the place, never
/// from the source), its new parts, and the source it derives from.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CopyOf {
    /// The record it is a copy of.
    pub from: Source,
    /// The values of the new record (no owned field: the parts fill it).
    pub fields: Fields,
    /// The new parts.
    pub parts: Vec<PartCopy>,
}

impl CopyOf {
    /// A copy of `from` with `fields` and `parts`.
    #[must_use]
    pub fn new(from: Source, fields: Fields, parts: Vec<PartCopy>) -> Self {
        Self {
            from,
            fields,
            parts,
        }
    }
}
