# P01: Query the native CLI

ID: P01

Status: ready-for-agent

Milestone: M1

Families: F01

Seams: S1

Requires gates: D0

Predecessors: none

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); accepted M0 contracts for this entry.

## Delivery

- [ ] `ryuzi` returns characterized help/version; `--model` without a value matches the CLI fixture byte-for-byte without opening the TUI.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md). A track being open or partially measured is not clearance for this slice.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
