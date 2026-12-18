---
id: f01-cli-and-print/22
type: story
title: "Print writes the extension and peer records"
status: draft              # waits for the answers under Open questions
blocked_by: []
covers: [R38]
areas: [stream/extension-records]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: Print writes the extension and peer records

## Outcome

The ledger row of R38 says, for each of the subtypes of the row, whether the reference writes it on the stdout of a print run that the probe harness can make. Ryuzi writes exactly the ones the reference writes there. Demo path: read the new fixture, run a print Turn that finishes an MCP elicitation, and compare its stdout records with the fixture.

## Why

No fixture records these records, and Ryuzi writes none. Spec: f01-cli-and-print R38. The surface list also gives `system/task_list_statuses` to R38, and this ticket treats it like the others. Reading the reference shows what each subtype needs.

- `elicitation_complete`: written when an MCP server confirms that a URL-mode elicitation is complete (chunk-jweyq8hm.js offset 561167). Ryuzi answers `elicitation/create` with -32601 at this ticket's base, and `f11-peer-and-control-protocols/13` builds the elicitation.
- `control_request_progress`: answers progress of an SDK control request such as a side question (chunk-jweyq8hm.js offset 990004). The control protocol is F11's, and Ryuzi has none at this ticket's base.
- `plugin_install`: the status of a plugin install that a print run performs, built by `Wee` (chunk-jweyq8hm.js offset 835912). The install fetches from a marketplace, which the harness cannot reach, because nothing there may leave 127.0.0.1.
- `scheduled_task_fire`: a row that the screen appends when a scheduled task or a `/loop` wakeup fires (`u9r`, chunk-apeq4vjx.js offset 6341540, called from chunk-g2mfk55t.js offset 38113). No print writer was found.
- `peer_message_hold`: reports a held or dropped message of a peer lane (chunk-hq1se2k2.js offset 5839, chunk-jweyq8hm.js offset 277323). The peer lanes are F11's.
- `tool_host_result`: built from a `tool_host_result_lines` attachment that a host supplies (chunk-zm3v3y1y.js offset 22344). ADR 0076.
- `ui_*` (`ui_toast`, `ui_status`, `ui_notify`, `ui_notify_cancel`, `ui_log`, `ui_audio`, `ui_focus`, `ui_invalidate`, `ui_panes`, `ui_placed`, `ui_scroll`): plugin screen updates that a host's `ui_message` control request starts (chunk-jweyq8hm.js offset 750544). ADR 0076.
- `task_list_statuses`: described by the SDK schema only (chunk-ct0ywn12.js). No writer was traced.

ADR 0076: host and remote capabilities wait for Ryuzi's own hosts. The harness rules say the vendor's hosted services and remote sessions do not run there.

## Interfaces

Consumes (exists at this ticket's base):
- The print record writer in `apps/cli/src/adapters/input/print/records.rs` (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.337 run through the probe harness, when the print runs that the harness can make are run with `--output-format stream-json --verbose` (an MCP elicitation that completes if the harness has an MCP server, and a `/loop` or scheduled wakeup), then the stdout of every run is recorded in a new fixture under `tests/fixtures/print/`, and the fixture lists each subtype of R38 as written or not written on stdout, with the reason for each that no run produced. Verify: manual: the fixture exists and `make docs-check` accepts it, and the pull request names the cases and the reference build.
- [ ] AC2 Given that fixture, when the same runs run in Ryuzi, then stdout holds, for each subtype that the fixture lists as written, a `system` record equal in keys and order to the recorded one, and holds none of the others. Verify: a test per written subtype at the executable seam compares the fixture. If the fixture lists none as written, one test shows that no `system` record of R38 appears on stdout.
- [ ] AC3 The ledger row of R38 in `ledger.md` names the new test as proof. Its gap names each subtype that the fixture lists as not written, with its reason. Verify: `make docs-check` prints no failure for the family folder's ledger, and the row's text names each subtype.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`.

## Scope

Owns: stream/extension-records.
Touches shared: the stream-json record writer (at most the kinds the fixture lists as written).
Out of scope: how extensions and peers work, which belongs to F10 and F11. The host's control requests and plugin screens (ADR 0076).

## Hints (may be stale)

The comparator's source is in `D:\Documents\repo\reference\claude-code-2.1.337\modules`; search single files. The harness rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`. Earlier recordings of MCP servers in print mode are under `tests/fixtures/protocols/`.

## Open questions

- `elicitation_complete` needs the elicitation that `f11-peer-and-control-protocols/13` builds. This ticket starts after that ticket is done. The ticket set cannot hold an edge to another spec.
- R38 lists `control_request_progress`, `plugin_install`, `peer_message_hold`, `tool_host_result` and `ui_*` as `in`. Each needs the control protocol, a peer, a host or a marketplace. The spec owner decides whether they move to a `deferred` row (ADR 0076) or to F11's rows.
