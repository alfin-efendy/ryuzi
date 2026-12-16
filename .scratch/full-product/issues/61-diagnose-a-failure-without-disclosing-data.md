# P47: Diagnose a failure without disclosing data

ID: P47

Status: ready-for-agent

Milestone: M7

Families: F09, F15

Seams: S1, S4, S6

Requires gates: D0

Predecessors: P44

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P44: Install the independently named executable](58-install-the-independently-named-executable.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Invoke health and support-report entries with an invalid setting and a synthetic secret. Offline help and useful diagnostics work; the secret and private chat are absent.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C09](09-characterize-settings-and-policy.md), [C15](15-characterize-distribution-and-support.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P44](58-install-the-independently-named-executable.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, owner ruling: this slice is in the first release as a small diagnosis command that discloses no data. State changed from ready-for-human to ready-for-agent; its contract tracks and prerequisites stand as written.
- 2026-12-16, built: `ryuzi doctor` prints a short fixed report (version, profile folder, the three settings files, the credential store, each Provider's sign-in state, the terminal, a result line) made of fixed labels and fixed words only; no path, name, label or value. Exit 1 when a check found a problem. It is Ryuzi's own design; no recording of another product's diagnosis exists.
