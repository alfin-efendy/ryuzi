---
id: f07-context-and-memory/16
type: story
title: "The file-mention and attachment switches turn the attachments off"
status: ready-for-agent
blocked_by: []
covers: [R26]
areas: [context/attachment-switches]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: The file-mention and attachment switches turn the attachments off

## Outcome

The file-mention switch `RYUZI_DISABLE_FILE_MENTIONS` and the attachment switch `RYUZI_DISABLE_ATTACHMENTS` turn off the attachments of mentions and of queued messages, as far as the recording shows. Demo path: set a switch and submit a prompt with a mention.

## Why

Nothing records the two switches, and Ryuzi reads neither. Their names follow ADR 0004 from the comparator's `CLAUDE_CODE_DISABLE_FILE_MENTIONS` and `CLAUDE_CODE_DISABLE_ATTACHMENTS`. Spec: f07-context-and-memory R26.

## Interfaces

Consumes (exists at this ticket's base):
- The mention attachment code of the submitted prompt, in print and in the shell (existing).
- The queued-message delivery of the shell (existing; F02).
Produces (exact, because no other ticket builds on it):
- Nothing.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.337 run offline in print mode with a prompt that mentions an existing file, when each of these runs, then the observations are recorded in the new fixture tests/fixtures/context/attachment-switches-print.json: (a) no switch, (b) `CLAUDE_CODE_DISABLE_FILE_MENTIONS=1`, (c) `CLAUDE_CODE_DISABLE_ATTACHMENTS=1`, (d) both. Each case records the blocks of the first user message and whether the `Read` call and result of the mention are present. Verify: the file exists with the members of `tests/fixtures/context/file-mentions-more-print.json`, and `make docs-check` exits 0.
- [ ] AC2 Given the pinned reference build run offline in the interactive shell at 120x40, when a second prompt that mentions an existing file is typed while the first Turn runs (its reply held with `b2.held`), under the cases (a) to (d) of AC1, then the observations are recorded in the new fixture tests/fixtures/context/attachment-switches-queued-120x40.json. Each case records the request that delivers the queued message. Verify: the file exists with the members named in AC1, and `make docs-check` exits 0.
- [ ] AC3 Given the first fixture, when Ryuzi runs the same cases with `RYUZI_` names in place of `CLAUDE_CODE_` (ADR 0004), then the `Read` call and result of the mention are present or absent as recorded, and the other blocks of the first user message equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 Given the second fixture, when Ryuzi runs the same cases, then the queued message's request carries or lacks its attachments as recorded. Verify: a test at the shell seam (AS2) compares the fixture.
- [ ] AC5 The ledger row of R26 in `ledger.md` names the new tests as proof. Its state is `delivered` when the recordings show that `CLAUDE_CODE_DISABLE_ATTACHMENTS` removes nothing but these attachments. Otherwise it is `partial`, and the gap names each other kind that goes and the family that owns it. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). AC4 runs at AS2 on conhost at 120x40 (ADR 0001). A queued message cannot be made in print mode by the harness, because the harness gives stdin at launch, so it is recorded in the shell. The existing tests of the area stay as guards.

## Scope

Owns: context/attachment-switches.
Touches shared: none.
Out of scope: queueing messages (F02). The attachments of other kinds that `RYUZI_DISABLE_ATTACHMENTS` also removes in the reference, such as the task budget reminder (F05). The reference returns before it builds any attachment (chunk-apeq4vjx.js, `CLAUDE_CODE_DISABLE_ATTACHMENTS`), so more kinds may go. A recording that shows one puts it into the gap of AC5, and it is not built here.

## Hints (may be stale)

The existing tests of the area are in `apps/cli/tests/context.rs` and `apps/cli/tests/terminal_discovery.rs`.

## Open questions

None.
