# Changelog

Version = tag (`fs-kernel-providers-v<x.y.z>`).

## 0.15.1

- Changed (dependency; AI-written, Claude Sonnet 5.5): requires `fs-kernel-trusted-path` 0.14.7 from the registry (was the path member at 0.14.5); no code change. Released with the wave of the root CHANGELOG 0.18.0.

## 0.15.0

- Removed (breaking; AI-written, Claude Sonnet 5.5, c1; move 8 row 11 of TABLE-move8-one-types): `Clock` (`now() -> Instant`) and `SystemClock` of the ports; `InstalledProviders::new` takes a `Box<dyn fs_kernel_types::Monotonic>` and `standard()` uses `SystemMonotonic::start()`. No adapter, no alias.
- Changed (AI-written, Claude Sonnet 5.5, c1; details: root CHANGELOG 0.15.0): the types come from `fs-kernel-types` (the rename of fs-types, minimum 0.2.5) and the trusted-path crate is `fs-kernel-trusted-path` (rename, requirement 0.14.5).

## 0.14.4

- Unchanged since the lockstep release; from here on this crate versions on its own. The history before this point is in the root CHANGELOG.md.
