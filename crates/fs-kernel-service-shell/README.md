# fs-kernel-service-shell

How a module service starts. A module implements `ServiceStart` (its name, its identity, its sample, how it opens its
store) and its `main` is one call of `serve` with the words of the command line and its source of the local owner.

The shell reads the words (`serve`, `--sample`, `--socket`, `--data`; `--actor`, `--instance` and `--facet` are refused, never dropped; a service's
own `Switch` is taken out with `Words::take` before `serve`), asks the owner once, binds the
socket, starts the heartbeat, prepares the data folder, serves behind `fs_rpc::OwnerService` until a signal or
`Control.stop`, and answers the exit code: 0 stopped or `--help`, 2 a mistake in the words, 1 no owner or no serving.

A service that answers with more than the one door of its owner (two doors on one seat) states `DoorStart` instead: its
`doors` gets the `fs_rpc::Start` the shell made.

A service that should wait for its person while serving calls `serve_late` instead (same words, same exit codes, but "no
owner" is never one): until "me" exists it answers every page empty with the notice `not-set-up-yet` and refuses every other call
503, then opens its module without a restart. The ask times are the data file `data/owner_watch.toml`. With the feature `kit`,
`kit::late_rows` is the test every adopting module runs. The person module itself keeps `serve`: it makes "me".

Without a person "me" (with `serve`) nothing starts. Only a `DoorStart` whose declaration file says `"owner": "optional"` starts then,
and refuses every change and every door of the owner (the rows are in the doc of `DoorStart`).

Not here: the ports, the rules, the store, the owner source (waiting for the person is the source's work).

Written with AI help (Claude Sonnet 5.5).
