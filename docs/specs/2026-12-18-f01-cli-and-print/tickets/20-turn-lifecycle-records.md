---
id: f01-cli-and-print/20
type: story
title: "Print writes the Turn lifecycle records"
status: draft              # waits for the answers under Open questions
blocked_by: []
covers: [R36]
areas: [stream/turn-records]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: Print writes the Turn lifecycle records

## Outcome

The ledger row of R36 says, for each of the nine Turn lifecycle subtypes, whether the reference writes it on the stdout of a print run that the probe harness can make. Ryuzi writes exactly the ones the reference writes there. Ryuzi writes `turn_duration` to the Session journal only today. Demo path: read the new fixture, run a print Turn in stream-json, and compare its stdout records with the fixture.

## Why

No stream-json fixture records these records. Spec: f01-cli-and-print R36. Reading the reference shows that most of them are not written by an ordinary print run.

- `turn_duration`: built by `vco` for the screen's "Done in Ns" row and stored in the Session file (chunk-apeq4vjx.js offset 6342319). The search found no stdout writer; the SDK schema only describes it (chunk-ct0ywn12.js offset 359334).
- `turn_starting`, `turn_began_before_init` and `ready_idle`: written by the remote runner's I/O class, only when it tees the SDK output for the runner, and with a remote client (chunk-2nx44caz.js offsets 84243 and 98593). The same class writes `keep_alive`, which R42 defers.
- `turn_preempted`: needs the host capability `sdkRapidFollowupPreempt` and the vendor's flag `tengu_zippy_spindle` (default off) (chunk-ht17d8cf.js offset 711, chunk-1fxgzmkf.js offset 120402). A second writer, with the reason `restart`, sits at chunk-jweyq8hm.js offset 473075 and has not been traced.
- `turn_handoff_available`: built from the `turn_handoff` capability that a host sends in its initialize request (chunk-2nx44caz.js offset 29410).
- `post_turn_summary`: written when the run's surface is the remote one (`ccr`) and the summary sink is on (chunk-7pst6nva.js offset 186772).
- `away_summary`: a recap appended to the screen's messages after the user has been away (chunk-7efwbsvy.js offset 2109177).
- `worker_shutting_down`: written by the remote bridge when its worker stops (chunk-70gnx6kr.js offsets 87971 and 124024).

ADR 0076: remote and host capabilities wait for Ryuzi's own hosts. The harness rules say remote sessions do not run there.

## Interfaces

Consumes (exists at this ticket's base):
- The print record writer in `apps/cli/src/adapters/input/print/records.rs` (existing).
- The Session journal's `turn_duration` entry (existing, `crates/ryuzi-engine/src/adapters/output/journal.rs`).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.337 run through the probe harness, when a plain print Turn, a print Turn with a background task, and a stream-json input with a second user record sent while the first Turn runs are each run with `--output-format stream-json --verbose`, then the stdout of every run is recorded in a new fixture under `tests/fixtures/print/`, and the fixture lists each of the nine subtypes as written or not written on stdout, with the reason for each that no run produced. Verify: manual: the fixture exists and `make docs-check` accepts it, and the pull request names the cases and the reference build.
- [ ] AC2 Given that fixture, when the same runs run in Ryuzi, then stdout holds, for each subtype that the fixture lists as written, a `system` record equal in keys and order to the recorded one, and holds none of the others. Verify: a test per written subtype at the executable seam compares the fixture. If the fixture lists none as written, one test shows that none of the nine appears on stdout.
- [ ] AC3 The ledger row of R36 in `ledger.md` names the new test as proof. Its gap names each subtype that the fixture lists as not written, with its reason. Verify: `make docs-check` prints no failure for the family folder's ledger, and the row's text names each subtype.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`. Guard: the journal still holds the `turn_duration` entry of a Turn, as `apps/cli/tests/terminal_sessions.rs` shows.

## Scope

Owns: stream/turn-records.
Touches shared: the stream-json record writer (at most the kinds the fixture lists as written).
Out of scope: how a Turn runs, which belongs to F05. The remote runner and bridge (ADR 0076).

## Hints (may be stale)

The comparator's source is in `D:\Documents\repo\reference\claude-code-2.1.337\modules`; search single files. The harness rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`. The existing stream-json input tests are in `apps/cli/tests/stream_json.rs`, with the fixture `tests/fixtures/print/stream-json-input-batching.json`.

## Open questions

- R36 lists nine subtypes as `in`. The reading above finds a writer that a print run can reach for none of them. The spec owner decides whether they move to a `not-copied` or `deferred` row (ADR 0076), or stay and wait for the fixture of AC1.
- The surface list gives `system/thinking` to R36, and the text of R36 does not name it. The spec owner adds it to R36 or moves it.
