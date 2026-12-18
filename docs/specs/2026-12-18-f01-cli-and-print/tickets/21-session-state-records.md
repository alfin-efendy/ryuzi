---
id: f01-cli-and-print/21
type: story
title: "Print writes the Session state records"
status: ready-for-agent
blocked_by: []
covers: [R37]
areas: [stream/session-records]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: Print writes the Session state records

## Outcome

A print run in stream-json writes `system/session_state_changed` records when the switch for them is set, `system/session_title_changed` for a Session that has a title, and `system/vcs_state_changed` after a shell command that pushes, merges or rebases. The ledger row of R37 says, for each other subtype of the row, whether the reference writes it on the stdout of a print run that the probe harness can make. Ryuzi writes `local_command` to the Session journal only today. Demo path: run `-p --output-format stream-json --verbose --name "x"` with `RYUZI_EMIT_SESSION_STATE_EVENTS=1` and read the records on stdout.

## Why

No stream-json fixture records these records. Spec: f01-cli-and-print R37. The surface list also gives `system/files_persisted` and `system/local_command_output` to R37, and this ticket treats them like the others. Reading the reference shows what each subtype needs.

- `session_state_changed`: written with `state` when the variable `CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS` is set, and with `sdk_host_only: true` when `CLAUDE_CODE_SDK_READS_SESSION_STATE` is set instead (chunk-3c7cc3zk.js offsets 9855 and 9961). A second writer adds `waiting_on_user` inside the remote runner's I/O class (chunk-2nx44caz.js offset 83336), which ADR 0076 leaves to Ryuzi's own hosts. By ADR 0004 the variables are `RYUZI_EMIT_SESSION_STATE_EVENTS` and `RYUZI_SDK_READS_SESSION_STATE` in Ryuzi. A recording sets the comparator's names, and a Ryuzi test sets Ryuzi's.
- `session_title_changed`: a print run writes it at its start for a Session that has a title, and again when the title changes (`FIl`, chunk-gd9fr95y.js offset 61021, called from chunk-jweyq8hm.js offset 935862). Two other writers belong to the remote bridge (chunk-8wnzpmd9.js offset 21559, chunk-apeq4vjx.js offset 5759425).
- `vcs_state_changed`: written after a shell command that pushes, merges or rebases, with `kind`, an optional `branch` and `cwd` (chunk-19h2agpx.js offset 704648). Its run needs a shell, which cannot start inside the harness sandbox. The recording runs outside it, as TASK-HEADER.md describes.
- `session_metadata`: written for a Model change that arrives as a control request, for a goal, and for artifacts (chunk-jweyq8hm.js offsets 902295 and 285878, chunk-3c7cc3zk.js offset 16475). The control request is F11's.
- `session_writes_lost`: written when the disk is full at exit in stream-json (chunk-jweyq8hm.js offset 239195). The harness cannot fill a disk.
- `commands_changed`: written in stream-json when the list of commands changes (chunk-jweyq8hm.js offset 958316).
- `local_command` and `local_command_output`: the output of a slash command (chunk-nnhbb6n2.js offset 89590). Print mode handles no slash command at this ticket's base (`apps/cli/src/adapters/input/print.rs` has no slash-command code), so no run produces them yet.
- `start_folder` and `checkpoint_done`: written by the remote runner and the remote client (chunk-2nx44caz.js offset 110292, chunk-hq1se2k2.js offset 141488). ADR 0076.
- `shell_cwd`: written only for a PostToolUse hook entry that carries the internal field `sendsShellCwd` (chunk-56csbrsp.js offset 11362).
- `rewind_stand_in`: appended to the conversation by the rewind control request (chunk-jweyq8hm.js offset 388388). The control request is F11's.
- `placed`: a plugin screen message of a desktop host (chunk-apeq4vjx.js offset 3811111). ADR 0076.
- `dev_intent`: a project scan for a host (chunk-pwpdgx7r.js offset 1334, chunk-zf8p56mr.js offset 6230). Not traced further.

## Interfaces

Consumes (exists at this ticket's base):
- The print record writer in `apps/cli/src/adapters/input/print/records.rs` (existing).
- The Session title that `--name` records in print mode (existing, `apps/cli/src/adapters/input/print.rs`).
- The Session journal's `local_command` entry (existing, `crates/ryuzi-engine/src/adapters/output/journal.rs`).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.337 run through the probe harness, when print runs with `--output-format stream-json --verbose` are run with `CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS`, with `CLAUDE_CODE_SDK_READS_SESSION_STATE`, with neither, with a Session name from `--name`, and with a shell command that pushes, merges or rebases (run outside the sandbox), then the stdout of every run is recorded in a new fixture under `tests/fixtures/print/`, and the fixture lists each subtype of this ticket as written or not written on stdout, with the reason for each that no run produced. Verify: manual: the fixture exists and `make docs-check` accepts it, and the pull request names the cases and the reference build.
- [ ] AC2 Given the recording with the switch, when the same run runs in Ryuzi with `RYUZI_EMIT_SESSION_STATE_EVENTS` set, then stdout holds the `system/session_state_changed` records with the recorded `state` values in the recorded order and keys. With `RYUZI_SDK_READS_SESSION_STATE` set instead the records carry `sdk_host_only`, and with neither variable stdout holds none, as recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given the recording with a Session name, when the same run runs in Ryuzi, then stdout holds a `system/session_title_changed` record equal in keys and order to the recorded one. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 Given the recording of a shell command that pushes, merges or rebases, when the same command runs in Ryuzi, then stdout holds a `system/vcs_state_changed` record with the recorded `kind` and keys. Verify: a test at the executable seam compares the fixture.
- [ ] AC5 Given the fixture lists any other subtype of this ticket as written, then Ryuzi writes it equal in keys and order in the same run. Verify: a test per such subtype compares the fixture.
- [ ] AC6 The ledger row of R37 in `ledger.md` names the new tests as proof. Its gap names each subtype that the fixture lists as not written, with its reason. Verify: `make docs-check` prints no failure for the family folder's ledger, and the row's text names each subtype.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`. Guard: the journal still holds the `local_command` entry of a local command, as `apps/cli/tests/terminal_sessions.rs` shows.

## Scope

Owns: stream/session-records.
Touches shared: the stream-json record writer (one new record kind per subtype the fixture lists as written).
Out of scope: how a Session stores or changes its state, which belongs to F06. The control requests (F11) and the remote runner, bridge and client (ADR 0076).

## Hints (may be stale)

The comparator's source is in `D:\Documents\repo\reference\claude-code-2.1.337\modules`; search single files. The harness rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`: a case that starts a shell goes under "To be run outside the sandbox". The existing stream-json tests are in `apps/cli/tests/stream_json.rs`.

## Open questions

None.
