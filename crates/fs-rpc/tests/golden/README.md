# Golden wire captures of fs-rpc

Each `*.hex` file is the exact bytes the door put on the stream for one scene: one Cap'n Proto message per hex line, client to
server (`C>S`) and server to client (`S>C`), with a readable gloss line above each message. `tests/golden_wire.rs` runs the
scenes and compares byte for byte; a move of the crate that keeps the wire leaves every file as it is.

Regenerate by hand, after a change of the wire that was decided: `FS_RPC_GOLDEN_WRITE=1 cargo test -p fs-rpc --test golden_wire`
and review the diff. The writer refuses to run when `CI` is set; CI only compares.
