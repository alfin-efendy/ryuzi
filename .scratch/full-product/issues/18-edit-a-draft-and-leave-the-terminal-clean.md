# P03: Edit a draft and leave the terminal clean

ID: P03

Status: ready-for-agent

Milestone: M1

Families: F02

Seams: S2

Requires gates: D0

Predecessors: P02

Clearance: recorded

Integrated: pending

Blocked by: none for the recorded entries, each under seeded onboarding: [composer editing in the fullscreen renderer](../clearances/P03.json), [composer editing in the classic renderer](../clearances/P03-composer-classic.json), [resize with a draft](../clearances/P03-resize-with-draft.json), [exit paths](../clearances/P03-exit-paths.json), [forced termination and its leftovers](../clearances/P03-forced-termination.json), [the lone-Esc hold and Esc-key pairs](../clearances/P03-lone-esc-and-meta-pairs.json) and [console modes around an interactive launch](../clearances/P03-console-modes-interactive.json). Submit and the rows it produces wait for M2 ([ADR 0007](../../../docs/adr/0007-no-model-request-before-a-submitted-prompt.md)), as does a kill timed on a reply frame; the model-dependent composer rows wait for M2 and M4 ([ADR 0018](../../../docs/adr/0018-show-the-model-origin-with-the-active-model.md)); the resume hint waits for session transcripts (M3); the command menu rows wait for P04; resizing during onboarding waits for the fresh-profile onboarding entry of P02 ([ADR 0021](../../../docs/adr/0021-no-start-up-reachability-check.md)).

## Delivery

- [ ] At two viewport sizes, paste wide and multiline text, edit it and exit. Check draft/cursor, classic vs fullscreen behavior and restored shell on normal and interrupted exits.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C02](02-characterize-terminal-input-and-restoration.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P02](17-open-a-trusted-or-restricted-workspace.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).
