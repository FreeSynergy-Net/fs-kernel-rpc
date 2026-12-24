# Changelog

Version = tag (`fs-rpc-v<x.y.z>`).

## 0.18.0

Working version on the train branch `next/0.18` (no tag before the release head S5; the lines below are the breaking and fixing work of the split, one head each). semver-checks compares with the registry 0.17.0, a major step.

- Added (split P4, A4 R3; AI-written, Claude Sonnet 5.5, c1): `HangTimes::from_data(ping, no_beat, no_progress, no_tick)` builds the limits of a hang policy that comes as DATA (the starter's file) and REFUSES a value below its floor (`FLOOR_PING` 500 ms, `FLOOR_NO_BEAT` 10 s, `FLOOR_NO_PROGRESS` 90 s, `FLOOR_NO_TICK` 10 s, the plan's defaults) or a `ping` that is not below `no_beat`, with `PolicyRefused`; never clamped silently. Data may only raise the limits. Hand-built `HangTimes` (tests, constants) are unchanged.
- Removed (BREAKING, split P8; AI-written, Claude Sonnet 5.5, c1): `fs_rpc::catalog::CatalogServer` (and its test) is deleted: it answered `TypeCatalog.describe` from a registry, and no live repo uses it (the programs that serve a catalog use `fs_types::describe::CatalogServer`, which is not this one). Every consumer of the old path moves in the 0.18.0 pin wave; there is no re-export.
- Fixed (AI-written, Claude Sonnet 5.5, c1): a socket link (`Dial`) forgets its held connection on ANY transport-level error (capnp `Failed`, `Overloaded`, ...), not only `Disconnected`; a refusal the neighbour's door wrote, or a missing method, keeps it. It was asked again at every ask until the limit.

- Tests (AI-written, Claude Sonnet 5.5, c1): the mode re-check of `prepare_private` after the change now has rows: the step is `tighten` over a `Folder` trait, and a double whose file system ignores `chmod` must be refused with `Mode` (hand mutant: removing the re-read fails the row). No change of behaviour.

## 0.17.0

- Changed (BREAKING, dependency; AI-written, Claude Sonnet 5.5, c1): moves onto fs-kernel-interfaces 0.9.0 (and the dev-dependency fs-kernel-module 0.9.0): `module::Caller::Connection` now holds the measured `fs_kernel_way::Caller` instead of `{ system_id, system_name }`. The seat of a served connection is made from the caller as measured; the in-process read link of a run uses `fs_kernel_way::Caller::in_process()` (before: the id `run-link:<run id>`, which no rule read). Nothing else changed in the code of this crate. The tag fs-rpc-v0.16.0 (on interfaces 0.8.6) stays; use 0.17.0 with interfaces 0.9.

## 0.16.0

- Changed (behaviour, fix; AI-written, Claude Sonnet 5.5, c1; Advisor3 K3): `Spend::end` (the end of an instance) no longer reports "ended" when its terminate closure panics: the panic puts the state to a refused end (`EndRefused::Unknown`), so a later call is refused again instead of answering Ok. Row: `an_end_that_panics_is_not_ended`.
- Changed (behaviour, fix; AI-written, Claude Sonnet 5.5, c11; Advisor1 M1 of #8): the Windows instance no longer fails open: a refused end (another user, another program, this process) is remembered, and a second `end()` is refused the same way, never "ended already" (the process handle is consumed by the first call; `spend::Spend` keeps the answer). `RestartCause::CannotTerminate.pid` is an `Option<u32>` (no number from the way is `None`, not 0; the `pid` parameter of the coded error is left out then). Rows `spend::tests::a_refused_end_is_refused_again_and_an_ended_one_stays_ended` (Linux) and the second call in `windows/tests.rs` (compiled by the Windows check).

- Changed (behaviour) / Removed (breaking, rides 0.16.0; AI-written, Claude Sonnet 5.5, c11; work item #8): the instances and the stop request go through the way. The handshake ends an old server through `Way::instances().find(..)` and `Instance::end(&ExpectedProgram::SameUserOnly)` (a pidfd on Linux, proof and signal through the handle); an instance the system cannot prove (`EndRefused::Unknown`) is `TooOldToStop` and nothing is ended; a refusal names its reason (`CannotTerminate`). `run_until_signal*` asks `Way::stop_signal().register()` (a way with none: `Unsupported`). Removed from fs-rpc, no alias: `companion_path` (use `Reach::companion(CompanionPart::Lease | Log)`), and the private `server_pid`, `terminate`, `stop_signal`, `end_server_holding` and the Unix `companion`. The Windows side stays in `transport/windows` behind the same traits (`instances.rs`, `stop.rs`, `Way::companion` for the lease and log files); the Unix side is in `fs-os-unix-way`. Rows `tests/rpc_handshake.rs` (`an_instance_the_system_cannot_prove_is_too_old_to_stop_and_nothing_is_started`, `an_instance_of_another_user_is_a_refusal_to_terminate_with_its_reason`), `tests/rpc_stop_signal_way.rs`, `tests/rpc_stop.rs`.

- Changed (API, rides 0.16.0; AI-written, Claude Sonnet 5.5, c11; card N1b): `Reach::companion` takes the closed word `fs_kernel_way::CompanionPart` (`Beat`), not free text; no `&str` is left in the signatures of the second place.

- Changed (internal; AI-written, Claude Sonnet 5.5, c11): the Unix heartbeat client has the same injectable check as the server (`exchange_with(.., admit)`; the default asks the user of the process behind the socket). Row `a_server_that_is_not_this_user_is_not_believed` (hand mutant: the check is not asked). No behaviour change.

- Changed (behaviour; AI-written, Claude Sonnet 5.5, c11; work item #9): the heartbeat sockets are on the Way port. The place of the heartbeat is the second address its way makes (`Reach::companion(CompanionPart::Beat)`, `Way::companion`), never a path or pipe name built by the caller: the Unix server and client and the Windows pipe (`transport/windows/beat.rs` takes a `WayAddress`) use it; a way with no second place answers `Unsupported` (no heartbeat). The file next to the socket is now `<socket>.beat` (the default of the way; before `<stem>.beat`); the Windows pipe name of a pipe address stays `<pipe>.beat`. `companion_path` stays for the lease and log files (#8). Rows `tests/rpc_heartbeat_way.rs`.

- Changed (breaking, rides 0.16.0; AI-written, Claude Sonnet 5.5, c8; work item #7 slice S1): `fs_rpc::UnixWay` is removed (no re-export); the Unix way is the crate `fs-os-unix-way` (repo fs-os-unix), a dev-dependency of the tests of this crate. `server_pid` asks the way for the pid of the link's caller.

## 0.15.0

- This breaking release carries the whole wave of the way port: the door takes the Way port (`Way`, `Listener`, `Link`, `Reach`; `Endpoint`, `System`, `BoundSocket`, `Accepted`, `SystemWay`, `system_way` removed), a sealed `Caller` (in the new crate `fs-kernel-way`), UTF-8 sockets, `PrivateDataDir`, the removal of the settings floor names, the trusted-path rename, the `fs-types` -> `fs-kernel-types` switch and more: the full list is in the root CHANGELOG 0.15.0. The two items below are only the first two of it.
- **Removed (breaking): `fs_rpc::Clock` (`Rc<dyn Fn() -> Utc>`); the door holds the shared `fs_types::Clock` (`Arc<dyn Clock>`: the trait is `Send + Sync`, so `Arc` is fine in the door and spares closure wrappers; every golden wire file stays byte-equal).** `Ports::with_clock`, `Guarded::with_clock`, `Start::with_clock` and `Composition::with_clock` take `Arc<dyn fs_types::Clock>` instead of a closure; `Start::clock()` returns it. A caller that passed a closure uses `fs_types::SystemClock` / `FixedClock` or its own `Clock` impl (the test doubles `StepClock` and `TickClock` in `tests/guarded_support/clock.rs` show the shape; they are `Send + Sync`, no `Cell`). Consumers change in the same wave (fs-kernel-forms, fs-forms-layout and layouts-rpc tests). Written with AI help, Claude Sonnet 5.5.
- **Removed (breaking): `Expected::other_program_reason` (deprecated since 0.0.3; the typed cause is `RestartCause::OtherProgram`, a window shows the `RpcError`).** Checked: no use in any kernel repo head. Written with AI help, Claude Sonnet 5.5.

## 0.14.4

- Unchanged since the lockstep release; from here on this crate versions on its own. The history before this point is in the root CHANGELOG.md.
