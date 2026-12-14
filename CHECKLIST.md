# Open work – fs-kernel-rpc

These are the open items for this repo, moved here from the program checklist.

- [ ] FormSource watch for the board module and host subscription over hold_with: one approach, agreed with the forms side.
- [ ] fs-settings moves to fs-interfaces 0.7.0; then `fs-settings-rpc` returns to the workspace on next/0.7.0 (members, the semver step, README line) - gate before the 0.7.0 tag. It is out of the workspace on this branch because fs-settings 0.5.0 is built on fs-interfaces 0.6.12 (two `Context` types); its sources are already moved and unverified.
