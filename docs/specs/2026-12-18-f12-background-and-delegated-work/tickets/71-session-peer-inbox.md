---
id: f12-background-and-delegated-work/71
type: story
title: "Register a Session inbox for local peers"
status: ready-for-agent
blocked_by: [17]
covers: [R20]
areas: [session-peer-inbox]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 71: Register a Session inbox for local peers

## Outcome

Demo path: Start two Ryuzi Sessions in a temporary profile and observe inbox registration and removal.

## Why

Ordinary Sessions can exchange messages without a running background supervisor. Spec: f12-background-and-delegated-work R20.

## Interfaces

Consumes (exists at this ticket's base):
- `live Session registration in the profile with pid, identity, cwd and status` (from 17)
Produces (exact, because later tickets and the ledger build on it):
- `a Session peer directory and authenticated local inbox with sender identity, delivery and idle notices`

## Acceptance criteria

- [ ] AC1 Publish a live registration under sessions/<pid>.json in the private profile. Include Session identity, process domain, name when known, status, peer support and messaging endpoint. Retire the registration and inbox at exit without touching another Session. Verify: AS5 with a controlled local peer against `chunk-48dbct1s.js` OPe, Rd and peerProtocol and `bg-launch-piped.json` expected.profile.session for the background example.
- [ ] AC2 On Windows bind a fresh named pipe by default. Accept a valid explicit --messaging-socket-path, refuse a filesystem path or a busy pipe and keep its existing owner. Verify: AS5 in an isolated profile against `chunk-ht86dyvc.js` option and `chunk-nve6b5rm.js` ghc and Shc. Compare visible errors with the source after identity substitution.
- [ ] AC3 Require a valid first authentication frame on Windows. Keep peer and child identities separate. Publish the peer capability privately for the current profile and process only. Do not advertise an inaccessible inbox. Verify: AS5 controlled Sessions with fresh test identities against `chunk-48dbct1s.js` jbs, LJd and $Jd and `chunk-nve6b5rm.js` Pe and keyPublish. Assert no delivery from a different profile without admission, no stale pid routing and no secret in the journal or logs.
- [ ] AC4 Route an admitted message and its one-shot idle reply between the registered peers. Verify: AS5 controlled exchange against `chunk-nve6b5rm.js` notify_when_idle and peer_idle_notice. Check cleanup with a pending reply.
- [ ] AC5 Keep R20 partial for 10. Name the peer exchange as read from source and not measured. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use a temporary profile and Workspace at AS4 or AS5. Check one writer per Session, no effects outside owned paths and no surviving workers. End each Session the test started. Stop only owned processes whose ids the test recorded. The detached service can outlive a launch job. No concurrent comparator recording. Use synthetic local identities only. The ADR in 16 fixes Ryuzi profile names.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: session-peer-inbox.
Touches shared: registration lifecycle in 17.
Out of scope: SendMessage resolution and user decisions (10), remote peers and changing the service protocol.

## Open questions

None.
