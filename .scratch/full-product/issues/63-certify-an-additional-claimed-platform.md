# P49: Certify an additional claimed platform

ID: P49

Status: ready-for-human

Milestone: M7

Families: F02, F04, F12, F15

Seams: S2, S3, S4, S5, S6

Requires gates: D0

Predecessors: P44, P45, P46

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P44: Install the independently named executable](58-install-the-independently-named-executable.md); [P45: Update or keep the last runnable version](59-update-or-keep-the-last-runnable-version.md); [P46: Import, purge or uninstall with explicit scope](60-import-purge-or-uninstall-with-explicit-scope.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Per platform, repeat applicable entry, credential, process and packaging checks. A cross-compiled binary alone is not support.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C02](02-characterize-terminal-input-and-restoration.md), [C04](04-characterize-provider-access-and-selection.md), [C12](12-characterize-background-task-ownership.md), [C15](15-characterize-distribution-and-support.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P44](58-install-the-independently-named-executable.md), [P45](59-update-or-keep-the-last-runnable-version.md), [P46](60-import-purge-or-uninstall-with-explicit-scope.md); actual OS, shell and protected store.

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, owner ruling: deferred past the first release: further platforms follow the Windows certification, Linux first. The state stays ready-for-human; no work starts without a new word from the owner.
