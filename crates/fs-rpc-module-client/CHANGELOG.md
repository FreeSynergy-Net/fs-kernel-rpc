# Changelog

## Unreleased

- Added (new crate, pre-V1 working version, only lightly tested, may change; AI-written, Claude Sonnet 5.5, c10; starter card B step (a), PLAN 92): the client side of a module service, moved out of fs-starter-host/src/sources: `answer` (limits and cleaning of what a service says), `cold_wait` (the cold-start wait, data `data/cold-start.toml`), `level` (the level handshake), `patience`, `range` (the version range of a module), `reply` (reading a write reply and a change), `run_key`. No forms, no window, no registry; depends only on fs-kernel-types, fs-kernel-interfaces, capnp, semver and toml.
