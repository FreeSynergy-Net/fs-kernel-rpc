# Open work – fs-kernel-rpc

These are the open items for this repo, moved here from the program checklist.

- [ ] FormSource watch for the board module and host subscription over hold_with: one approach, agreed with the forms side.
- [ ] Release blocker: `Cargo.toml` carries a dev-only `[patch.freesynergy]` block for `fs-interfaces` 0.6.17 (not in the registry yet). Remove it and take the registry version once 0.6.17 is published; never release with it.
- [ ] A service whose first capability is not a `FormSource` (a contract of its own on the seat) gets the FormSource-only empty door before "me": list such modules and give them an empty door of their own contract.
- [ ] `title_of` in `guarded/wire.rs` holds English titles for problem kinds (old stock; `not-set-up-yet` reads "Refused (not-set-up-yet)"): move the titles to shared text objects.
- [ ] `kit::late_rows` cannot test "a non-owner write is still forbidden after the hand-over" over the socket (every socket client is the service's own user, i.e. the owner): add it with a second OS user, or in the module's own door test.
- [ ] 0.7.0: `serve` becomes late for every module whose owner is required, `serve_late` stays as a deprecated alias.
