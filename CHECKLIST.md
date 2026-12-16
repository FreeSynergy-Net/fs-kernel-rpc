# Open work – fs-kernel-rpc

These are the open items for this repo, moved here from the program checklist.

- [ ] Vault door V6 (C3 + C1, FULL security review bundle): `Composition` names a real door per module (a `HostVaultAccess` made from the verified catalog data, `introduce` once) and `hold_linked` hands it with `Start::with_vault_door`; until then every module holds `NoVaultAccess` (V0-b done 16.12.2026 here; the central line `Vault access V0-a ... V0-b` is ticked by the controller). Open there: a run with a permit-profile line may lease through a real door; never for an AI or MCP seat.
- [ ] Vault door V0-b advisor N1 (16.12.2026, with V0-d): `seat_vault_tests` (`crates/fs-rpc/src/guarded/seat_vault_tests.rs`) only tests `NoVaultAccess` itself; write a real seat test together with V0-d (a seat started through the root cannot receive a real door), or rename the tests honestly.
- [ ] Vault door V0-b advisor N2 (16.12.2026): `Start::with_vault_door` is `pub`; it is bounded only by the V0-d gate row (root-only callers: the starter host).
- [ ] Vault door V0-b advisor N3 (16.12.2026): `Start::vault_door()` hands out the `Rc`, so a module could pass its door on (harmless today, because a real door checks the stamp per call); the V0-d gate row must check that no seat or run path can receive it.
- [ ] Link and bot seats are minted only after the make decision (today links and bot seats are minted for a module that is then not made).
- [ ] Linked hold re-opened after the first `me.create` (starter): after the first start creates the owner `me`, owner-needing modules keep refusing until the linked hold is opened again.
- [ ] FormSource watch for the board module and host subscription over hold_with: one approach, agreed with the forms side.
- [ ] POST-TAG card (not a gate of the 0.7.0 tag, advisor 1 row 15.12.): fs-settings moves to fs-kernel-interfaces 0.7.0; then `fs-settings-rpc` returns to the workspace (members, the semver step, README line). Reason it is not a gate: `fs-settings-rpc` is publish = false and outside the workspace, and the registry fs-settings 0.7.2 is still built on fs-interfaces ^0.6 (two `Context` types), so the gate cannot be met before the tag. Its sources are already moved and unverified.
- [ ] N1: `ModuleService::provider()` falls back to `module-<name>` for a digit-leading name; the doc line says why it cannot panic. Decide whether `ModuleName` should rather refuse digit-leading names (then the fallback goes).
- [ ] N2: the declaration (`owner: optional`) should pick `serve` or `serve_late`; `serve_late` ignores it today (it always waits for the owner).
- [ ] L5-P3 (fs-kernel-starter; K1 is done in this repo, so a host may hand `Attested::Module`; give a module attestation ONLY to a door that serves that one module, never to one that also serves a person's window): hand `Attested` - link mode: `Attested::Module(<key the ROOT knows>)` per link/maker, window: `Attested::Program` from `Identity::Installed` only (`Guarded::with_attested`); until then no module seat exists and a seat-only command answers nobody.
- [ ] L5-P3 window part: the rpc side is here (`Composition::with_window_attested`, rows W1-W4); the starter still has to call it with `Identity::attested()` (`Attested::Program`, Installed only) and then drop its `expect(dead_code)`.
- [ ] L5-P3 window rows: W2 (`linked/hold/window_tests.rs`) should assert on the links really handed through `Start::with_owners`/`with_neighbours` (spy records them) and add a read-link case.
- [ ] L5-P2b: link kind `callers_of` (third link kind in `linked/hold/links.rs`, `Start::with_callers`, each link `Attested::Module(key)`): needed before `person.facts` is reachable over a link; the invoke link does not exist yet.
- [ ] L5-P2c: `fs-settings-rpc` hub reads `Context::program()` from the stamp, never the `program` argument (with C4, needs the schema branch `settings-program-from-stamp-r2`).
- [ ] L5-P4: socket mode proof of a module seat (D1: key via `seatAs`, or pid -> executable); row R8. Until then socket mode gives no module seat (fail closed).
- [ ] Contract card (fs-kernel-interfaces): `Stamped::profile()` should fall back to `Context::module_seat().profile()`, so `Permit::check` works for a module seat; rpc uses `Permit::lists` in `clears_module` meanwhile.
- [x] 14.12.2026 `neighbour_seat` moved onto `Attested::Module` (L5-Q1: one stamp site, `in_run(neighbour-read)` and standing kept, standing-first in `clears_stamp`, rows K1, K3-K7 and the system name in `read_link_seat_tests.rs`, hand mutants N1, N2, N3, N5 there; N4 is covered by the existing `reader_tests` rows; there is no K2).
- [ ] L5-Q2: the redeemer (`redeemer_for` -> `bot_seat`, `linked/maker.rs`) moves onto `Attested::Module(held_by)` with a `redeem`-only standing, as `neighbour_seat` did. Until then the redeem path keeps a bot seat WITHOUT a module identity: name it in the 0.7.0 release note.
- [ ] L5-Q1b: `doors` gate (fs-tool-release) lists `Attested::context_for` as the only caller of `ModuleSeat::verified_by_door` / `Context::as_module_seat` (review MUST-2); check it still passes now that `neighbour_seat` has no own call.
- [ ] Card in fs-module-person (`src/neighbours.rs:33 from_neighbour`): a copy of `NeighbourMark::of`; use `fs_rpc::NeighbourMark::of(cx)` (one rule, one place; §7a.8).
- [ ] Card (fs-settings-rpc `identity.rs:22`, here and in fs-module-setting): the log label `os_user_of_module` reads `system_name`; a read-link seat now carries the connection's own name (not the holder key) there. Log only, no right; to read `Context::module_seat()` for the label when it exists.
- [ ] Row for the MCP `BotSeat` (fs-kernel-mcp) against a seat-only command (R3 part), and a door-level row over the wire in socket mode.


- [ ] Async sample door in the shell (higher card: sample data matters for pictures): `DoorStart::sample_doors` is synchronous but the sample repo of planning and event is async, so `--sample` of both modules is gone with the move onto `serve_late`.
- [ ] Instance domain and actor: the `--instance` and `--actor` words are refused by the shell; offer them as data or as a shell option.
