# Changelog

Version = tag (`fs-kernel-trusted-path-v<x.y.z>`).

## Unreleased

(version 0.14.5 in the manifest: the additive `create_private` and `first_open_ancestor` below are a patch; fs-rpc requires it.)

- Added (additive, AI-written, Claude Sonnet 5.5, c8; rpc way slice S1.0): Unix only, `create_private(dir)` (a directory and the missing ones above it, mode 0700) and `first_open_ancestor(dir)` (the first directory above that others could swap something in, `None` if all are safe), moved from `fs-rpc` so the data-folder check and the socket directory of the Unix way share them and neither crate depends on the other. `fs-rpc` uses them; nothing else changes.

## 0.14.4

- Unchanged since the lockstep release; from here on this crate versions on its own. The history before this point is in the root CHANGELOG.md.
