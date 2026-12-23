# Changelog

Version = tag (`fs-rpc-v<x.y.z>`).

## Unreleased

- Changed (API, rides 0.16.0; AI-written, Claude Sonnet 5.5, c11; card N1b): `Reach::companion` takes the closed word `fs_kernel_way::CompanionPart` (`Beat`), not free text; no `&str` is left in the signatures of the second place.

- Changed (internal; AI-written, Claude Sonnet 5.5, c11): the Unix heartbeat client has the same injectable check as the server (`exchange_with(.., admit)`; the default asks the user of the process behind the socket). Row `a_server_that_is_not_this_user_is_not_believed` (hand mutant: the check is not asked). No behaviour change.

- Changed (behaviour; AI-written, Claude Sonnet 5.5, c11; work item #9): the heartbeat sockets are on the Way port. The place of the heartbeat is the second address its way makes (`Reach::companion("beat")`, `Way::companion`), never a path or pipe name built by the caller: the Unix server and client and the Windows pipe (`transport/windows/beat.rs` takes a `WayAddress`) use it; a way with no second place answers `Unsupported` (no heartbeat). The file next to the socket is now `<socket>.beat` (the default of the way; before `<stem>.beat`); the Windows pipe name of a pipe address stays `<pipe>.beat`. `companion_path` stays for the lease and log files (#8). Rows `tests/rpc_heartbeat_way.rs`.

- Changed (breaking, rides 0.16.0; AI-written, Claude Sonnet 5.5, c8; work item #7 slice S1): `fs_rpc::UnixWay` is removed (no re-export); the Unix way is the crate `fs-os-unix-way` (repo fs-os-unix), a dev-dependency of the tests of this crate. `server_pid` asks the way for the pid of the link's caller.

## 0.15.0

- This breaking release carries the whole wave of the way port: the door takes the Way port (`Way`, `Listener`, `Link`, `Reach`; `Endpoint`, `System`, `BoundSocket`, `Accepted`, `SystemWay`, `system_way` removed), a sealed `Caller` (in the new crate `fs-kernel-way`), UTF-8 sockets, `PrivateDataDir`, the removal of the settings floor names, the trusted-path rename, the `fs-types` -> `fs-kernel-types` switch and more: the full list is in the root CHANGELOG 0.15.0. The two items below are only the first two of it.
- **Removed (breaking): `fs_rpc::Clock` (`Rc<dyn Fn() -> Utc>`); the door holds the shared `fs_types::Clock` (`Arc<dyn Clock>`: the trait is `Send + Sync`, so `Arc` is fine in the door and spares closure wrappers; every golden wire file stays byte-equal).** `Ports::with_clock`, `Guarded::with_clock`, `Start::with_clock` and `Composition::with_clock` take `Arc<dyn fs_types::Clock>` instead of a closure; `Start::clock()` returns it. A caller that passed a closure uses `fs_types::SystemClock` / `FixedClock` or its own `Clock` impl (the test doubles `StepClock` and `TickClock` in `tests/guarded_support/clock.rs` show the shape; they are `Send + Sync`, no `Cell`). Consumers change in the same wave (fs-kernel-forms, fs-forms-layout and layouts-rpc tests). Written with AI help, Claude Sonnet 5.5.
- **Removed (breaking): `Expected::other_program_reason` (deprecated since 0.0.3; the typed cause is `RestartCause::OtherProgram`, a window shows the `RpcError`).** Checked: no use in any kernel repo head. Written with AI help, Claude Sonnet 5.5.

## 0.14.4

- Unchanged since the lockstep release; from here on this crate versions on its own. The history before this point is in the root CHANGELOG.md.
