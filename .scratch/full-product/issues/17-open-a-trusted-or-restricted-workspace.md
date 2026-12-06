# P02: Open a trusted or restricted workspace

ID: P02

Status: ready-for-agent

Milestone: M1

Families: F02, F09

Seams: S1, S2, S4

Requires gates: D0

Predecessors: P01

Clearance: recorded

Integrated: pending

Blocked by: none for the recorded entries: [the Ratatui shell at 120x40](../clearances/P02.json), [the trust dialog at 120x40](../clearances/P02-trust-dialog-120x40.json), [the trust dialog at 80x24](../clearances/P02-trust-dialog-80x24.json), [declining trust](../clearances/P02-trust-decline.json), [trust across two workspaces](../clearances/P02-trust-two-workspaces.json) and [the invalid project settings dialog](../clearances/P02-invalid-project-settings.json), each under seeded onboarding. Every other entry requires its own scoped cycle: the model origin display (its notice row and Ctrl+O view), fresh-profile onboarding and the reachability check, print-mode untrusted values, the command panels and the Fix path. The composer rows that depend on an Active Model or a model's capabilities (the header's model and billing labels, the auto-mode notice, the effort indicator and the mode footer) wait for M2 provider access and selection and M4 permission modes.

## Delivery

- [ ] Launch in two workspaces with conflicting settings. Show the effective origin, applicable first-run/trust prompt and safe failure for invalid input; no cross-project grant.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C02](02-characterize-terminal-input-and-restoration.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P01](16-query-the-native-cli.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
