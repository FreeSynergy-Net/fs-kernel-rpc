# Open work – fs-kernel-rpc

These are the open items for this repo, moved here from the program checklist.

- [ ] FormSource watch for the board module and host subscription over hold_with: one approach, agreed with the forms side.
- [ ] fs-settings moves to fs-interfaces 0.7.0; then `fs-settings-rpc` returns to the workspace on next/0.7.0 (members, the semver step, README line) - gate before the 0.7.0 tag. It is out of the workspace on this branch because fs-settings 0.5.0 is built on fs-interfaces 0.6.12 (two `Context` types); its sources are already moved and unverified.
- [ ] N1: `ModuleService::provider()` falls back to `module-<name>` for a digit-leading name; the doc line says why it cannot panic. Decide whether `ModuleName` should rather refuse digit-leading names (then the fallback goes).
- [ ] N2: the declaration (`owner: optional`) should pick `serve` or `serve_late`; `serve_late` ignores it today (it always waits for the owner).
- [ ] L5-P3 (fs-kernel-starter; K1 is done in this repo, so a host may hand `Attested::Module`; give a module attestation ONLY to a door that serves that one module, never to one that also serves a person's window): hand `Attested` - link mode: `Attested::Module(<key the ROOT knows>)` per link/maker, window: `Attested::Program` from `Identity::Installed` only (`Guarded::with_attested`); until then no module seat exists and a seat-only command answers nobody.
- [ ] L5-P2b: link kind `callers_of` (third link kind in `linked/hold/links.rs`, `Start::with_callers`, each link `Attested::Module(key)`): needed before `person.facts` is reachable over a link; the invoke link does not exist yet.
- [ ] L5-P2c: `fs-settings-rpc` hub reads `Context::program()` from the stamp, never the `program` argument (with C4, needs the schema branch `settings-program-from-stamp-r2`).
- [ ] L5-P4: socket mode proof of a module seat (D1: key via `seatAs`, or pid -> executable); row R8. Until then socket mode gives no module seat (fail closed).
- [ ] Contract card (fs-kernel-interfaces): `Stamped::profile()` should fall back to `Context::module_seat().profile()`, so `Permit::check` works for a module seat; rpc uses `Permit::lists` in `clears_module` meanwhile.
- [ ] `neighbour_seat` and the redeemer's `held_by` move onto `Attested` (Strangler Fig); `doors` gate (fs-tool-release) must list `Attested::context_for` as the only caller of `ModuleSeat::verified_by_door` / `Context::as_module_seat` (review MUST-2).
- [ ] Row for the MCP `BotSeat` (fs-mcp) against a seat-only command (R3 part), and a door-level row over the wire in socket mode.

