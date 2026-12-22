# Changelog

Version = tag (`fs-rpc-v<x.y.z>`).

## Unreleased (0.15.0, breaking, branch next/0.15)

- **Removed (breaking): `fs_rpc::Clock` (`Rc<dyn Fn() -> Utc>`); the door holds the shared `fs_types::Clock` (`Arc<dyn Clock>`: the trait is `Send + Sync`, so `Arc` is fine in the door and spares closure wrappers; every golden wire file stays byte-equal).** `Ports::with_clock`, `Guarded::with_clock`, `Start::with_clock` and `Composition::with_clock` take `Arc<dyn fs_types::Clock>` instead of a closure; `Start::clock()` returns it. A caller that passed a closure uses `fs_types::SystemClock` / `FixedClock` or its own `Clock` impl (the test doubles `StepClock` and `TickClock` in `tests/guarded_support/clock.rs` show the shape; they are `Send + Sync`, no `Cell`). Consumers change in the same wave (fs-kernel-forms, fs-forms-layout and layouts-rpc tests). Written with AI help, Claude Sonnet 5.5.
- **Removed (breaking): `Expected::other_program_reason` (deprecated since 0.0.3; the typed cause is `RestartCause::OtherProgram`, a window shows the `RpcError`).** Checked: no use in any kernel repo head. Written with AI help, Claude Sonnet 5.5.

## 0.14.4

- Unchanged since the lockstep release; from here on this crate versions on its own. The history before this point is in the root CHANGELOG.md.
