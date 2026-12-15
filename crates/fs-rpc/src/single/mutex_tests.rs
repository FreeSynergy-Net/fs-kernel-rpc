//! The real mutex: held once, refused to a second taker on another thread, free again after the drop. Windows only (runs in the
//! `windows` CI job; not run on the machine this was written on).
//! Pattern: Test (two threads stand for two starters; the mutex belongs to a thread, so the second taker needs its own).

use super::{NamedMutex, StartGate};
use crate::single::session::SessionName;
use crate::transport::Owner;

fn unique(tag: &str) -> SessionName {
    let owner = Owner::of_this_process().expect("this process has a user");
    SessionName::of(
        &owner,
        std::path::Path::new(&format!("mutex-test-{tag}-{}", std::process::id())),
    )
}

#[test]
fn one_holder_at_a_time_and_the_lock_comes_back_after_the_drop() {
    let name = unique("one");
    let first = NamedMutex
        .try_take(&name)
        .unwrap()
        .expect("a free lock is taken");
    let name2 = name.clone();
    let other = std::thread::spawn(move || NamedMutex.try_take(&name2).unwrap().is_some());
    assert!(
        !other.join().unwrap(),
        "a second starter on another thread must not get it"
    );
    drop(first);
    let name3 = name.clone();
    let again = std::thread::spawn(move || NamedMutex.try_take(&name3).unwrap().is_some());
    assert!(again.join().unwrap(), "after the drop it is free again");
}

#[test]
fn two_programs_have_two_locks() {
    let a = NamedMutex.try_take(&unique("a")).unwrap();
    let b = NamedMutex.try_take(&unique("b")).unwrap();
    assert!(a.is_some() && b.is_some());
}
