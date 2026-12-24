//! A service with doors of its own: what the shell hands it, and when it does not ask at all. The doors answer an error
//! on purpose, so nothing is left serving.

mod support;

use std::cell::RefCell;
use std::io;
use std::path::Path;
use std::process::ExitCode;

use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::owner::LocalOwner;
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_service_shell::{
    DeclarationFile, DoorStart, ModuleName, ModuleService, Words, serve,
};
use fs_kernel_types::PersonRef;
use fs_kernel_way::Caller;
use fs_rpc::handled::Handled;
use fs_rpc::{OwnerService, ServerIdentity, Start, own_user_id};
use support::{ME, Me, NoMe, Note};

/// What `doors` was handed: the folder, the owner, who is a person (own user, a stranger).
#[derive(Debug, PartialEq)]
struct Handed {
    data: fs_kernel_trusted_path::PrivateDataDir,
    owner: Option<PersonRef>,
    own: Option<Actor>,
    stranger: Option<Actor>,
}

#[derive(Default)]
struct Own(RefCell<Vec<Handed>>, &'static str);

impl ModuleService for Own {
    fn module(&self) -> ModuleName {
        ModuleName::new("own")
    }
    fn identity(&self) -> ServerIdentity {
        ServerIdentity::new("fs-own-service", "0.0.0")
    }
}

impl DoorStart for Own {
    type Doors = OwnerService<Handled<Note>>;

    fn declaration(&self) -> DeclarationFile {
        DeclarationFile(self.1)
    }

    fn doors(&self, start: &Start) -> impl Future<Output = io::Result<Self::Doors>> {
        let ports = start.ports_with(|_: &Caller| Some(person(ME)));
        let actor = |id: String| {
            let seat = ports.seat(&Caller::made_up(id, None), None);
            seat.map(|s| s.context().actor())
        };
        self.0.borrow_mut().push(Handed {
            data: start.data().clone(),
            owner: start.owner().cloned(),
            own: own_user_id().and_then(actor),
            stranger: actor("4000000001".into()),
        });
        std::future::ready(Err(io::Error::other("seen enough")))
    }
}

fn run(own: &Own, dir: &Path, extra: &[&str], owner: &dyn LocalOwner) -> (ExitCode, String) {
    let words: Words = [
        "--socket".into(),
        dir.join("s").into_os_string(),
        "--data".into(),
        dir.join("data").into_os_string(),
    ]
    .into_iter()
    .chain(extra.iter().map(Into::into))
    .collect();
    let mut err = Vec::new();
    let got = serve(own, words, owner, &mut err);
    (got, String::from_utf8(err).unwrap())
}

#[test]
fn doors_of_its_own_get_the_checked_folder_the_owner_and_only_the_own_user_as_a_person() {
    let dir = tempfile::tempdir().unwrap();
    let own = Own::default();
    let (_, said) = run(&own, dir.path(), &[], &Me);
    assert!(said.contains("seen enough"), "{said}");
    let want = Handed {
        // The checked folder is what `PrivateDataDir::prepare` hands out (on Windows not the `\\?\` form of `canonicalize`).
        data: fs_kernel_trusted_path::PrivateDataDir::prepare(
            &dir.path().join("data"),
            &fs_rpc::host_folder_check(),
        )
        .unwrap(),
        owner: Some(person(ME)),
        own: Some(Actor::Person),
        stranger: Some(Actor::Bot),
    };
    assert_eq!(*own.0.borrow(), vec![want]);
}

#[test]
fn without_an_owner_its_doors_are_never_asked() {
    let dir = tempfile::tempdir().unwrap();
    let own = Own::default();
    let (got, _) = run(&own, dir.path(), &[], &NoMe);
    assert_eq!(format!("{got:?}"), format!("{:?}", ExitCode::FAILURE));
    assert!(own.0.borrow().is_empty());
    assert!(!dir.path().join("s").exists() && !dir.path().join("data").exists());
}

#[test]
fn a_service_without_a_sample_serves_none() {
    let dir = tempfile::tempdir().unwrap();
    let own = Own::default();
    let (got, said) = run(&own, dir.path(), &["--sample"], &NoMe);
    assert_eq!(format!("{got:?}"), format!("{:?}", ExitCode::FAILURE));
    assert!(said.contains("no sample"), "{said}");
    assert!(own.0.borrow().is_empty() && !dir.path().join("data").exists());
}

const OPTIONAL: &str = r#"{"owner":"optional","commands":[]}"#;

#[test]
fn a_declaration_that_says_anything_else_keeps_the_owner_required() {
    for text in [r#"{"commands":[]}"#, r#"{"owner":"required"}"#, "not json"] {
        let dir = tempfile::tempdir().unwrap();
        let own = Own(RefCell::default(), text);
        let (got, _) = run(&own, dir.path(), &[], &NoMe);
        assert_eq!(format!("{got:?}"), format!("{:?}", ExitCode::FAILURE));
        assert!(own.0.borrow().is_empty(), "{text}");
        assert!(!dir.path().join("s").exists() && !dir.path().join("data").exists());
    }
}

#[test]
fn with_an_optional_owner_the_doors_get_none_and_no_one_is_made_up() {
    let dir = tempfile::tempdir().unwrap();
    let own = Own(RefCell::default(), OPTIONAL);
    let (_, said) = run(&own, dir.path(), &[], &NoMe);
    assert!(said.contains("serving without an owner"), "{said}");
    let handed = own.0.borrow();
    assert_eq!(handed.len(), 1);
    assert_eq!(handed[0].owner, None);
    assert_eq!(handed[0].stranger, Some(Actor::Bot));
}

#[test]
fn an_optional_owner_that_is_there_is_handed_over() {
    let dir = tempfile::tempdir().unwrap();
    let own = Own(RefCell::default(), OPTIONAL);
    let (_, said) = run(&own, dir.path(), &[], &Me);
    assert!(!said.contains("without an owner"), "{said}");
    assert_eq!(own.0.borrow()[0].owner, Some(person(ME)));
}

/// A data folder that is a link is refused at the serve, before any door is asked (L1/m4; hand mutant: the doors path takes
/// `start.data()` as a raw path without the check).
#[cfg(unix)]
#[test]
fn a_data_folder_that_is_not_private_is_refused_and_no_door_is_asked() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real");
    std::fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink(&real, dir.path().join("data")).unwrap();
    let own = Own::default();
    let (got, said) = run(&own, dir.path(), &[], &Me);
    assert_eq!(format!("{got:?}"), format!("{:?}", ExitCode::FAILURE));
    assert!(said.contains("symlink"), "{said}");
    assert!(own.0.borrow().is_empty(), "no door was asked");
}
