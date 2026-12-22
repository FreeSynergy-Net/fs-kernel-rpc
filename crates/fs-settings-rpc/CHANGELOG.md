# Changelog

Version = tag (`fs-settings-rpc-v<x.y.z>`).

## 0.15.0

- Changed (AI-written, Claude Sonnet 5.5, c1; details: root CHANGELOG 0.15.0; `publish = false`, tagged but not published): requires `fs-rpc` and `fs-kernel-way` 0.15.0; its in-process caller is `Caller::in_process()` and the program's own caller `own_caller()` (a `Caller` is sealed); the types come from `fs-kernel-types` (minimum 0.2.5).

## 0.14.4

- Unchanged since the lockstep release; from here on this crate versions on its own. The history before this point is in the root CHANGELOG.md.
