# P15: Fork, clear or export the intended history

ID: P15

Status: ready-for-agent

Milestone: M3

Families: F06

Seams: S4

Requires gates: D0, M1, M2

Predecessors: P14

Clearance: recorded

Integrated: 015fabe for the scope of [P15.json](../clearances/P15.json).

Blocked by: None for the recorded entries ([P15](../clearances/P15.json)). Other entries require separate clearance.

## Delivery

- [x] Per operation, compare parent/child ancestry, current selection and the readable export; no credentials or control inputs in the export. Clearing history does not imply restoring files.
- [x] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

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

### 2026-12-13 paired S4 verification

Ran Claude Code 2.1.337 and Ryuzi against a recording loopback Provider with fake credentials, separate fresh profiles and Workspaces, nonessential traffic disabled, and piped standard streams for print or 120×40 inbox conhost for the shell. Waited for the displayed reply or dialog before taking the next action. Compared exits, the selected Session, ordered model messages, journal record ancestry and exported files. Normalized per-run IDs, paths, timestamps and product labels. Raw evidence is retained externally.

| Case | Result | Evidence ID |
| --- | --- | --- |
| Print fork | Seed one completed Turn, fork it to a chosen UUID, continue to the newest Session, and fork that Session again. Both sides preserve copied message UUIDs, parents, timestamps and original assistant `requestSessionId` values. Both parent files stay byte-identical. An occupied ID, an ID paired with resume without the fork flag, and an absent parent all exit 1 without dispatch or a new journal. | `cb79f980-1943-48a3-aa10-c1276a49db40`, `75fe7923-a622-4fc9-a815-98c1ded082db` |
| Fork flag and chosen shell ID | `--fork-session` alone opens a fresh Session in each mode. In print mode, adding `--session-id` with no source starts a fresh Session at that ID. Shell resume and continue with both flags fork into the specified UUID and keep ancestry. The earlier Ryuzi binary rejected the covered new forms. | `36f266e4-fe16-471e-a43f-dc35d16bb783`, `5ff95219-3246-4e21-84d3-097849c54499` |
| Clear, select and fork | After exporting the original Turn, run `/clear`, submit another Turn and reopen with `--continue`. Both sides keep a preexisting Workspace file, keep the Active Model, and select the new Session. Interactive continue and resume forks restore the intended parent and preserve its bytes across the fork. A plain comparator reopen appended metadata records without message UUIDs. The comparator sends `/clear` and, on a fork of the old Session, `/export` records in its model messages. Ryuzi records both as local commands and excludes them from requests under [ADR 0027](../../../docs/adr/0027-record-fork-ancestry-as-the-comparator-does.md). | `c87fb362-a2ab-4678-bf41-a6ad2c03baa7`, `75fe7923-a622-4fc9-a815-98c1ded082db` |
| Readable export and resubmission | Both sides export the selected transcript as text and resolve a parent-directory path. An explicit duplicate leaves the existing file intact. The file dialog permits cancel and then confirmed replacement. Ryuzi exports the visible command rows and excludes transport and control-record metadata. Where the comparator kept the submitted AWS-style dummy token and an echoed opaque relay credential, Ryuzi replaces those values with `<token>` before formatting. The exported text and default filename use the same credential check. | `c87fb362-a2ab-4678-bf41-a6ad2c03baa7`, `75fe7923-a622-4fc9-a815-98c1ded082db` |

The [print Session tests](../../../tests/sessions.rs) and [shell Session tests](../../../tests/terminal_sessions.rs) exercise the fork forms and the opaque credential regression through the executable. Native clipboard transfer, Windows Terminal, `/clear` with a name, `/branch`, comparator behavior for profile destinations or cross-Workspace forks, and other flag combinations remain unverified here. The export probes used an API key, so live subscription credentials are also unverified. Owner clearance and integration remain pending.

### 2026-12-13 clipboard export check

Windows denied `CreateWindowStationW` with error 5 for the private station, including a request limited to clipboard access and desktop creation. The probe stopped before any Windows clipboard calls. Native transfer remains unverified for both products.

A separate Ryuzi executable built from the same source replaced only `clipboard-win` with a recording dependency. On inbox conhost with a fresh profile and the loopback Provider, submitted a prompt with a dummy credential, opened `/export` and confirmed the focused clipboard destination. The recorded bytes matched the subsequent file export through the end of the copied transcript. The file then included the visible successful copy command and its result. Both outputs masked the dummy credential. In separate fresh profiles, Esc cancelled without a transfer, and a recording dependency that returned an error produced an export refusal without reporting success. Evidence `67ff935a-f64c-4a45-8aac-0fad40695c14`.

### 2026-12-13 review follow-up

Paired conhost evidence `4e0412cd-a167-4c1d-bdd7-d483ebdaf7ab` also covers interactive `--fork-session --session-id UUID` without a source. Both products exit successfully and show the requested ID in the resume hint. Each creates one fresh journal at that ID without inherited ancestry.

The [shell regression](../../../src/adapters/input/tui/tests.rs) checks both opaque credentials after switching Providers and after logout. The file, clipboard and suggested filename use the same Session-local mask. It keeps keyed fingerprints of the credentials connected during the process, including Combo accounts. The fingerprints are never written to disk. A fresh-process regression reproduced a missed credential on export after the original key became unavailable. Under [ADR 0054](../../../docs/adr/0054-mask-known-credentials-in-new-session-records.md), new records now mask connected credentials before append. Both the print and shell tests verify that the next launch sends the saved replacement. The terminal test checks file export with a different credential. Old records are left untouched.

### 2026-12-13 branch acceptance

The owner accepted the scope recorded in [P15](../clearances/P15.json). This supersedes the earlier pending clearance for those entries. Integration into main remains pending.

The [branch review and verification](../waves/p15-p17-p25-p29-review.md) records both review axes and the final executable checks.

### 2026-12-13 independent review follow-up

Known values require 16 bytes for free-text matches. Explicit credential fields also protect shorter values. Environment recipients now use a profile secret and a Session-specific tag. On `/clear` the shell resets the read state and retains folder grants, the Session's allow rules and the permission mode ([ticket 34](34-approve-or-deny-a-particular-action.md)'s comment of that date). See [ADR 0055](../../../docs/adr/0055-keep-inspection-read-only-and-grants-explicit.md), the [checks and limitations](../evidence/P15-review.md) and the [branch report](../waves/p15-p17-p25-p29-follow-up.md). Integration remains pending.

### 2026-12-13 recheck of 7e2ccc4

The [recheck](../waves/p15-p17-p25-p29-recheck.md) covers R1 and R4 through R7. Exports keep ordinary prose and dotted identifiers. Explicit headers, failed connections and rotated grants have additional masking checks. See the [P15 results](../evidence/P15-review.md).

- 2026-12-14, A confirmed overwrite on Windows retries a busy destination for about a quarter of a second and keeps the original file until the replacement succeeds. Ryuzi holds the staging file open through publication or cleanup and reports a cleanup failure. An explicit export still refuses an existing destination, and a confirmed overwrite replaces it as recorded in `fixtures/sessions/export-dialog-and-paths-120x40.json`. A controlled replay in `src/adapters/input/tui/export.rs` reproduced the refusal with a reader that did not share delete access. The original intermittent failure and the process holding the file in that failure remain unverified.

- 2026-12-16, Measured on the comparator, `fixtures/sessions/export-dialog-empty-filename-120x40.json` launch `k-m22-export-filename-enter` and expected (evidence `bda57d27-b1ae-49a7-a3b9-ca09ad04bb1d`) record that after the default export name is cleared, Enter keeps the filename form open and adds `✘ File name is required`, shifting the rows up by one, with no new request and no export file written. Ryuzi keeps the empty filename form open without that error row.
