---
id: f12-background-and-delegated-work/14
type: story
title: "Yield and Poll wait for and return background events"
status: ready-for-agent
blocked_by: []
covers: [R35]
areas: [background-yield-poll]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: Yield and Poll wait for and return background events

## Outcome

R35 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: in print mode, start a background command that ends after three seconds, call Yield, and read the result that arrives when the command ends. Then run with `RYUZI_POLL_EVENTS=1`, queue one event through the input the new recording shows, call Poll and read the delivered event.

## Why

The open work of R35. Spec: f12-background-and-delegated-work R35.

Variable names. The reference reads `CLAUDE_CODE_<X>`. Ryuzi reads `RYUZI_<X>` and never `CLAUDE_*` (ADR 0004). A recording sets the reference's name, and Ryuzi's test sets the Ryuzi name:

| Reference | Ryuzi |
|---|---|
| `CLAUDE_CODE_POLL_EVENTS` | `RYUZI_POLL_EVENTS` |
| `CLAUDE_CODE_POLL_EVENT_DECLARATIONS` | `RYUZI_POLL_EVENT_DECLARATIONS` |
| `CLAUDE_CODE_QUEUED_NOTIFICATIONS_BY_POLL` | `RYUZI_QUEUED_NOTIFICATIONS_BY_POLL` |

## Interfaces

Consumes (exists at this ticket's base):
- Background commands, task notifications and the notification Turns of print mode (existing, R27).
- Deferred tools and `ToolSearch` (existing; Monitor and TaskStop are loaded the same way).
Produces (exact, because later tickets and the ledger build on it):
- The tools `Yield` and `Poll`, each with an empty input schema (`{}`); the reference's Poll output members are `content`, `eventCount` and `remainingWakeCount`
- R35 evidence for the available tools and explicit gaps for unavailable cases

## Acceptance criteria

- [ ] AC1 Given a new recording tests/fixtures/background/bg-yield-poll-offer-print.json of the reference in print mode, run once with each of `CLAUDE_CODE_POLL_EVENTS` unset and set to `1`, when Ryuzi runs the same two cases, then its first request offers or withholds `Yield` and `Poll` as the recording does (listed at once or loaded through `ToolSearch`), and the input schema of each is empty. Verify: an AS3 test with the mock Provider, which compares the tool names, the input schemas and the offer order.
- [ ] AC2 Given a Model reply that starts a background Bash command `sleep 3; echo Y_END` and then calls Yield, when the command ends, then the Yield result and the stream records are those of a new recording tests/fixtures/background/bg-yield-print.json, including its timing relative to completion. Add two Yield calls in one reply for the duplicate path. Verify: an AS3 test with the mock Provider.
- [ ] AC3 Given `RYUZI_POLL_EVENTS=1` and one event queued as the new recording tests/fixtures/background/bg-poll-print.json shows, when the Model calls Poll, then the result carries the recorded event content and counts, and a second Poll call with nothing queued is answered as recorded. Verify: an AS3 test with the mock Provider.
- [ ] AC4 Given `RYUZI_QUEUED_NOTIFICATIONS_BY_POLL` set and a background command that ends while the Model has Poll, then the end reaches the Model as the new recording tests/fixtures/background/bg-poll-notifications-print.json shows: through the Poll result or through a notification Turn. Verify: an AS3 test with the mock Provider.
- [ ] AC5 Given `RYUZI_POLL_EVENT_DECLARATIONS` set to the value the new recording tests/fixtures/background/bg-poll-declarations-print.json uses, then the request and the Poll result carry what that recording shows. Verify: an AS3 test with the mock Provider.
- [ ] AC6 Keep R35 partial for missing F01 records, F11 host events or unavailable Poll delivery. The ledger row of R35 names 14 and its new proof and carries the state the root spec's rules give for what the recordings cover. Verify: `make docs-check` prints no failure for the family's `ledger.md`, and `make docs-index` leaves `index.md` unchanged afterwards.

## Test seam

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

In AC1 try ToolSearch explicitly. `chunk-qtedghmz.js` Cmo requires an enabled flag and rules out Yield when Poll is active. `chunk-tf66pe1g.js` qA has further gates beyond the boolean switch. If neither run exposes Yield offline, stop after AC1 and report its absence. For AC3–5 try a command completion held across a Poll and compare with a quiet run. Host poll_event input needs auto mode (`chunk-jweyq8hm.js` y0 and r3). Keep that channel out of scope and mark the gate read from source and not measured. Capture the event, wake counts and declaration value. Compare wait purpose and notification routing by fact. For real shell or hook execution follow TASK-HEADER.md. Mark the case and extraction command for the authorized outside-sandbox run. Never leave the sandbox yourself.

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records. By ADR 0025, the tool names, the input keys with their types and the short functional result texts are compared verbatim. Tool descriptions, system-prompt text and longer guidance paragraphs in results (the Poll prompt is longer when `QUEUED_NOTIFICATIONS_BY_POLL` is set) are Ryuzi's own wording and are compared by the facts they carry.

## Edge cases to pin

- In AC2 a second Yield call in the same reply is answered at once, as the reference's code does (`duplicate_call` in `chunk-4qvr4kvv.js`). Record it before pinning it.

## Scope

Owns: background-yield-poll, and the state and proof of the ledger row of R35.
Touches shared: the tool offer of print mode (two entries).
Out of scope: MCP tasks (15). Host event transport (F11) and auto permission mode (product-parity D21).

## Hints (may be stale)

- Fixtures of this row: none yet; the ticket records the reference first, through the harness of `TASK-HEADER.md`. A print case may carry `env` and, in `stdin`, the whole input of the run.
- Source: `chunk-4qvr4kvv.js` (Yield), `chunk-1bpw7cs3.js` (Poll), `chunk-tf66pe1g.js` (`CLAUDE_CODE_POLL_EVENTS` as a boolean that gates Poll).
- The recording decides the open facts of AC3 to AC5: which input queues an event, and what each variable changes. If no input the harness can send queues a Poll event, stop after AC1 and AC2 and report it: the ledger row of R35 then stays `partial` and names Poll.
- The items of this row are listed in `research/surface.md` of the family folder.

## Open questions

None.
