//! Which forms a module draws, and what draws each.
//!
//! Pattern: Registry (`fs_kernel_interfaces::object::Registry`) - one entry per form `name@major.minor`; a new form is one more
//! entry, no `match` on name and version. What an entry is (`S`: a value, a function, a `Box<dyn ...>`) and what the forms
//! hold stay in the module, as do the rights.

use std::fmt;

use fs_kernel_interfaces::forms::parse_key;
use fs_kernel_interfaces::object::{Keyed, Refused, Registry};

use crate::refusal::{Failure, UNKNOWN_FORM, boxed};

/// Pattern: Value Object - a form as a module serves it: the name, major and minor. The patch does not count.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FormKey(String);

impl FormKey {
    /// The key of `form`, written `name@x.y` or `name@x.y.z`; `None` if the text is no form.
    #[must_use]
    pub fn parse(form: &str) -> Option<Self> {
        let (name, version) = parse_key(form)?;
        Some(Self(format!("{name}@{}.{}", version.major, version.minor)))
    }
}

impl fmt::Display for FormKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Pattern: Value Object - one entry of the table.
struct Entry<S> {
    key: FormKey,
    served: S,
}

impl<S> Keyed for Entry<S> {
    fn key(&self) -> &str {
        &self.key.0
    }
}

/// Pattern: Registry - the forms of a module by [`FormKey`].
pub struct FormTable<S>(Registry<Entry<S>>);

impl<S> FormTable<S> {
    /// A table that draws nothing yet.
    #[must_use]
    pub fn new() -> Self {
        Self(Registry::new())
    }

    /// Draw the form `key` with `served`.
    ///
    /// # Errors
    /// [`Refused`]: the form has an entry already; nothing changed.
    pub fn register(&mut self, key: FormKey, served: S) -> Result<&mut Self, Refused> {
        self.0.register(Box::new(Entry { key, served }))?;
        Ok(self)
    }

    /// What draws `form`; `None` if this module does not, or the text is no form.
    #[must_use]
    pub fn get(&self, form: &str) -> Option<&S> {
        let key = FormKey::parse(form)?;
        self.0.get(&key.0).map(|entry| &entry.served)
    }

    /// [`FormTable::get`] for answering a request.
    ///
    /// # Errors
    /// `unknown-form` (404) with the forms there are.
    pub fn served(&self, form: &str) -> Result<&S, Failure> {
        self.get(form).ok_or_else(|| {
            let draws: Vec<&str> = self.0.keys().collect();
            let why = format!("this module draws {}", draws.join(", "));
            boxed(UNKNOWN_FORM, why, 404)
        })
    }
}

impl<S> Default for FormTable<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S> fmt::Debug for FormTable<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.0.keys()).finish()
    }
}

#[cfg(test)]
#[path = "forms_tests.rs"]
mod tests;
