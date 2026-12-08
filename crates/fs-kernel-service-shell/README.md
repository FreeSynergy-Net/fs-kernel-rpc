# fs-kernel-service-shell

How a module service starts. A module implements `ServiceStart` (its name, its identity, its sample, how it opens its
store) and its `main` is one call of `serve` with the words of the command line and its source of the local owner.

The shell reads the words (`serve`, `--sample`, `--socket`, `--data`; never `--actor`), asks the owner once, binds the
socket, starts the heartbeat, prepares the data folder, serves behind `fs_rpc::OwnerService` until a signal or
`Control.stop`, and answers the exit code: 0 stopped or `--help`, 2 a mistake in the words, 1 no owner or no serving.

Not here: the ports, the rules, the store, the owner source (waiting for the person is the source's work).

Written with AI help (Claude Sonnet 5.5).
