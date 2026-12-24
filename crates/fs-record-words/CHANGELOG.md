# Changelog

Version = tag (`fs-record-words-v<x.y.z>`).

## 0.16.0

- Changed (BREAKING, dependency; AI-written, Claude Sonnet 5.5, c1): moves onto fs-kernel-interfaces 0.9.0 (from 0.8.6), the one interfaces of the rpc 0.17 family (rpc 0.17.0, service-kit/shell 0.16.0, rights 0.16.0); no code change in this crate. The tests take `Caller::made_up` from fs-kernel-way 0.15.1 (feature `fake`, dev only).

## 0.15.0

- Changed (AI-written, Claude Sonnet 5.5, c1; details: root CHANGELOG 0.15.0): the types come from `fs-kernel-types` (the rename of fs-types, minimum 0.2.5). No API of its own changed.

## 0.14.4

- Unchanged since the lockstep release; from here on this crate versions on its own. The history before this point is in the root CHANGELOG.md.
