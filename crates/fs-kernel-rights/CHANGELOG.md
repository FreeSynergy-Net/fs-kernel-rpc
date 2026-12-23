# Changelog

Version = tag (`fs-kernel-rights-v<x.y.z>`).

## 0.16.0

- Changed (BREAKING, dependency; AI-written, Claude Sonnet 5.5, c1): moves onto fs-kernel-interfaces 0.9.0 (`module::Caller::Connection` holds the measured `fs_kernel_way::Caller`); no code change in the library, the tests make a caller with `fs_kernel_way::Caller::made_up` (dev-dependency, feature fake).

## 0.15.0

- Changed (AI-written, Claude Sonnet 5.5, c1; details: root CHANGELOG 0.15.0): the types come from `fs-kernel-types` (the rename of fs-types, minimum 0.2.5). No API of its own changed.

## 0.14.4

- Unchanged since the lockstep release; from here on this crate versions on its own. The history before this point is in the root CHANGELOG.md.
