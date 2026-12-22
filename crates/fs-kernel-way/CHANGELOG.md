# Changelog

Version = tag (`fs-kernel-way-v<x.y.z>`).

## 0.15.0

- New crate (AI-written, Claude Sonnet 5.5, c8 and c1): the Way port of the door: `Way`, `Listener`, `Link`, `Arrival`, `WayAddress`, `NullWay`, and the sealed `Caller` (`Caller::new` is private; a caller comes from a reader of this crate: `own_caller()`, `Caller::in_process()` / `IN_PROCESS` for a program's own process; `Caller::made_up` only behind the feature `fake`, never default). Details of the wave: root CHANGELOG 0.15.0.
