# Changelog

Version = tag (`fs-kernel-service-shell-v<x.y.z>`).

## 0.17.0

- Changed (BREAKING, dependency; AI-written, Claude Sonnet 5.5, c1): requires fs-rpc 0.18.0 (the split train: `CatalogServer` removed, `HangTimes` fields private); no code change in this crate. Working version on `next/0.18`, no tag before S5.

## Unreleased

- Fixed (kit; AI-written, Claude Sonnet 5.5, c1): the kit row NS5 no longer races the service's own asks of the owner source: `ScriptedOwner::me_when_released` / `release` (new, additive) hold the "me" back until the row lets it go, and NS1 and NS5 ask the first page again while the source still says `unavailable` (its first ask in flight). New test `the_kit_rows_hold_under_load` runs the rows 104 times, eight services at a time.

## 0.16.2

- Changed (AI-written, Claude Sonnet 5.5, c1; cards of Advisor1 N1, Advisor3 K1, Advisor4): the remote words in `Unreachable` (owner client) are safe for a log line: every control character, the line and paragraph separators (U+2028/2029), the bidi controls (U+202A..202E, U+2066..2069) and the backslash are escaped (a newline in a remote answer cannot forge a second log line, and a literal `\n` text differs from an escaped newline), and the escaped text is cut at 300 characters (the cap counts the output, not the input). The form key of `me` stays ONE constant `me@1.0.0`, now proven by the contract's own parser (`forms::parse_key` / `forms::key`): the wire compares name, major and minor (a new minor of a form is a new key), so "ask by the contract major" is not a form of the contract; the key lives in this one place. Rows in `person_owner/read.rs`.

## 0.16.1

- Fixed (AI-written, Claude Sonnet 5.5, c1; found by C2): the owner client asked person for the form `me`; person serves `me@1.0.0` (forms are asked by their versioned name) and answered `form-source-unknown-form` 404, which the client turned into `owner-unreachable` 503 for every installed module. `FORM_ME` is `me@1.0.0` now. A failed call of the remote side is told in words in the `Unreachable` reason (`<status> <type>: <detail>`, here `404 form-source-unknown-form: ...`), so the next such case is not a silent 503. Rows: `person_owner::read::tests` (the form is a versioned name; a remote problem is told in words). `capnp` is a plain dependency now (it was only for the `kit` feature).

## 0.16.0

- Changed (BREAKING, dependency; AI-written, Claude Sonnet 5.5, c1): moves onto fs-kernel-interfaces 0.9.0 and requires fs-rpc 0.17.0; no code change in this crate.

## 0.15.1

- Changed (dependency; AI-written, Claude Sonnet 5.5, c1): requires fs-rpc 0.16.0 (the way port wave: instances, heartbeat on the way, the Unix way in fs-os-unix-way 0.0.1). cargo-semver-checks vs 0.15.0: no semver update required.

- Changed (breaking, rides 0.16.0; AI-written, Claude Sonnet 5.5, c8; work item #7 slice S1): `edge_way()` takes the Unix way from the crate `fs-os-unix-way` (a dependency on Unix only), no longer from `fs_rpc::UnixWay`.

## 0.15.0

- Changed (AI-written, Claude Sonnet 5.5, c1; details: root CHANGELOG 0.15.0): `edge_way()` is public and is the ONE way of this system for a program's start (consumers go through it); requires `fs-rpc` and `fs-kernel-way` 0.15.0 and `fs-kernel-trusted-path` 0.14.5.
- Changed (behaviour; AI-written, Claude Sonnet 5.5, c11; K2 of the Way port): `ModuleName::socket` answers a `ProviderName`; a module whose name starts with a digit now listens on `module-<name>.sock` (and `module-<name>-sample.sock`) instead of `<name>.sock`. Harmless: only a digit-leading name changes, and the `expect` cannot fire (a name is at most 40 bytes, `module-` and `-sample` make at most 54 bytes, the provider limit is 128).

## 0.14.5

- Added: `installation_source` (with `InstalledOwner`, `PersonServiceOwner`, `service_program`): the owner source of an installed program, moved down from fs-person-service so the object host no longer depends on the person module. The old path in fs-person-service is deleted in its next release, no re-export.

## 0.14.4

- Unchanged since the lockstep release; from here on this crate versions on its own. The history before this point is in the root CHANGELOG.md.
