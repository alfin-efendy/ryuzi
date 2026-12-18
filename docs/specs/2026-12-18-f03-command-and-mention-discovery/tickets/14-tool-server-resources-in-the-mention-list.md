---
id: f03-command-and-mention-discovery/14
type: story
title: "An approved tool server's resources are listed and inserted in the @ list"
status: ready-for-agent
blocked_by: [11, 12]
covers: [R26]
areas: [discovery/mcp-resource-mentions]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: An approved tool server's resources are listed and inserted in the @ list

## Outcome

An approved tool server's resources appear in the @ list as `◇ <server>:<uri>`, its resource templates at the first `@`, a chosen one is inserted as `@<server>:<uri> `, and nothing is read before submit. Demo path: approve the mock tool server in the shell and compare the list with `tests/fixtures/discovery/mcp-prompts-and-resources-120x40.json`.

## Why

Row R26 is measured, and Ryuzi lists no tool server resource in the @ list. The templates are measured only as a request with an empty answer. Spec: f03-command-and-mention-discovery R26, and R24 for the inserted form.

## Interfaces

Consumes (exists at this ticket's base):
- The @ list's keys and insertion forms as recorded, each insertion followed by one space (from 11).
- The mock tool server `tools/mcp-peer` that answers `prompts/list` from the prompts it is given at start (name, description, arguments with `required`), declares the prompts capability, and logs every request it receives (from 12).
- The MCP client's discovery, which asks `resources/list` of each server a shell session starts and drops the answer (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's rows for a resource template that the server offers, and its behaviour when `resources/templates/list` fails, are recorded in a new fixture under `tests/fixtures/discovery/`. The existing fixtures record only an empty template list. Verify: manual: the fixture exists, it records its `conditions` as the existing discovery fixtures do (the probe harness), and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the server of `tests/fixtures/discovery/mcp-prompts-and-resources-120x40.json` (resources `probe://notes/today` named `today-notes` and `probe://notes/archive` named `archive-notes`, each with a description), approved in the dialog, when `@` is typed, then rows 31 to 35 equal step 8 of the launch `approved: launch 2`, with the folder `.ryuzi\` for `.claude\` (ADR 0005) in the place the list's own order gives it, and the two resources come after the files in the list, as the note of step 9 records. Verify: a test at the terminal seam compares the fixture, and Down presses past the five files select the resources. The place of the resources before the built-in agents is not compared (F12).
- [ ] AC3 Given the same server, when `@probe` is typed, then rows 34 and 35 equal step 11: `◇ probe:probe://notes/today` with `Probe notes for today` and `◇ probe:probe://notes/archive` with `Archived probe notes`. Verify: a test at the terminal seam compares the fixture.
- [ ] AC4 Given `@archive` and one Down press in a run directory whose path holds none of the query's letters in order (form A of `runDirForms` in `tests/fixtures/discovery/agent-and-resource-mentions-120x40.json`), when Enter is pressed, then the draft holds `@probe:probe://notes/archive` and one space, and typing `summarize it` adds to it. Verify: a test at the terminal seam compares the fixture's launch 3, steps 0 to 3.
- [ ] AC5 Given the list is open, then the server's log holds no `resources/read`, and `resources/templates/list` is requested when `@` is first typed and not at startup, as `serverMethods` of the launches `approved: launch 1` and `approved: launch 2` record. Verify: a test at the terminal seam reads the server's log.
- [ ] AC6 Given the recording of AC1, then the template rows and the failed-list behaviour equal it. Verify: a test at the terminal seam compares the new fixture.
- [ ] AC7 The ledger row of R26 has the state `delivered` with the new tests as proof and no gap, and the gap of R24 about resources is gone. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

What a replay cannot compare, by decision:
- The rows of the built-in agents (F12), because Ryuzi ships none.
- The footer row, because Ryuzi has no auto mode (`tests/fixtures/authorization/mode-cycle-no-auto-120x40.json`).
- Forms B and C of the run directory in AC4. There the first row is the run directory and the resource is not first, which is the file index's absolute-path rule (09).

## Edge cases to pin

- `<server>` in a row is the name under `mcpServers` in `.mcp.json`.
- A resource without a description shows its name in the description column: `◇ probe:probe://note   note` in step 1 of the launch `mc-tty-resource` of `tests/fixtures/discovery/mcp-prompt-submit-and-resource-name-120x40.json`.
- Resources and templates rank by a fuzzy search over the label, name, server and description, with a small penalty for resources (`staticReading` of `tests/fixtures/discovery/mcp-prompts-and-resources-120x40.json`).

## Scope

Owns: discovery/mcp-resource-mentions.
Touches shared: the mention list rows (one source), the MCP client's discovery step, `tools/mcp-peer` (resources and templates).
Out of scope: reading a resource on submit (F07, F11).

## Hints (may be stale)

The reference builds the row in `chunk-7efwbsvy.js` and lists resources and templates in `chunk-bh762e2f.js`. The discovery step that drops the list is `discover` in `crates/ryuzi-engine/src/adapters/output/mcp.rs`.

## Open questions

None.
