//! Whether a service may start while there is no "me".
//!
//! Pattern: Value Object - read from the declaration of the module (data); no code of a module can state it. The default,
//! and the answer to everything unreadable, is "the owner is required".

use fs_kernel_interfaces::owner::{LocalOwner, OwnerProblem};
use fs_kernel_types::PersonRef;

/// Pattern: Value Object - the declaration file of a module (`include_str!("../data/commands.json")`). The shell reads
/// only its top-level `"owner"`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeclarationFile(pub &'static str);

/// Pattern: Value Object - what a declaration says about the owner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct OwnerNeed {
    may_start_without: bool,
}

impl OwnerNeed {
    /// Only the exact `"owner": "optional"` at the top opens anything.
    pub(crate) fn declared(file: DeclarationFile) -> Self {
        let root = serde_json::from_str::<serde_json::Value>(file.0).ok();
        let word = root.as_ref().and_then(|r| r.get("owner")?.as_str());
        Self {
            may_start_without: word == Some("optional"),
        }
    }

    /// Ask `source` once. `Ok((None, Some(why)))`: no owner, and the start goes on without one.
    pub(crate) fn ask(
        self,
        source: &dyn LocalOwner,
    ) -> Result<(Option<PersonRef>, Option<OwnerProblem>), OwnerProblem> {
        match source.owner() {
            Ok(me) => Ok((Some(me), None)),
            Err(why) if self.may_start_without => Ok((None, Some(why))),
            Err(why) => Err(why),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DeclarationFile, OwnerNeed};

    #[test]
    fn only_the_exact_word_at_the_top_makes_the_owner_optional() {
        for text in [
            "",
            "{",
            "[]",
            r#""optional""#,
            r#"{"commands":[]}"#,
            r#"{"owner":"required"}"#,
            r#"{"owner":"Optional"}"#,
            r#"{"owner":" optional"}"#,
            r#"{"owner":true}"#,
            r#"{"owner":["optional"]}"#,
            r#"{"Owner":"optional"}"#,
            r#"{"commands":[{"owner":"optional"}]}"#,
        ] {
            let need = OwnerNeed::declared(DeclarationFile(text));
            assert_eq!(need, OwnerNeed::default(), "{text}");
        }
        let open = OwnerNeed::declared(DeclarationFile(r#"{"owner":"optional","commands":[]}"#));
        assert!(open.may_start_without);
        assert!(!OwnerNeed::default().may_start_without);
    }
}
