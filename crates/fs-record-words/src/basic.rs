//! The basic rules a kind checks typed values against, with the standard dimension registry.
//!
//! Pattern: Lazy Singleton (a value built once, shared by `Arc`) - the standard registry (`number`, `mass` ... over the UCUM
//! table) is data inside `fs-types`, built once for the process. A registry that cannot be built is NEVER a silent default: `try_standard`
//! returns the error, and the infallible path falls back to rules without any dimension, so every measure field with a dimension is
//! refused (fail closed).

use std::sync::{Arc, OnceLock};

use fs_kernel_types::{BasicRules, Dimensions, QuantityProblem, UcumTable};

/// The standard rules with the standard dimension registry.
///
/// # Errors
/// The registry does not build ([`QuantityProblem`]): the caller does not start (fail loud).
pub(crate) fn try_standard() -> Result<BasicRules, QuantityProblem> {
    Ok(BasicRules::standard().with_dimensions(Dimensions::standard(&UcumTable)?))
}

/// The shared standard rules; when the registry does not build, rules without dimensions (a measure with a dimension is refused).
pub(crate) fn shared_standard() -> Arc<BasicRules> {
    static SHARED: OnceLock<Arc<BasicRules>> = OnceLock::new();
    SHARED
        .get_or_init(|| Arc::new(try_standard().unwrap_or_else(|_| BasicRules::standard())))
        .clone()
}
