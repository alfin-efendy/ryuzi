---
id: f11-peer-and-control-protocols/54
type: story
title: "The client's answer to a permission question saves rules, changes the input or ends the Turn"
status: ready-for-agent
blocked_by: [34]
covers: [R43]
areas: [control/permission-replies]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 54: The client's answer to a permission question saves rules, changes the input or ends the Turn

## Outcome

A client that answers `can_use_tool` can allow a call with another input, allow it "always" with permission updates, refuse it and end the Turn, or report an error, and each answer acts as in the reference. Demo path: answer the question for `mkdir marker` with `updatedPermissions` that add a session rule, and see the next `mkdir` run without a question.

## Why

Ticket 34 builds the two plain answers. The recording names the rest as not covered: "a control_response of subtype error to can_use_tool, updatedInput that differs from the input, updatedPermissions" (`tests/fixtures/protocols/stream-json-control-requests.json`, `coverage`). A client's "always allow" button sends exactly that, so without it every client asks again and again. The reply's schema is in chunk-ct0ywn12.js: `updatedInput`, `updatedPermissions`, `message`, `interrupt`, `toolUseID` and `decisionClassification`; a permission update is one of `addRules`, `replaceRules`, `removeRules`, `setMode`, `addDirectories` and `removeDirectories`, each with a `destination`. Spec: f11-peer-and-control-protocols R43.

## Interfaces

Consumes (exists at this ticket's base):
- `the wait of one can_use_tool request for its reply, with the plain allow and the plain deny` (from 34)
- The permission rules of the Session, the writer of the local, project and user settings files and the added directories (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as tests/fixtures/protocols/stream-json-control-permission-replies.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with the scripted stream-json client of the existing recording. The cases are (a) allow with an `updatedInput` that differs, for a Write; (b) allow with each kind of permission update for each `destination`, followed by a second call that the update covers; (c) deny with `interrupt` `true`, followed by a second user record; (d) a reply of subtype `error`; (e) a reply with no `behavior`, with an unknown one, and with the `toolUseID` of another call. Each case holds the records, the settings files and the workspace after the run. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an allow with another input, then the Action runs with that input and the records show it as recorded. A deny rule that matches the new input still refuses the call. Verify: a test at AS1 compares the fixture and reads the workspace.
- [ ] AC3 Given permission updates, then the rule, mode or directory holds from the next call on, a saved one is written to the file of its `destination` in Ryuzi's own places (ADR 0004, ADR 0005), and the other members of that file stay. Verify: a test at AS1 compares the fixture and reads the files.
- [ ] AC4 Given an update that would set `bypassPermissions` in a run that was not started for it, or a rule against a managed deny, then nothing is granted that ticket 34 or a managed rule refuses. Verify: a test at AS1 for both.
- [ ] AC5 Given a deny with `interrupt` `true`, then the call is refused, the Turn ends once as recorded, and the next user record starts a new Turn. Verify: a test at AS1 compares the fixture.
- [ ] AC6 Given the replies of (d) and (e), then the call is refused with the recorded text, or the request stays open where the recording shows that, and no call runs without an allow. Verify: a test at AS1 compares the fixture.
- [ ] AC7 The ledger row of R43 in `ledger.md` has the state `delivered` with the tests of 34 and of this ticket as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each record, the files of the profile and the workspace.

## Scope

Owns: control/permission-replies.
Touches shared: the writer of settings files (called, not changed).
Out of scope: the suggestions that the request carries (34), `decisionClassification`, which the reference uses for its telemetry and the stored record of the call, and the prompts of the shell (F08).

## Open questions

None.
