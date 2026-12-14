# Open work – fs-kernel-rpc

These are the open items for this repo, moved here from the program checklist.

- [ ] FormSource watch for the board module and host subscription over hold_with: one approach, agreed with the forms side.
- [ ] N1: `ModuleService::provider()` falls back to `module-<name>` for a digit-leading name; the doc line says why it cannot panic. Decide whether `ModuleName` should rather refuse digit-leading names (then the fallback goes).
- [ ] N2: the declaration (`owner: optional`) should pick `serve` or `serve_late`; `serve_late` ignores it today (it always waits for the owner).
- [ ] Async sample door in the shell (higher card: sample data matters for pictures): `DoorStart::sample_doors` is synchronous but the sample repo of planning and event is async, so `--sample` of both modules is gone with the move onto `serve_late`.
- [ ] Instance domain and actor: the `--instance` and `--actor` words are refused by the shell; offer them as data or as a shell option.
