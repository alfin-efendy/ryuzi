# P44: Install the independently named executable

ID: P44

Status: ready-for-agent

Milestone: M7

Families: F01, F15

Seams: S1, S6

Requires gates: D0

Predecessors: none

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Install from the project-owned distribution channel, verify the artifact and invoke local help from a clean shell. The executable works without another assistant's installation or profile.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md), [C15](15-characterize-distribution-and-support.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: Prior applicable gates; disposable OS install target.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, owner ruling: this slice is in the first release in a minimal form: one Windows executable fetched by hand. State changed from ready-for-human to ready-for-agent; its contract tracks and prerequisites stand as written.
- 2026-12-16, built for the first release: `ryuzi install`, `ryuzi update` and `ryuzi upgrade` each say on stderr that this build has no installer or updater and that the executable is fetched and put in place by hand, exit 1.
- 2026-12-17, “pass arguments through make run, add make install”. `make install` installs the release executable in Cargo's bin folder. `make run` passes arguments after `--` to Ryuzi, with `ARGS` first (static reading, not measured).
