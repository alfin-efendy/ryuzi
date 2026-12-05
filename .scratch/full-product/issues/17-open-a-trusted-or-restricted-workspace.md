# P02: Open a trusted or restricted workspace

ID: P02

Status: ready-for-agent

Milestone: M1

Families: F02, F09

Seams: S1, S2, S4

Requires gates: D0

Predecessors: P01

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P01: Query the native CLI](16-query-the-native-cli.md); accepted M0 contracts for this entry.

## Delivery

- [ ] Launch in two workspaces with conflicting settings. Show the effective origin, applicable first-run/trust prompt and safe failure for invalid input; no cross-project grant.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C02](02-characterize-terminal-input-and-restoration.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P01](16-query-the-native-cli.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
