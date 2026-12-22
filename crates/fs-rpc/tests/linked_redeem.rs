//! `hold_linked`: the DOOR of a module redeems, over the links of the modules it needs, stamped with ITS OWN provider key.
//!
//! Pattern: Test double (Fake + Spy) - `a` owns a note and issues one proof per audience; `b` and `c` are sent commands
//! with a `sees` parameter. Counter-proof (mutant, run by hand): `redeemer_for(need, ..)` in `linked/hold.rs`.

mod guarded_support;
mod reach_support;
mod typed_support;

use crate::typed_support::{facts, key, kind, sight};
use std::collections::BTreeMap;
use std::io;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use capnp::capability::Client;
use fs_kernel_interfaces::module::{Actor, Declaration};
use fs_kernel_interfaces::object::{Command, Dispatch, Keyed, Proof, ProofAsk, Registry};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::PersonRef;
use fs_kernel_way::Caller;
use fs_rpc::handled::ReadForms;
use fs_rpc::{
    CatalogFile, Composition, FixedActor, FixedPerson, Guarded, Linked, Made, Maker, PerConnection,
    Redeemable, Start, hold_linked,
};
use futures::future::LocalBoxFuture;
use guarded_support::client::ALICE;
use guarded_support::{CREATE, Notes, Rules};

/// The proofs `a` issued, by audience.
type Issued = Arc<Mutex<BTreeMap<&'static str, Proof>>>;
/// Per module: whether each of its commands went through.
type Got = Arc<Mutex<BTreeMap<&'static str, Vec<bool>>>>;

struct TestMaker {
    key: &'static str,
    needs: &'static [&'static str],
    /// Owns notes: the provider key of its door.
    owns: Option<&'static str>,
    /// The audiences whose proof this module is sent, in this order.
    sent: &'static [&'static str],
    issued: Issued,
    got: Got,
}

struct TestModule {
    door: Guarded<Notes>,
    me: Option<PersonRef>,
    /// A proof dies with the connection that asked for it.
    _asker: Linked<Notes>,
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

impl TestMaker {
    fn door(&self, start: &Start) -> Guarded<Notes> {
        let ports = start.ports_with(FixedPerson(person(ALICE)));
        let mut notes = Notes::new(Rules::default());
        if let Some(provider) = self.owns {
            notes.provider = provider;
            let forms = ReadForms::new("notes@1.0.0", "notes@1.0.0");
            return Guarded::new(notes, ports).provable("Note", &forms);
        }
        let comment = facts(CREATE, "Comment", "Create").seeing("target", "kind");
        notes.declared = Declaration::of(vec![comment]).unwrap();
        Guarded::new(notes, ports)
    }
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
            let door = self.door(&start);
            let seat = door
                .ports()
                .seat(&Caller::made_up("in-process", None), None);
            let asker = door.linked(seat.map(Rc::new));
            if self.key == "a" {
                let create = Command::new(kind("Note"), "Create", &key(CREATE));
                asker.send(create).await.unwrap();
                let sight = sight("Note", "note-1", "get");
                for audience in ["a", "b", "c"] {
                    let ask = ProofAsk::new(sight.clone(), audience);
                    let proof = asker.prove(ask).await.unwrap();
                    self.issued.lock().unwrap().insert(audience, proof);
                }
            }
            for audience in self.sent {
                let proof = self.issued.lock().unwrap()[audience].clone();
                let command = Command::new(kind("Comment"), "Create", &key(CREATE))
                    .arg("target", "note-1")
                    .arg("kind", "Note")
                    .proving("target", proof);
                let passed = asker.send(command).await.is_ok();
                let mut got = self.got.lock().unwrap();
                got.entry(self.key).or_default().push(passed);
            }
            Ok(Box::new(TestModule {
                door,
                me: Some(person(ALICE)),
                _asker: asker,
            }) as Box<dyn Made>)
        })
    }
}

type Spec = (
    &'static str,
    &'static [&'static str],
    Option<&'static str>,
    &'static [&'static str],
);

fn held(specs: &[Spec]) -> (io::Result<()>, Got) {
    let (issued, got) = (Issued::default(), Got::default());
    let mut makers: Registry<dyn Maker> = Registry::new();
    for &(key, needs, owns, sent) in specs {
        makers
            .register(Box::new(TestMaker {
                key,
                needs,
                owns,
                sent,
                issued: issued.clone(),
                got: got.clone(),
            }))
            .unwrap();
    }
    let root = tempfile::tempdir().unwrap();
    let mut composition = Composition::new("a", move |key| root.path().join(key));
    for &(key, ..) in specs {
        composition = composition.with_link_actor(key, FixedActor(Actor::Person));
    }
    let held = hold_linked(composition, Arc::new(makers)).map(drop);
    (held, got)
}

/// `b` needs `a`: its door shows what is meant for `b` and nothing meant for `a`. `c` needs nothing: it has no owner to
/// ask, whatever it is sent.
#[test]
fn a_door_redeems_only_for_its_own_key_and_only_at_what_it_needs() {
    let (held, got) = held(&[
        ("a", &[], Some("test.a"), &[]),
        ("b", &["a"], None, &["a", "b"]),
        ("c", &[], None, &["c"]),
    ]);
    held.unwrap();
    assert_eq!(
        *got.lock().unwrap(),
        BTreeMap::from([("b", vec![false, true]), ("c", vec![false])])
    );
}

/// Two needed modules that claim one kind: nobody is believed, the program does not start.
#[test]
fn two_owners_of_one_kind_refuse_the_start() {
    let (held, got) = held(&[
        ("a", &[], Some("test.a"), &[]),
        ("x", &[], Some("test.x"), &[]),
        ("y", &["a", "x"], None, &[]),
    ]);
    assert_eq!(held.unwrap_err().kind(), io::ErrorKind::InvalidInput);
    assert!(got.lock().unwrap().is_empty());
}
