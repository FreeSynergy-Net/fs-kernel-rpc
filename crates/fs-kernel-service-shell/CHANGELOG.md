# Changelog

Version = tag (`fs-kernel-service-shell-v<x.y.z>`).

## Unreleased

- Changed (behaviour; AI-written, Claude Sonnet 5.5, c11; K2 of the Way port): `ModuleName::socket` answers a `ProviderName`; a module whose name starts with a digit now listens on `module-<name>.sock` (and `module-<name>-sample.sock`) instead of `<name>.sock`. Harmless: only a digit-leading name changes, and the `expect` cannot fire (a name is at most 40 bytes, `module-` and `-sample` make at most 54 bytes, the provider limit is 128).

## 0.14.5

- Added: `installation_source` (with `InstalledOwner`, `PersonServiceOwner`, `service_program`): the owner source of an installed program, moved down from fs-person-service so the object host no longer depends on the person module. The old path in fs-person-service is deleted in its next release, no re-export.

## 0.14.4

- Unchanged since the lockstep release; from here on this crate versions on its own. The history before this point is in the root CHANGELOG.md.
