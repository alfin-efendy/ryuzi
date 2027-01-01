---
id: f11-peer-and-control-protocols/58
type: story
title: "/mcp renews and clears a sign-in and shows the project's waiting servers"
status: ready-for-agent
blocked_by: [19, 21, 55]
covers: [R21]
areas: [mcp/panel-sign-in]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 58: /mcp renews and clears a sign-in and shows the project's waiting servers

## Outcome

In `/mcp` a signed-in server offers Re-authenticate and Clear authentication, and the project's `.mcp.json` servers that wait for an approval or were rejected stand in the list with what to do about each. Demo path: open `/mcp` in a project with one rejected server and read its row, then sign in to a second server again and cancel it: its tools still work.

## Why

- 2.1.337 offers these rows for a server with a sign-in (chunk-z1mp3hbr.js: "label:"Re-authenticate",value:"reauth""). Ticket 19 builds only Authenticate, so a stored sign-in could not be cleared from the panel.
- 2.1.347: "Fixed Re-authenticate in `/mcp` signing you out of some servers; to revoke the old token, choose Clear authentication first".
- 2.1.352: "Improved `/mcp` to list a project's `.mcp.json` servers that are pending approval or were rejected, with what to do about each". The strings of 2.1.358 hold `Pending approval`, ``run `claude mcp reset-project-choices`, restart, and approve`` and ``restart Claude Code and approve when asked``.
- 2.1.354: "Fixed `/mcp` and `claude mcp list`, `get` and `login` showing raw HTML".

Spec: f11-peer-and-control-protocols R21.

## Interfaces

Consumes (exists at this ticket's base):
- The panel with the details of a remote server and its Authenticate (from 19).
- The stored sign-in of a server and the removal of one server's state, which first revokes its tokens where the server allows it (from 21).
- `the one-line reason of a failed sign-in, which never holds the server's page` (from 55)
- The answers of the `.mcp.json` question in the settings files (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as tests/fixtures/protocols/mcp-panel-sign-in-and-project-servers-120x40.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in the terminal of the harness with the peer of ticket 20 and a script as the browser. The cases are (a) the details of a server with a stored sign-in: its rows, and the row that is marked first; (b) Re-authenticate that finishes, that is cancelled with Esc, and that the server refuses; (c) Clear authentication; (d) a project with one approved, one waiting and one rejected `.mcp.json` server: the list, the details of each and every key on them; (e) a server whose registration answers with an HTML page. Each case holds the peer's log and the profile's files. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a server with a stored sign-in, then its details hold the rows of (a) in the recorded order. Verify: a test at AS2 compares the fixture.
- [ ] AC3 Given Re-authenticate, then the stored sign-in is replaced only when the new one succeeds. After a cancel or a refusal the next call still carries the old token, and nothing was revoked. Verify: a test at AS2 and AS5 reads the peer's log.
- [ ] AC4 Given Clear authentication, then the tokens are revoked where the server allows it, the stored state is gone, and the server is listed as needing a sign-in. Verify: a test at AS2 and AS5 reads the peer's log and the store.
- [ ] AC5 Given the project of (d), then the waiting and the rejected server stand in the list with the recorded hints, `claude` read as `ryuzi` (ADR 0003), and opening or leaving them starts no process and changes no answer. Verify: a test at AS2 compares the fixture and finds no peer log of the two.
- [ ] AC6 Given the server of (e), then the panel shows the one-line reason and no part of the page. Verify: a test at AS2 compares the fixture.
- [ ] AC7 The ledger row of R21 in `ledger.md` has the state `delivered` with the tests of 19 and of this ticket as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell on conhost with recorded keys, observed through the screen, with the peer of ticket 20 (AS5).

## Scope

Owns: mcp/panel-sign-in.
Touches shared: the list and the details of the panel, which 19 changes first.
Out of scope: `View skills` (61), a server that managed policy withholds (29), and the vendor's connectors with their rows (R34).

## Open questions

None.
