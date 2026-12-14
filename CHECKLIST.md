# Open work – fs-kernel-rpc

These are the open items for this repo, moved here from the program checklist.

- [ ] FormSource watch for the board module and host subscription over hold_with: one approach, agreed with the forms side.
- [ ] fs-settings moves to fs-interfaces 0.7.0; then `fs-settings-rpc` returns to the workspace on next/0.7.0 (members, the semver step, README line) - gate before the 0.7.0 tag. It is out of the workspace on this branch because fs-settings 0.5.0 is built on fs-interfaces 0.6.12 (two `Context` types); its sources are already moved and unverified.
- [ ] N1: `ModuleService::provider()` falls back to `module-<name>` for a digit-leading name; the doc line says why it cannot panic. Decide whether `ModuleName` should rather refuse digit-leading names (then the fallback goes).
- [ ] N2: the declaration (`owner: optional`) should pick `serve` or `serve_late`; `serve_late` ignores it today (it always waits for the owner).
