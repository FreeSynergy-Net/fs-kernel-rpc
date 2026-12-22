//! The live proofs of ONE module.
//!
//! Pattern: Repository of short-lived rows. Memory only: nothing is stored or logged, a restart forgets every proof.
//! Deviation: no `get` - a row leaves the table only by being redeemed, by age, or with the connection that asked.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::kinds;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use fs_kernel_interfaces::module::{Actor, ConnectionMark, Refusal};
use fs_kernel_interfaces::object::{Proof, Redeem, Sight};
use fs_kernel_types::PersonRef;
use sha2::{Digest, Sha256};

/// How long a proof lives (rule 2). The one constant.
pub(super) const LIFETIME: Duration = Duration::from_secs(10);

/// The most live proofs of one asker over one connection (rule 5).
pub(super) const CAP: usize = 16;

/// The bytes from the system's random source a proof is made of (rule 7): 256 bit.
const RANDOM_BYTES: usize = 32;

/// Who asked: the stamp of the owner's own connection.
pub(super) struct Asker {
    pub(super) actor: Actor,
    pub(super) person: PersonRef,
    /// The mark of the asking connection: the cap counts by it, and the row dies with it.
    pub(super) connection: ConnectionMark,
}

struct Row {
    sight: Sight,
    asker: Asker,
    audience: String,
    born: Instant,
}

/// The rows, found by the SHA-256 of the text of the proof: the text itself is not kept.
#[derive(Default)]
pub(super) struct Table {
    rows: HashMap<[u8; 32], Row>,
    /// How far the tests moved the clock of the table.
    #[cfg(test)]
    pub(super) skew: Duration,
}

fn digest(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

impl Table {
    #[cfg_attr(not(test), allow(clippy::unused_self))] // the tests move the clock of THIS table
    fn now(&self) -> Instant {
        let now = Instant::now();
        #[cfg(test)]
        let now = now + self.skew;
        now
    }

    /// Drop what is too old or lost its connection, so the table never holds more than the living connections' caps.
    fn sweep(&mut self) {
        let now = self.now();
        self.rows.retain(|_, row| {
            now.duration_since(row.born) < LIFETIME && row.asker.connection.living()
        });
    }

    /// A new proof of `sight` for `audience`. No `await` in here, so the cap cannot be passed twice.
    ///
    /// # Errors
    /// `too-many-proofs` 429: the cap; `internal` 500: the system gave no random bytes (no proof then).
    pub(super) fn issue(
        &mut self,
        sight: Sight,
        audience: String,
        asker: Asker,
    ) -> Result<Proof, Refusal> {
        self.sweep();
        let live = self
            .rows
            .values()
            .filter(|row| row.asker.connection.same(&asker.connection))
            .count();
        if live >= CAP {
            return Err(Refusal::saying(&kinds::TOO_MANY_PROOFS, ""));
        }
        let mut random = [0_u8; RANDOM_BYTES];
        getrandom::fill(&mut random).map_err(|_| Refusal::saying(&kinds::INTERNAL, "random"))?;
        let text = hex::encode(random);
        let proof = Proof::new(&text).ok_or_else(|| Refusal::saying(&kinds::INTERNAL, "proof"))?;
        let born = self.now();
        self.rows.insert(
            digest(&text),
            Row {
                sight,
                asker,
                audience,
                born,
            },
        );
        Ok(proof)
    }

    /// The sight, if `audience` is who the proof was meant for and the redeemer's statement matches the row. The audience
    /// uses the proof up, match or not (rule 2); anyone else, and an unknown proof, change nothing. `None` = no identity.
    ///
    /// ONE path for every answer: every comparison is made, none returns early.
    #[allow(clippy::needless_bitwise_bool)] // on purpose: no comparison is skipped
    pub(super) fn redeem(&mut self, audience: Option<&str>, redeem: &Redeem) -> Option<Sight> {
        self.sweep();
        let key = digest(redeem.proof().expose());
        let found = self.rows.get(&key);
        let meant = found.is_some_and(|row| audience == Some(row.audience.as_str()));
        let same = found.is_some_and(|row| {
            (&row.sight == redeem.expected())
                & (row.asker.actor == redeem.actor())
                & (&row.asker.person == redeem.person())
        });
        let used = meant.then(|| self.rows.remove(&key)).flatten();
        used.filter(|_| same).map(|row| row.sight)
    }
}
