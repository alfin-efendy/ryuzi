---
id: f04-provider-access-and-models/06
type: story
title: "The endpoint follows the base URL and a Unix socket, and account commands connect as recorded"
status: ready-for-agent
blocked_by: []
covers: [R13, R57]
areas: [access/endpoint]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: The endpoint follows the base URL and a Unix socket, and account commands connect as recorded

## Outcome

The Provider's endpoint follows the base URL variable or a Unix socket, and the account commands connect only for the recorded purposes. Demo path: set the socket variable and send a prompt to a recording listener on that socket.

## Why

Row R13 is partial: Ryuzi does not read `ANTHROPIC_UNIX_SOCKET`, and `fixtures/access/auth-status-connect-purpose.json` is compared by no test. Spec: f04-provider-access-and-models R13, R57.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a Unix socket variable and a recording listener on that socket, when a prompt is sent, then the request arrives on the socket as the reference's does. Verify: a test at the recording endpoint, after the reference's behaviour is recorded as a fixture by the measuring rules of `AGENTS.md`.
- [ ] AC2 Given `tests/fixtures/access/auth-status-connect-purpose.json`, when the account commands run, then the connection attempts and their purposes equal the recording. Verify: a test at the recording endpoint compares the fixture.
- [ ] AC3 The ledger row of R13 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC4 R57: Requests to the Provider follow the proxy variables (`HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY`, `NO_PROXY` and their `CLAUDE_CODE_` forms), the extra CA certificates (`NODE_EXTRA_CA_CERTS`, `SSL_CERT_FILE`, `SSL_CERT_DIR`, `CLAUDE_CODE_CERT_STORE`), the client certificate for mTLS and the proxy authentication helper (`proxyAuthHelper`). Verify: a test at the family's acceptance seam compares a new recording of the reference, and the ledger row of R57 names that test as its proof.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint.

## Scope

Owns: access/endpoint.
Touches shared: none.
Out of scope: the cloud platforms' endpoints (10).

## Open questions

None.
