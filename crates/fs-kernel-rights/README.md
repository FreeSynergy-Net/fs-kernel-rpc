# fs-kernel-rights

The answer object a module returns from `ModuleRead::rules()`; the door (`fs_rpc::Guarded`) asks it and enforces the answer.
This crate enforces nothing, and a handler never imports it.

- `OwnerOnly` - only a person, on a living connection, acting for the owner of this installation.
- `InstallationOwner` - where the owner is read from, asked on every question. A `PersonRef` is one that never changes; a
  module whose owner can change while it serves hands in its shared source. A context built outside the door must be tied
  to a living connection (`Context::over`), else it is `no-connection`.
- `OwnerExtra` - what a module adds. It can only refuse or hide more, never allow.
- `Nothing` - a module that differs in nothing (the default).
- `OnlyCommands` - only the listed command keys pass, everything else is `read-only`.
- `RefusalCode` - the code of a refusal.

```rust
use fs_kernel_rights::{CommandSet, OnlyCommands, OwnerOnly};
# fn rules(me: fs_types::PersonRef) {
let all = OwnerOnly::new(me.clone());
let reads = OwnerOnly::extended(me, OnlyCommands::new(CommandSet::of(["form.read", "change.watch"])));
# }
```

Written with AI help (Claude Sonnet 5.5).
