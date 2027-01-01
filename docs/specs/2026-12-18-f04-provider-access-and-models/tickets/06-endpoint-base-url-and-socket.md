---
id: f04-provider-access-and-models/06
type: story
title: "The endpoint follows the base URL and a Unix socket, and account commands connect as recorded"
status: ready-for-agent
blocked_by: []
covers: [R13, R57]
areas: [access/endpoint]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: The endpoint follows the base URL and a Unix socket, and account commands connect as recorded

## Outcome

The Provider's endpoint follows the base URL variable or a Unix socket, the account commands make no connection of their own, and requests to the Provider follow the proxy variables, the extra CA certificates, the client certificate and the proxy authentication helper as recorded. Demo path: set the socket variable and send a prompt to a recording listener on that socket, then set `HTTPS_PROXY` and run `ryuzi auth status --text`.

## Why

Row R13 is partial: Ryuzi does not read `ANTHROPIC_UNIX_SOCKET`, and `tests/fixtures/access/auth-status-connect-purpose.json` is compared by no test. Row R57 is unmeasured: Ryuzi already reads `HTTPS_PROXY`, `HTTP_PROXY` and `NO_PROXY`, and nothing records the reference's behaviour for them, for `ALL_PROXY`, the CA certificates, the client certificate or `proxyAuthHelper`. Three changes of the reference since 2.1.337 are measured with them: the built-in certificates stay trusted unless the store variable says `system` (changelog 2.1.354), certificates that limit the IP addresses they cover work, and a trusted root or intermediate that is not marked as a certificate authority, or is limited to another use, is refused (both changelog 2.1.347). Spec: f04-provider-access-and-models R13, R57.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing), among them the proxy lookup that reads `HTTPS_PROXY`, `HTTP_PROXY` and `NO_PROXY`.
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's request over a Unix socket (`ANTHROPIC_UNIX_SOCKET`), with a recording listener on that socket, is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. The harness mock listens on TCP only, so the case needs a listener written beside it. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `ANTHROPIC_UNIX_SOCKET` and a recording listener on that socket, when a prompt is sent, then the request arrives on the socket with the request line and the headers the fixture of AC1 records, and nothing goes to the base URL's host. `ANTHROPIC_UNIX_SOCKET` keeps its name because a Provider owns it (ADR 0004). Verify: a test at the recording endpoint compares the fixture, and leaves out `Content-Length` and the body's prose (ADR 0025, ADR 0079).
- [ ] AC3 Given `HTTPS_PROXY`, `HTTP_PROXY` and `NODE_EXTRA_CA_CERTS` as in `tests/fixtures/access/auth-status-connect-purpose.json`, when `auth status`, `auth status --text` and `auth logout` run, then the recording proxy sees no connection at all, because Ryuzi makes none of the reference's remote settings and policy fetches (ADR 0016, ADR 0021), and `auth status --text` ends its key lines with `Proxy: <the proxy URL>` and, for the CA variable, `Additional CA cert(s): <the file>`, in the fixture's order. Verify: a test at the executable seam with a recording proxy compares the lines of the fixture's case `text` and counts the connections.
- [ ] AC4 The reference's behaviour for each of `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY`, `NO_PROXY` and their `CLAUDE_CODE_` forms, for `NODE_EXTRA_CA_CERTS`, `SSL_CERT_FILE`, `SSL_CERT_DIR` and `CLAUDE_CODE_CERT_STORE`, for the client certificate (`CLAUDE_CODE_CLIENT_CERT`, `CLAUDE_CODE_CLIENT_KEY`, `CLAUDE_CODE_CLIENT_KEY_PASSPHRASE`) for `proxyAuthHelper` (with `CLAUDE_CODE_ENABLE_PROXY_AUTH_HELPER` and `CLAUDE_CODE_PROXY_AUTH_HELPER_TTL_MS`), and for `AGENT_PROXY_URL`, `AGENT_PROXY_AUTH_TOKEN` and `CLAUDE_CODE_PROXY_RESOLVES_HOSTS` is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. The recording of the CA certificates and the client certificate needs a loopback TLS listener written beside the harness, as the earlier recording of `auth-status-connect-purpose.json` used. It holds these cases: `CLAUDE_CODE_CERT_STORE` unset and set to `system`; a trusted root without the mark of a certificate authority; a trusted root limited to another use than servers; and a server below a company root that limits the IP addresses it covers, once inside and once outside them. The helper runs through the shell, so its case may have to run outside the sandbox (`stock/TASK-HEADER.md`). Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC5 Given the recordings of AC4, when Ryuzi sends a prompt with each variable, then the connection goes through the proxy or direct, trusts or refuses each certificate case, presents the client certificate and sends the proxy authorization as the recordings show. A refused certificate ends the run with the recorded error, and no request body leaves the machine. The product variables take Ryuzi's names (ADR 0004): `RYUZI_HTTPS_PROXY`, `RYUZI_HTTP_PROXY`, `RYUZI_CERT_STORE`, `RYUZI_CLIENT_CERT`, `RYUZI_CLIENT_KEY`, `RYUZI_CLIENT_KEY_PASSPHRASE`, `RYUZI_ENABLE_PROXY_AUTH_HELPER`, `RYUZI_PROXY_AUTH_HELPER_TTL_MS` and `RYUZI_PROXY_RESOLVES_HOSTS`. `ALL_PROXY`, `NO_PROXY`, `NODE_EXTRA_CA_CERTS`, `SSL_CERT_FILE`, `SSL_CERT_DIR`, `AGENT_PROXY_URL` and `AGENT_PROXY_AUTH_TOKEN` keep their names. No proxy credential or key passphrase appears on a screen, in a log or in the Session record. Verify: a test per recording at the recording endpoint, with a recording proxy and a TLS listener, compares its fixture.
- [ ] AC6 Given an untrusted Workspace whose project or local settings file holds `proxyAuthHelper`, when `ryuzi -p` runs, then the helper does not run and one stderr line names `proxyAuthHelper` and the file (ADR 0006). Verify: a test in print mode with a log beside the script.
- [ ] AC7 The ledger rows of R13 and R57 name the new tests as proof and have no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint. A request's body holds prose that is Ryuzi's own wording (ADR 0025, ADR 0079), so a test compares the request line, the headers the fixtures name and the functional part of the body. The `auth status` output is observed at AS1.

## Scope

Owns: access/endpoint.
Touches shared: the HTTP client's proxy lookup, the text form of `auth status` (two lines).
Out of scope: the cloud platforms' endpoints (deferred, R17).

## Hints (may be stale)

The proxy lookup is `proxy_for` in `crates/ryuzi-engine/src/adapters/output/http.rs`. The Anthropic endpoint is built in `Anthropic::new` in `crates/ryuzi-engine/src/adapters/output/anthropic.rs`. The comment on `auth_status` in `apps/cli/src/adapters/input/cli.rs` says the text form has no proxy line because the client uses no proxy. AC3 replaces that.

## Open questions

None.
