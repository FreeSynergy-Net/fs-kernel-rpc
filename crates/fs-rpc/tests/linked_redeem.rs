//! `hold_linked`: the redeem-only link a module is handed is stamped with ITS OWN provider key, not the needed one.
//!
//! Pattern: Test double (Fake + Spy) - `a` owns a note and issues two proofs, `b` redeems both over its link to `a`.
//! Counter-proof (mutant, run by hand): `redeemer_for(need, ..)` in `linked/hold.rs`.

mod guarded_support;

use std::io;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use capnp::capability::Client;
use fs_interfaces::module::Actor;
use fs_interfaces::object::{Command, Dispatch, Keyed, Proof, ProofAsk, Redeem, Registry, Sight};
use fs_interfaces::owner::fake::person;
use fs_rpc::handled::ReadForms;
use fs_rpc::{
    Caller, CatalogFile, Composition, FixedPerson, Guarded, Linked, Made, Maker, OsUserIsPerson,
    PerConnection, Redeemable, Start, hold_linked,
};
use fs_types::PersonRef;
use futures::future::LocalBoxFuture;
use guarded_support::client::ALICE;
use guarded_support::{CREATE, Notes, Rules};

/// What `a` issued: one proof meant for `b`, one meant for `a`.
type Issued = Arc<Mutex<Option<(Proof, Proof)>>>;
/// What `b` got back for (the proof meant for `a`, the proof meant for `b`).
type Got = Arc<Mutex<Option<(bool, bool)>>>;

struct TestMaker {
    key: &'static str,
    needs: &'static [&'static str],
    issued: Issued,
    got: Got,
}

struct TestModule {
    door: Guarded<Notes>,
    me: Option<PersonRef>,
    /// A proof dies with the connection that asked for it.
    _asker: Option<Linked<Notes>>,
}

impl PerConnection for TestModule {
    fn bootstrap(&mut self, caller: &Caller) -> Client {
        self.door.bootstrap(caller)
    }
}

impl Made for TestModule {
    fn me(&self) -> Option<PersonRef> {
        self.me.clone()
    }

    fn redeemable(&self) -> Option<&dyn Redeemable> {
        Some(&self.door)
    }
}

impl Keyed for TestMaker {
    fn key(&self) -> &str {
        self.key
    }
}

fn sight() -> Sight {
    Sight::new("Note", "note-1", "get").unwrap()
}

impl Maker for TestMaker {
    fn needs(&self) -> &[&str] {
        self.needs
    }

    fn catalog(&self) -> &'static [CatalogFile] {
        &[]
    }

    fn make(&self, start: Start) -> LocalBoxFuture<'_, io::Result<Box<dyn Made>>> {
        Box::pin(async move {
            let ports = start.ports_with(FixedPerson(person(ALICE)));
            let forms = ReadForms::new("notes@1.0.0", "notes@1.0.0");
            let door = Guarded::new(Notes::new(Rules::default()), ports).provable("Note", &forms);
            let asker = if let Some(owner) = start.link("a") {
                let (for_b, for_a) = self.issued.lock().unwrap().clone().unwrap();
                let redeem = |proof| Redeem::new(proof, sight(), Actor::Person, person(ALICE));
                // The foreign one first: refusing it must not depend on the own one.
                let foreign = owner.redeem(redeem(for_a)).await.is_ok();
                let own = owner.redeem(redeem(for_b)).await.is_ok();
                *self.got.lock().unwrap() = Some((foreign, own));
                None
            } else {
                let seat = door.ports().seat(&Caller::new("in-process", None), None);
                let asker = door.linked(seat.map(Rc::new));
                asker
                    .send(Command::new("Note", "Create", CREATE))
                    .await
                    .unwrap();
                let for_b = asker.prove(ProofAsk::new(sight(), "b")).await.unwrap();
                let for_a = asker.prove(ProofAsk::new(sight(), "a")).await.unwrap();
                *self.issued.lock().unwrap() = Some((for_b, for_a));
                Some(asker)
            };
            Ok(Box::new(TestModule {
                door,
                me: Some(person(ALICE)),
                _asker: asker,
            }) as Box<dyn Made>)
        })
    }
}

#[test]
fn a_linked_module_redeems_only_what_is_meant_for_its_own_key() {
    let (issued, got) = (Issued::default(), Got::default());
    let mut makers: Registry<dyn Maker> = Registry::new();
    for (key, needs) in [("a", &[] as &'static [&'static str]), ("b", &["a"])] {
        makers
            .register(Box::new(TestMaker {
                key,
                needs,
                issued: issued.clone(),
                got: got.clone(),
            }))
            .unwrap();
    }
    let composition = Composition::new("a", |key| std::path::PathBuf::from("unused").join(key))
        .with_actor(OsUserIsPerson);
    let _held = hold_linked(composition, Arc::new(makers)).unwrap();
    assert_eq!(*got.lock().unwrap(), Some((false, true)));
}
