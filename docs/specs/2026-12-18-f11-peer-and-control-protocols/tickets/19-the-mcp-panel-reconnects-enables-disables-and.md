---
id: f11-peer-and-control-protocols/19
type: story
title: "The /mcp panel reconnects, enables, disables and authenticates"
status: ready-for-agent
blocked_by: [20]
covers: [R21]
areas: [mcp/panel]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: The /mcp panel reconnects, enables, disables and authenticates

## Outcome

`/mcp` opens a server's details with Reconnect, Enable, Disable and Authenticate, `/mcp reconnect`, `/mcp enable` and `/mcp disable` take a server or `all`, and a remote server that answers 401 is listed as needing sign-in. Demo path: open `/mcp`, choose a server that needs a sign-in and press Authenticate.

## Why

The panel's Reconnect and Disable for stdio servers are built and compared (`mcp_panel_reconnect_and_disable_120x40` in `apps/cli/src/adapters/input/tui/tests/mcp_recordings.rs`, against `tests/fixtures/protocols/mcp-panel-reconnect-and-disable-120x40.json`). The arguments of `/mcp`, Enable (the fixture says "Not covered: Enable after disabling") and Authenticate (`mcp-panel-authenticate-120x40.json`) are not built or not recorded. The shell starts HTTP servers too, but it never shows one as needing sign-in: `/mcp` lists connected servers only. Spec: f11-peer-and-control-protocols R21.

## Interfaces

Consumes (exists at this ticket's base):
- The authorization address that the sign-in of ticket 20 reports to its caller before it waits for the callback, its cancellation, and the opener of an authorization address (from 20).
- The panel, its stdio servers, Reconnect and Disable, and their tests (existing).
- The `http` client of the print path, `crates/ryuzi-engine/src/adapters/output/mcp/http.rs` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the `/mcp` arguments and for Enable is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, in the terminal of the harness (120 by 40). The cases are `/mcp reconnect <server>`, `/mcp reconnect all`, `/mcp enable <server>`, `/mcp enable all`, `/mcp disable <server>`, `/mcp disable all`, each with an unknown server and with no argument, and the panel's Enable after Disable. The reference has a second form of the command for print mode (chunk-apeq4vjx.js, the `/mcp` of type `local` with `supportsNonInteractive`), so `-p "/mcp"` and the three arguments are recorded with text, json and stream-json output too: stdout, the exit status, the records, the settings they write and the number of requests. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each `/mcp` argument form of AC1, then it acts and prints as recorded, including the settings it writes. Verify: a test at AS2 compares the fixture, with the identity substitutions of ADR 0003.
- [ ] AC3 Given a disabled server in the panel's details, then Enable acts and draws as recorded. Verify: a test at AS2 compares the fixture.
- [ ] AC4 Given a remote server that answers 401 at start-up, then the shell shows the notice above the transcript and `/mcp` lists the server as needing sign-in, as `steps[0]` to `steps[2]` of `mcp-panel-authenticate-120x40.json` record, and the requests to the peer equal its `startupExchange` with `User-Agent: ryuzi/<version>` in place of the reference's value (ADR 0050, part 1). Verify: a test at AS2 and AS5 compares the fixture.
- [ ] AC5 Given Authenticate on that server, then the screens of `steps[3]` to `steps[7]` of the same fixture appear: the sign-in screen with the address and the field for a pasted redirect address, and Esc back to the menu. The registration sends `client_name` `Ryuzi (<server name>)` (ADR 0050, part 5), and the address is handed to the opener of ticket 20, which starts the command named by `BROWSER`, as the fixture records. The pasted-redirect path and a completed sign-in are not recorded and are not compared. Verify: a test at AS2 compares the fixture.
- [ ] AC6 The ledger row of R21 in `ledger.md` names the new tests as proof, and its gap names only what ticket 58 builds. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC7 Given `-p "/mcp"` and `-p "/mcp reconnect|enable|disable [<server>|all]"`, then print mode prints the recorded answer with the servers' states in each output format, changes what the shell's form changes, and sends no request. Verify: a test at AS1 for each form compares the fixture.

## Test seam

AS1 of the root spec for the print form. AS2 of the root spec: the shell on conhost with recorded keys, observed through the screen. The peer of AC4 and AC5 is the controlled peer `tools/mcp-peer` in HTTP mode with `--auth` (AS5). The existing `mcp_panel_reconnect_and_disable_120x40` and `mcp_panel_connected_replays_recording` guard what is built.

## Scope

Owns: mcp/panel.
Touches shared: the shell's start-up of servers (one more case: an `http` entry that answers 401), and the entry of `/mcp` in the table of f01-cli-and-print/28 that says how print mode answers a built-in command. Whichever of the two tickets lands second changes the entry.
Out of scope: the sign-in flow behind Authenticate (tickets 20 and 21), Re-authenticate, Clear authentication and the project's waiting and rejected servers (58), `View skills` (61), and the row of the reference's documentation link, which Ryuzi does not draw.

## Open questions

None.
