# P50: Close the release scope against evidence

ID: P50

Status: ready-for-human

Milestone: M7

Families: F01, F02, F03, F04, F05, F06, F07, F08, F09, F10, F11, F12, F13, F14, F15

Seams: S1, S2, S3, S4, S5, S6

Requires gates: D0

Predecessors: P48

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P48: Certify Windows terminal access and presentation](62-certify-windows-terminal-access-and-presentation.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Reconcile every candidate against platform/mode/capability and cross-check fixture links. Only verified entries and owner-accepted differences satisfy applicable scope; a blocked applicable entry prevents a full-parity claim.
- [ ] Repeat the S2 comparisons in Windows Terminal itself. Until this entry, conhost is the comparison terminal, an accepted harness limitation ([ADR 0001](../../../docs/adr/0001-parity-contract.md)); the Windows Terminal parts of C02, C03 and C05 and of the S2 deliveries (P01–P04, P11, P48) move here. Needs a harness that can drive Windows Terminal.
- [ ] Track P03's classic-renderer entries, which [ADR 0030](../../../docs/adr/0030-close-p03s-m1-scope-in-the-default-renderer.md) (D27) moved out of M1, until a later P03 cycle clears them. They are [the classic header](../../../fixtures/terminal/classic-header-path.json), C02's classic cases (console modes, the Esc pairs and other keys after Esc, and the renderer below 80 columns) and the classic half of [ticket 02](02-characterize-terminal-input-and-restoration.md)'s queued P03 item (the kept classic frame, the boot check under classic settings and the queued keys). [P04](19-discover-and-dismiss-a-command-or-mention.md) adds one (carried over at its integration on 2026-12-08): when a classic frame taller than the screen shrinks, as after the no-match row or the menu closes over a long transcript, the comparator clears the screen and draws the frame again from its top, header first, where Ryuzi keeps the scrolled rows (`d857c358-632c-476b-b7df-53086169d931`, longcl80). They stay required for full parity.
- [ ] Track P04's classic entry, which [ADR 0032](../../../docs/adr/0032-close-p04s-m1-scope-in-the-default-renderer.md) (D29) moved out of M1, until a later P04 cycle clears it: [the classic renderer's panels and submissions at 80x24](../../../fixtures/discovery/classic-renderer-panels-80x24.json) (`43c5b924-c44d-453c-b6a5-bc19eee4b0ef`). It stays required for full parity.
- [ ] Measure comb-long-fs and comb-long-nf of [the mode footer below a header path of combining sequences](../../../fixtures/terminal/header-combining-footer-row-120x40.json) in Windows Terminal, and decide [ADR 0051](../../../docs/adr/0051-keep-absolute-rows-below-a-combining-header-on-conhost.md) (D56) again. If the comparator's rows there equal comb-long-nf's, Ryuzi's absolute rows are parity there, and the difference is confined to conhost. If its footer is displaced there too, the rows become a parity item.
- [ ] Repeat [P07](21-save-reload-and-disconnect-one-provider.md)'s S6 DPAPI proof under a Windows account other than the one that saved the key. The owner accepted the proof under the current account for now on 2026-12-08 (wave 7 report, finding 9).
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C01](01-characterize-cli-arguments-and-pipes.md), [C02](02-characterize-terminal-input-and-restoration.md), [C03](03-characterize-command-and-mention-discovery.md), [C04](04-characterize-provider-access-and-selection.md), [C05](05-characterize-turn-streaming-and-interruption.md), [C06](06-characterize-session-lifecycle.md), [C07](07-characterize-workspace-context.md), [C08](08-characterize-action-authorization.md), [C09](09-characterize-settings-and-policy.md), [C10](10-characterize-extension-lifecycle.md), [C11](11-characterize-peer-and-control-protocols.md), [C12](12-characterize-background-task-ownership.md), [C13](13-characterize-host-handoff.md), [C14](14-characterize-hosted-capabilities.md), [C15](15-characterize-distribution-and-support.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: All applicable entry tickets and gates, including [P48](62-certify-windows-terminal-access-and-presentation.md) and [P49](63-certify-an-additional-claimed-platform.md) for every additional claimed platform.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-12, owner rulings under delegation: [ADR 0051](../../../docs/adr/0051-keep-absolute-rows-below-a-combining-header-on-conhost.md) (D56) keeps Ryuzi's absolute rows below a header of combining marks on conhost, a deliberate difference that this ticket decides again. The measurement in Windows Terminal is a Delivery item above.

- 2026-12-16, owner ruling: closed last, after the slices ruled in on this date are delivered. The state stays ready-for-human.
