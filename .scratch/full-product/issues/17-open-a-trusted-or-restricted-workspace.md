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

- [ ] M1 scope ([ADR 0018](../../../docs/adr/0018-show-the-model-origin-with-the-active-model.md)), which completes P02 for M1:
  - entries 1–6: the Ratatui shell at 120x40, the trust dialog at 120x40 and 80x24, declining trust, trust across two workspaces with no cross-project grant, and the safe failure of the invalid project settings dialog;
  - trust inherited from an accepted folder or repository root, as [trust in a child folder](../../../fixtures/terminal/trust-child-folder.json) and [trust in a repository subfolder and the home directory](../../../fixtures/terminal/trust-git-subfolder-and-home.json) record it.
- [ ] Compare the M1 scope and its negative paths at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.
- Moved to M2 by ADR 0018 (D16): entry 7, the model origin display (the effective model on header row 2, the origin notice and the Ctrl+O view, [model origin display](../../../fixtures/terminal/model-origin-display.json)). [P06](../../multi-provider-chat/issues/01-offline-provider-routing.md) delivers it with the Active Model.
- Later P02 entries, each in its own scoped cycle and not part of the M1 scope: fresh-profile onboarding, without the comparator's start-up reachability check ([ADR 0021](../../../docs/adr/0021-no-start-up-reachability-check.md)); print-mode project values before trust ([ADR 0006](../../../docs/adr/0006-ignore-untrusted-routing-settings-in-print-mode.md)); and settings schema errors. The trust dialog's "Security guide" is drawn without a link ([ADR 0023](../../../docs/adr/0023-security-guide-without-a-link.md)), and the temporary directory follows [ADR 0019](../../../docs/adr/0019-leave-at-most-an-empty-ryuzi-temporary-directory.md).

Contract tracks: [C02](02-characterize-terminal-input-and-restoration.md), [C09](09-characterize-settings-and-policy.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P01](16-query-the-native-cli.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
