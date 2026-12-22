//! Why a kind cannot be resolved: the dimension of one of its measure fields is not in the registry it is checked against.
//!
//! Pattern: Value Object - a code with the names that explain it as payload, compared by value (the shape of `QuantityProblem`).
//! A kind with such a field would refuse EVERY create at run time; the host asks at start and does not start (fail closed, loud).

use std::fmt;

use fs_kernel_types::{
    BasicRules, BasicType, CheckedName as _, DimensionName, PartName, QuantityProblem,
    TypeDescription, TypeProblem,
};

/// Why a kind is not resolved. New codes are appended (`non_exhaustive`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum KindProblem {
    /// The standard dimension registry does not build.
    Registry(QuantityProblem),
    /// A measure field names a dimension the registry of the kind lacks.
    UnknownDimension {
        /// The measure field.
        field: PartName,
        /// The dimension it names.
        dimension: DimensionName,
    },
    /// A measure field names a dimension, but the rules of the kind have no registry at all.
    NoRegistry {
        /// The measure field.
        field: PartName,
        /// The dimension it names.
        dimension: DimensionName,
    },
    /// A field of the description has a name that is no field name.
    FieldName(TypeProblem),
}

impl From<QuantityProblem> for KindProblem {
    fn from(problem: QuantityProblem) -> Self {
        Self::Registry(problem)
    }
}

impl fmt::Display for KindProblem {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Registry(problem) => {
                write!(out, "the dimension registry does not build: {problem:?}")
            }
            Self::UnknownDimension { field, dimension } => write!(
                out,
                "measure field `{}` names dimension `{}`, which the registry does not have",
                field.as_str(),
                dimension.as_str()
            ),
            Self::NoRegistry { field, dimension } => write!(
                out,
                "measure field `{}` names dimension `{}`, but the rules have no dimension registry",
                field.as_str(),
                dimension.as_str()
            ),
            Self::FieldName(problem) => {
                write!(out, "a field of the kind has a bad name: {problem:?}")
            }
        }
    }
}

impl std::error::Error for KindProblem {}

/// Every measure field of `description` that names a dimension must find it in the registry of `basic`.
///
/// # Errors
/// The first field whose dimension is missing (or has no registry to be found in).
pub(crate) fn check_dimensions(
    description: &TypeDescription,
    basic: &BasicRules,
) -> Result<(), KindProblem> {
    for field in &description.fields {
        let (BasicType::Measure, Some(dimension)) = (field.basic, field.dimension.as_ref()) else {
            continue;
        };
        let name = PartName::parse(&field.name).map_err(KindProblem::FieldName)?;
        let dimension = dimension.clone();
        match basic.dimensions() {
            None => {
                return Err(KindProblem::NoRegistry {
                    field: name,
                    dimension,
                });
            }
            Some(known) if known.get(&dimension).is_none() => {
                return Err(KindProblem::UnknownDimension {
                    field: name,
                    dimension,
                });
            }
            Some(_) => {}
        }
    }
    Ok(())
}
