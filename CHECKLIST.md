# Open work – fs-kernel-rpc

These are the open items for this repo, moved here from the program checklist.

- [ ] FormSource watch for the board module and host subscription over hold_with: one approach, agreed with the forms side.
- [ ] N1: `ModuleService::provider()` falls back to `module-<name>` for a digit-leading name; the doc line says why it cannot panic. Decide whether `ModuleName` should rather refuse digit-leading names (then the fallback goes).
- [ ] N2: the declaration (`owner: optional`) should pick `serve` or `serve_late`; `serve_late` ignores it today (it always waits for the owner).
