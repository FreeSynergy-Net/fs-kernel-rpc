# Changelog

Version = tag (`fs-kernel-way-v<x.y.z>`).

## Unreleased

- Changed (test only; AI-written, Claude Sonnet 5.5, c1): the registry address moves to the sparse index of the Repository repo (R5): the allow list row of `no_absolute_paths` and the registry spec of `release_tree` name it; no code change.

## 0.15.1

- Changed (test only; AI-written, Claude Sonnet 5.5, c1; Advisor3 must): the gate row `no_absolute_paths` no longer refuses every `.cargo/config.toml`: a pushed config is an ALLOW LIST (`[profile.*]` tables with only the plain keys `debug`, `incremental`, `strip`, `lto`, and `[registries.freesynergy]` with `index` equal to exactly the URL of fs-crates; any other table, key, value or registry is refused), with fixtures that can fail.
- Added (additive; AI-written, Claude Sonnet 5.5, c11; work item #8): the instances port. `Instances::find(at)` gives the running server at an address as an `Instance`, an opaque HANDLE (pidfd, process handle; `number_for_report` is for a report only); `Instance::end(&ExpectedProgram)` proves through the handle that the process is this user's, not this process and the expected program file, and signals through the handle; `EndRefused::{Unknown, OtherUser, OtherProgram, ThisProcess, System}` (`Unknown` = ask the person, never end). `NullInstances` finds none. The port `StopSignal::register()` (handlers now, a future that resolves at the stop request) with `NoStopSignal` (`Unsupported`). `Way::instances()` and `Way::stop_signal()` are default methods (the Null Objects), so adding them is a patch. `CompanionPart` gets `Lease` and `Log` (it is `#[non_exhaustive]`). Rows `a_way_without_instances_finds_none_and_without_a_stop_request_says_unsupported`, `every_refusal_to_end_an_instance_says_why`, `the_second_place_is_made_by_the_way_from_a_closed_word_and_the_null_way_has_none`.
- Added (additive; AI-written, Claude Sonnet 5.5, c11; work item #9): `Way::companion(at, part: CompanionPart) -> Option<WayAddress>`, the second place of a server for one part of its own, made BY THE WAY, and the closed word `CompanionPart` (`Beat`; `#[non_exhaustive]`, a new part is a new variant that every way answers; never free text). A default method (it appends `.word` to the text of the address); `NullWay` answers `None`. Row `the_second_place_is_made_by_the_way_from_a_closed_word_and_the_null_way_has_none`.

## 0.15.0

- New crate (AI-written, Claude Sonnet 5.5, c8 and c1): the Way port of the door: `Way`, `Listener`, `Link`, `Arrival`, `WayAddress`, `NullWay`, and the sealed `Caller` (`Caller::new` is private; a caller comes from a reader of this crate: `own_caller()`, `Caller::in_process()` / `IN_PROCESS` for a program's own process; `Caller::made_up` only behind the feature `fake`, never default). Details of the wave: root CHANGELOG 0.15.0.
