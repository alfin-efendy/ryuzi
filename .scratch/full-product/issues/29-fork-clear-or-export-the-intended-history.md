# P15: Fork, clear or export the intended history

ID: P15

Status: ready-for-agent

Milestone: M3

Families: F06

Seams: S4

Requires gates: D0, M1, M2

Predecessors: P14

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P14: Continue a named Session, or keep it transient](28-continue-a-named-session-or-keep-it-transient.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Per operation, compare parent/child ancestry, current selection and the readable export; no credentials or control inputs in the export. Clearing history does not imply restoring files.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C06](06-characterize-session-lifecycle.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: [P14](28-continue-a-named-session-or-keep-it-transient.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

### 2026-12-13 implementation branch

P15 builds on the tested P14 branch at `2acdbfc`. The implementation used C06's [print fork](../../../fixtures/sessions/print-fork.json), [chosen session ID](../../../fixtures/sessions/print-session-id.json), [interactive forks](../../../fixtures/sessions/interactive-forks-and-ids-120x40.json), [clear and file export](../../../fixtures/sessions/clear-and-export-120x40.json), and [export dialog and paths](../../../fixtures/sessions/export-dialog-and-paths-120x40.json) fixtures and checked the rewrite's export dialog and default name. [ADR 0027](../../../docs/adr/0027-record-fork-ancestry-as-the-comparator-does.md) governs copy ancestry and local command records.

- [Print checks](../../../tests/sessions.rs) cover explicit IDs, the newest Session, fork-of-fork ancestry, an occupied ID and refusal to fork a Session from another Workspace. The latter refusal is Ryuzi's scoped behavior because C06 has no cross-Workspace fork fixture. The source files stay byte-identical.
- [Windows pseudo-console checks](../../../tests/terminal_sessions.rs) cover interactive continue and resume forks, file export, an existing file, dialog overwrite, credential masking, and the new Session after clear. An isolated conhost and loopback run also checked dialog cancellation, the 80-column result wrap, explicit local paths outside the Workspace, the initial profile restriction before review, the parent journals and the Provider message sequence. A check of the pre-change binary confirmed the absent dialog.
- Successful `/clear` writes a new journal and keeps the Active Model and the old Session's files. The journal stores clear and export as local commands. A reopened transcript shows those entries and Provider requests omit them. Export renders visible text with credential-like strings masked. It has no attachment, Provider header or control-record metadata.

Clipboard transfer, `/clear` with a name, `/branch`, unmeasured fork flag combinations, other terminal hosts, and exact differential parity across all fixture conditions remain unverified. Owner clearance and integration remain pending.

### 2026-12-13 review follow-up

- The interactive shell compares the recorded Provider and the available account and endpoint binding before it opens inherited history. A different recipient requires consent and the first prompt. The [fork check](../../../tests/terminal_sessions.rs) declines a changed endpoint and verifies no request or new journal. [Print checks](../../../tests/sessions.rs) include transient and persistent forks with another account. The shell also asks when a legacy or mixed journal has no common binding. This safeguard leaves the launch Model unchanged. Comparator behavior for a different recorded route remains open on P14.
- File and Windows clipboard exports share the same text and masking. The [dialog checks](../../../src/adapters/input/tui/tests.rs) cover explicit choice, cancellation and additional token forms without changing the host clipboard. A new, explicitly named text file can be exported under the profile. Replacing profile state remains refused. The host clipboard and comparator behavior for profile destinations remain unverified.
