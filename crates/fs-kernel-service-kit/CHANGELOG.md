# Changelog

Version = tag (`fs-kernel-service-kit-v<x.y.z>`).

## 0.17.0

- Changed (breaking, dependency; AI-written, Claude Sonnet 5.5, c1): requires `fs-objects` 0.7.0 and `fs-object` 0.7.0 (was `fs-objects` 0.5.1); `change_ref` reads the origin of an activity (`fs_kernel_types::ChangeOrigin`) through its accessors.
- Changed (BREAKING, dependency; AI-written, Claude Sonnet 5.5, c1): requires fs-rpc 0.18.0 (the split train: `CatalogServer` removed, `HangTimes` fields private); no code change in this crate. Working version on `next/0.18`, no tag before S5.

## 0.16.0

- Changed (BREAKING, dependency; AI-written, Claude Sonnet 5.5, c1): moves onto fs-kernel-interfaces 0.9.0 and requires fs-rpc 0.17.0; no code change in this crate.

## 0.15.1

- Changed (dependency; AI-written, Claude Sonnet 5.5, c1): requires `fs-rpc` 0.16.0 (the way port wave); no code change.

## 0.15.0

- Changed (AI-written, Claude Sonnet 5.5, c1; details: root CHANGELOG 0.15.0): requires `fs-rpc` 0.15.0; the types come from `fs-kernel-types` (minimum 0.2.5) and the trusted-path crate is `fs-kernel-trusted-path` (rename). No API of its own changed.

## 0.14.4

- Unchanged since the lockstep release; from here on this crate versions on its own. The history before this point is in the root CHANGELOG.md.
