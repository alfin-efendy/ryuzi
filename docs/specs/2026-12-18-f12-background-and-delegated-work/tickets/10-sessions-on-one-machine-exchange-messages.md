---
id: f12-background-and-delegated-work/10
type: story
title: "Sessions on one machine exchange messages"
status: ready-for-agent
blocked_by: [09, 71]
covers: [R20]
areas: [session-messaging]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: Sessions on one machine exchange messages

## Outcome

Demo path: List another Session, send it a message and request a notice when it next becomes idle.

## Why

The receiver’s permissions determine whether the Model can act on the message. Spec: f12-background-and-delegated-work R20.

## Interfaces

Consumes (exists at this ticket's base):
- `a Session peer directory and authenticated local inbox with sender identity, delivery and idle notices` (from 71)
- `local sub-agent lookup and SendMessage validation in both Clients` (from 09)
- The `/list-agents` command (from 09)
Produces (exact, because later tickets and the ledger build on it):
- Local Session recipients in ListAgents and SendMessage

## Acceptance criteria

- [ ] AC1 List live local recipients with their names, references and state. Omit the caller and retired Sessions. Include the same peers in /list-agents. Verify: AS5 local Sessions against `chunk-k56wtb0k.js` listAllPeers and listAgentsForModel. Keep the single-Session control in `list-agents-and-send-message-120x40.json` expected.listResults.
- [ ] AC2 Send by unique name. Compare success, sender identity and body on the next eligible request. For duplicate names deliver nothing and identify the candidate references. Send again by reference to reach only the chosen Session. Verify: AS5 with a mock Provider against `chunk-nkgzbsyw.js` local-session and ambiguous branches. Compare retry guidance by candidate count and required reference.
- [ ] AC3 An explicit crossSessionInbound value wins. `accept` delivers, `hold` waits for review without Model action and `refuse` opts out. With no value deliver automatically between matching permission classes (both bypass or both prompting) and hold mismatches. If the sender supplies no class, hold only for a bypassing receiver. Verify: AS5 matrix against `chunk-w5hzhzjk.js` aYn and crossSessionInbound. Test approval, rejection and zero requests before approval.
- [ ] AC4 With notify_when_idle true and a message, deliver now under AC3 and subscribe once. Check one notice on the next idle transition or exit and none on a second transition. Without the flag, subscribe to nothing. Verify: AS5 mock requests against `chunk-nkgzbsyw.js` notify_when_idle and `chunk-nve6b5rm.js` peer_idle_notice. Keep the required members in expected.definitions.SendMessage of the 09 fixture.
- [ ] AC5 Name 10 and 71 in R20 proof. Mark two-Session cases read from source and not measured. Keep gaps for missing F02 review actions and F03 discovery. Add the other-Session proof to R18 and R19 without closing unrelated gaps. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use a temporary profile and Workspace at AS4 or AS5. Check one writer per Session, no effects outside owned paths and no surviving workers. End each Session the test started. Stop only owned processes whose ids the test recorded. The detached service can outlive a launch job. Use only Ryuzi and controlled local peers for AS5. The harness cannot keep two comparator Clients open.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: session-messaging.
Touches shared: recipient lookup and settings.
Out of scope: cloud or Remote Control (R21), F02 keybindings and F03 alias listing.

## Open questions

None.
