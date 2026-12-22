//! The two ways a program reaches the wrapper, shared by the test files that run one body of assertions in both.
//!
//! Pattern: Strategy (`Link`: the capability called directly, a module linked in, and the same wrapper on a socket).
#![allow(dead_code)]

use crate::reach_support::at;
use std::rc::Rc;

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_way::Caller;
use fs_rpc::{PerConnection, Run, connect, serve_callers};
use tokio::sync::oneshot;

use crate::guarded_support::Notes;
use crate::guarded_support::held::Held;

/// What keeps a connection open.
pub type Open = (form_source::Client, Box<dyn std::any::Any>);

#[derive(Clone, Copy, Debug)]
pub enum Link {
    LinkedIn,
    Socket,
}

pub const BOTH: [Link; 2] = [Link::LinkedIn, Link::Socket];

impl Link {
    /// A connection to `g`, of the run `of` if one is given.
    pub async fn open(self, g: &Held<Notes>, of: Option<Rc<Run>>) -> Open {
        match self {
            Self::LinkedIn => {
                let caller = Caller::made_up("in-process", None);
                let client = match &of {
                    Some(r) => g.connect_run(&caller, r),
                    None => g.connect(&caller),
                };
                (client, Box::new(()))
            }
            Self::Socket => {
                let dir = tempfile::tempdir().unwrap();
                let path = dir.path().join("g.sock");
                let socket = at(&path).listen().await.unwrap();
                let (stop, stopped) = oneshot::channel::<()>();
                let until = async move {
                    let _ = stopped.await;
                };
                match of {
                    Some(r) => serve(socket, g.door(r), until),
                    // The same wrapper (module, ports, clock) as the one the test holds: `Door` hands every connection to it.
                    None => serve(
                        socket,
                        Door(g.connect(&Caller::made_up("on-socket", None))),
                        until,
                    ),
                }
                let c = connect::<form_source::Client>(&at(&path)).await.unwrap();
                let client = c.client.clone();
                (client, Box::new((c, stop, dir)))
            }
        }
    }
}

struct Door(form_source::Client);

impl PerConnection for Door {
    fn bootstrap(&mut self, _: &Caller) -> capnp::capability::Client {
        self.0.client.clone()
    }
}

fn serve<P: PerConnection + 'static>(
    socket: Box<dyn fs_kernel_way::Listener>,
    per: P,
    until: impl Future<Output = ()> + 'static,
) {
    tokio::task::spawn_local(async move { serve_callers(socket, per, until).await.unwrap() });
}
