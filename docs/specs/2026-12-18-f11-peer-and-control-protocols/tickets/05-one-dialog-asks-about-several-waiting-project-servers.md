---
id: f11-peer-and-control-protocols/05
type: story
title: "One dialog asks about several waiting project servers"
status: ready-for-agent
blocked_by: []
covers: [R4]
areas: [mcp/project-approval]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: One dialog asks about several waiting project servers

## Outcome

The shell asks about several new `.mcp.json` servers in one multi-select dialog, as the reference does, and records the choices in the settings keys. Demo path: open a trusted workspace with two new `.mcp.json` servers and answer the dialog.

## Why

The reference asks about several waiting servers in one multi-select dialog; Ryuzi asks once per server. The recording `tests/fixtures/protocols/ms-two-new-120x40.json` holds only the first screen and one Escape that rejects both, so selecting and enabling are not recorded. Spec: f11-peer-and-control-protocols R4.

2.1.354 changed one more thing about the file itself: on Windows, project "`.mcp.json` files that link to a network share" load "once the folder is trusted". Ryuzi opens `.mcp.json` whether the folder is trusted or not, in print mode to count the servers that it withholds (`project_servers` in `crates/ryuzi-engine/src/adapters/output/mcp.rs`). Opening a share sends the user's Windows sign-in to the computer that the link names, so a folder that nobody trusted must not make Ryuzi do that.

## Interfaces

Consumes (exists at this ticket's base):
- The single-server dialog and its writes to the local settings file (`enabledMcpjsonServers`, `disabledMcpjsonServers`, `enableAllProjectMcpServers`), recorded in `tests/fixtures/settings/hooks-and-mcp-before-trust-120x40-and-print.json` and replayed by `apps/cli/tests/terminal_mcp.rs` (existing).
- The recording `tests/fixtures/protocols/ms-two-new-120x40.json` (existing): two waiting servers `newa` and `newb` show the title `2 new MCP servers found in this project`, the line `Select any you wish to enable.`, both servers selected, the row `Enable selected` and the footer `Space to select · Esc to reject all`, and one Escape writes `disabledMcpjsonServers` `["newa", "newb"]`.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the keys of the multi-select dialog is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, for two waiting servers and for three: Space on the first server, Down and Up, Enter on `Enable selected` with every server selected, with one deselected and with none selected, and the content of the local settings file after each. The screens of `ms-two-new-120x40.json` are not recorded again, and neither are Down, Down and Enter on `Enable selected` with both of two servers selected, with the file after it, which `tests/fixtures/protocols/mcp-reset-project-120x40.json` holds (launch 2). Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given two new `.mcp.json` servers in a trusted workspace, when the shell starts, then one dialog lists both and its rows equal `steps[0].rows` of `ms-two-new-120x40.json` with the identity substitutions of ADR 0003, and one Escape rejects both and writes `disabledMcpjsonServers` `["newa", "newb"]`. Verify: a test at AS2 replays `ms-two-new-120x40.json`.
- [ ] AC3 Given the keys of AC1, then the rows and the content of the local settings file equal the recordings, and a server that was not selected starts no process. Verify: a test at AS2 replays each new recording and launch 2 of `mcp-reset-project-120x40.json`, and reads the settings file after the dialog.
- [ ] AC4 The tests that pin one dialog for each waiting server are replaced by AC2 and AC3: `project_mcp_two_new_servers_rejected_replays_recording`, `project_mcp_use_all_covers_later_waiting_servers` and `project_mcp_two_servers_use_and_continue_in_order` in `apps/cli/tests/terminal_mcp.rs`. The cases for one waiting server (`project_mcp_yes_use_replays_recording`, `project_mcp_yes_continue_replays_recording`, `project_mcp_yes_use_all_replays_recording` and `project_mcp_answers_survive_relaunch`) still pass. Verify: `tools/test/test.ps1 --test terminal_mcp -- --ignored` passes. These tests are `#[ignore]` in the default run (pseudo-console lane).
- [ ] AC5 Given a `.mcp.json` that is a link to a network share, or lies in a folder that is one, when the workspace is not trusted, then Ryuzi reads the link and never follows it: print mode starts none of its servers and its notice says that `.mcp.json` links to a network share and was not read, and the shell opens the file only after the trust question is answered with yes. In a trusted workspace its servers are asked about and start as those of a plain file. Verify: a unit test of the reader for both cases with a stand-in for the step that opens the file, and a test at AS1 on Windows with a link to a share that does not exist.
- [ ] AC6 The ledger row of R4 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell on conhost with recorded keys, observed through the screen.

## Scope

Owns: mcp/project-approval.
Touches shared: the check of a link that f10-extensions-and-hooks/59 uses for skills, commands and agents. Whichever of the two tickets lands first makes it.
Out of scope: `mcp reset-project-choices` (the ticket of R29) and the trust gate of print mode (delivered, R5).

## Open questions

None.
