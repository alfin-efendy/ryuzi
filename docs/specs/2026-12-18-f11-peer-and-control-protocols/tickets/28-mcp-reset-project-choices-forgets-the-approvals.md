---
id: f11-peer-and-control-protocols/28
type: story
title: "mcp reset-project-choices forgets the approvals"
status: ready-for-agent
blocked_by: []
covers: [R29]
areas: [cli/mcp-reset]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: mcp reset-project-choices forgets the approvals

## Outcome

`mcp reset-project-choices` forgets every approval and rejection of the project's `.mcp.json` servers that the Workspace's local settings file holds. Demo path: approve a server in the shell, run the command and start the shell again.

## Why

`tests/fixtures/protocols/mcp-cli-reset-project-choices.json` records the command with an approved and a rejected server, and `tests/fixtures/protocols/mcp-reset-project-120x40.json` the next launch. Ryuzi only knows its name (`apps/cli/src/adapters/input/cli/hidden.rs`). The reference clears `enabledMcpjsonServers`, `disabledMcpjsonServers` and `enableAllProjectMcpServers` from the local settings file, then says which servers are still approved or rejected by other settings (`chunk-ra28q5dq.js`). Ryuzi keeps these answers in the local settings file and reads them also from the user settings file (`project_mcp_settings` in `crates/ryuzi-engine/src/adapters/output/settings.rs`). Spec: f11-peer-and-control-protocols R29.

## Interfaces

Consumes (exists at this ticket's base):
- The answers of the shell's `.mcp.json` question, written to the local settings file by `record_mcp_choice` and read by `project_mcp_settings` (existing).
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `mcp reset-project-choices` is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. Each case is one print-mode run of the harness, with the answers seeded through the case's `local_settings` and `user_settings`. The cases are those the two fixtures leave out: (a) a `.mcp.json` with three servers, one in `enabledMcpjsonServers`, one in `disabledMcpjsonServers` and one with no answer; (b) `enableAllProjectMcpServers` set to `true`; (c) a server approved in the user settings file too, and one rejected there; (d) no answer anywhere; (e) a local settings file that holds other keys, which must stay; (f) a local settings file that is not valid JSON, and one that the reference refuses with `settings.local.json carries validation warnings` (`chunk-ra28q5dq.js`). Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each case and the step of `mcp-cli-reset-project-choices.json`, then stdout, stderr, exit status and the local settings file equal the recording: the three keys are gone and every other key stays, and in case (f) the file does not change. The recorded sentences are compared with `claude` replaced by `ryuzi` (ADR 0003), and the settings file is the Workspace's `.ryuzi/settings.local.json` (ADR 0005). Verify: a test at AS1 compares the fixtures.
- [ ] AC3 Given a server that is approved or rejected in the user settings file, when the command ran, then the user settings file is unchanged and the output says that other settings still decide that server, as case (c) records. Verify: a test at AS1 compares the fixture and the user settings file.
- [ ] AC4 Given the answers were reset, then the shell asks about the `.mcp.json` servers that no other source approves or rejects, and starts none of them before the answer, as at a first launch. Verify: a test at AS2 starts the shell on conhost in a fresh workspace with one `.mcp.json` server, records the question's screen, answers it, runs the command, starts the shell again, and finds the same question on the same screen as the first time. Two servers in one question are ticket 5's (the launch of `apps/cli/tests/terminal_mcp.rs::project_mcp_yes_use_replays_recording` is the model).
- [ ] AC5 The ledger row of R29 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, stderr, the exit status and the settings files. AS2 of the root spec: the shell on conhost with recorded keys, observed through the screen.

## Scope

Owns: cli/mcp-reset.
Touches shared: the `mcp` parser (`Command` and `parse` in `apps/cli/src/adapters/input/cli/mcp.rs`).
Out of scope: the question itself and its several-server form (ticket 5), and the approvals that the reference also keeps in its legacy profile file, `~/.claude.json`, which Ryuzi never reads (ADR 0004).

## Open questions

None.
