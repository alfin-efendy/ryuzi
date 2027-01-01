---
id: f11-peer-and-control-protocols/22
type: story
title: "mcp login and mcp logout sign a server in and out"
status: ready-for-agent
blocked_by: [21]
covers: [R23]
areas: [cli/mcp-login]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: mcp login and mcp logout sign a server in and out

## Outcome

`ryuzi mcp login <name>` (with `--no-browser`) signs in to a server, and `ryuzi mcp logout <name>` clears its stored sign-in. Demo path: run `mcp login` against a peer that needs a sign-in, with a script as the browser, then `mcp logout`.

## Why

Nothing records `mcp login` or `mcp logout`; Ryuzi only knows their names. Static reading of 2.1.337 (`chunk-ggsw47e4.js`), which the recording confirms or corrects: on a terminal the command also takes the pasted redirect address, and it ends at once when stdin is no terminal. It revokes the stored tokens before the new sign-in starts, which 2.1.354 mended: "Fixed `claude mcp login` signing you out of the MCP server when run without a terminal, such as in CI or over `ssh` without `-t`". Spec: f11-peer-and-control-protocols R23.

## Interfaces

Consumes (exists at this ticket's base):
- The sign-in of one configured server and its token, and the opener of an authorization address (from 20).
- The per-server sign-in state in the protected store, its refresh, and the removal of one server's state (from 21).
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, with the harness's print runs on loopback. The cases are (a) `mcp login <name>` with a script as the `BROWSER` command and a peer that completes the sign-in, with its stdout, stderr, exit status and the profile's files; (b) `mcp login <name> --no-browser` in the terminal of the harness: a pasted redirect address that is right, a pasted text that is none, and Ctrl+C; and the same command with a pipe as stdin; (c) `mcp login` for a name that is not configured, a stdio server, a server that needs no sign-in, a `.mcp.json` server that waits for approval and one that was rejected, a server with a fixed `Authorization` header, and a disabled server; (d) `mcp logout <name>` after (a), for a server with no stored sign-in, and for a name that is not configured; (e) `mcp login` for a server that is signed in already, with a pipe as stdin. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a server that needs a sign-in and a script as `BROWSER`, then `mcp login <name>` prints and exits as recorded in (a), and the script receives the authorization address. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `--no-browser` on a terminal, then no browser command is started, the authorization address is printed, and the prompt `Or paste the redirect URL here: ` takes the address of the browser's page. The right address completes the sign-in, another text is answered with the recorded line and asked for again. Verify: a test at AS2 compares the fixture.
- [ ] AC4 Given the cases of (c), then the output and the exit status equal the recording, `claude` read as `ryuzi` (ADR 0003), and nothing is sent to a server that waits, was rejected or has a fixed header. Verify: a test at AS1 compares the fixture.
- [ ] AC5 Given `mcp logout <name>`, then the tokens of that server are revoked where it allows that, its stored sign-in is cleared, no other server's is touched, and the output and exit status equal recording (d). Verify: a test at AS1 compares the fixture and reads the store after the run, against an in-memory protector.
- [ ] AC6 The ledger row of R23 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC7 Given stdin that is no terminal and a sign-in that the browser does not finish by itself, then the command ends with exit status 1 and the recorded text, which says that this is no interactive terminal, and a sign-in that was stored before still works: nothing was revoked and nothing was removed. Verify: a test at AS1 compares case (e) and makes a call with the old token.
- [ ] AC8 Given Ctrl+C while the command waits, then the exit status is 130, nothing is stored, and a sign-in that was stored before still works. Verify: a test at AS2 compares case (b).

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and the stream records. The peer is the one ticket 20 builds, which issues tokens. Printed text that names the product takes Ryuzi's name (ADR 0003).

## Scope

Owns: cli/mcp-login.
Touches shared: none.
Out of scope: a server that answers with a web page or takes only one port (55), and the opener of the authorization address, which ticket 20 builds.

## Open questions

None.
