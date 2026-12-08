//! The parts every module service shares: reading the arguments of a command, refusing, saying what changed, following the store
//! and finding what draws a form.
//!
//! What differs per module is passed in by the module. Store errors, rights and commands stay in the module.
//!
//! Pattern: Facade (declarations).

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

pub mod args;
pub mod change;
pub mod feed;
pub mod forms;
pub mod refusal;

#[cfg(test)]
mod test_support;
