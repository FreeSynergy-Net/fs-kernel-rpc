# Changelog

Version = tag (`fs-kernel-trusted-path-v<x.y.z>`).

## 0.14.7

- Added (additive; AI-written, Claude Sonnet 5.5, c2; rpc split 0.18.0, step S4/P7a): `PrivateDataDir` (the data folder that went through the private-folder check; its ONE constructor is `prepare`), `DataDirError`, `DataDirCause`, the pure rule (`Meta`, `Action`, `decide`) and the port `PrivateFolderCheck`, the code of `fs-rpc` before 0.18.0 (rpc split step S4/P7a; `fs-rpc` takes it from here with 0.18.0). The port is an `unsafe trait`: an implementation is the signed promise that it really looked at the folder, so a safe `impl` that answers yes for any path does not compile (compile_fail row E0200). The only implementations in a release tree are the OS ones: a source-scan row of this crate (`tests/private_folder_impls.rs`) lists them.

## 0.14.6

(version 0.14.6 in the manifest: the additive `DEFINER_OF_ME` below is a patch, like `create_private` in 0.14.5; consumers asking `0.14.5` take it.)

- Added (additive, SECURITY class, AI-written, Claude Sonnet 5.5, c1; Advisor1's owner-circle ruling 24.12.): `DEFINER_OF_ME`, a SEALED closed set of one (type `DefinerOfMe`, private field, a doc test proves no second value can be made outside): the module `person`, the one that defines `me`. `name()`, `is(module)` (the host program refuses `--module person` with it) and `service()` (the program file of person from the SYSTEM folder of the modules only, never a bundled one, checked as a system place: root-owned, not writable by others, no link on the way). The starter starts person through its own program with `service()`. Rows: `tests/definer.rs`.

## 0.14.5

(version 0.14.5 in the manifest: the additive `create_private` and `first_open_ancestor` below are a patch; fs-rpc requires it.)

- Added (additive, AI-written, Claude Sonnet 5.5, c8; rpc way slice S1.0): Unix only, `create_private(dir)` (a directory and the missing ones above it, mode 0700) and `first_open_ancestor(dir)` (the first directory above that others could swap something in, `None` if all are safe), moved from `fs-rpc` so the data-folder check and the socket directory of the Unix way share them and neither crate depends on the other. `fs-rpc` uses them; nothing else changes.

## 0.14.4

- Unchanged since the lockstep release; from here on this crate versions on its own. The history before this point is in the root CHANGELOG.md.
