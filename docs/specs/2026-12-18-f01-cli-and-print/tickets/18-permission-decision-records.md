---
id: f01-cli-and-print/18
type: story
title: "Print writes the permission decision records"
status: draft              # waits for the answers under Open questions
blocked_by: []
covers: [R33]
areas: [stream/permission-records]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: Print writes the permission decision records

## Outcome

The ledger row of R33 says, for each of `system/permission_retry`, `permission_check_status`, `late_allow_not_run` and `inherited_asks_settled`, whether the reference writes it on the stdout of a print run that the probe harness can make. Ryuzi writes exactly the ones the reference writes there. Ryuzi already writes `permission_denied`. Demo path: read the new fixture, run a print Turn that is refused for need of approval, and read the stdout records.

## Why

Ryuzi writes none of the four records. Reading the reference shows that none of them belongs to an ordinary print run. Spec: f01-cli-and-print R33. ADR 0025 and ADR 0076 decide three of the four.

- `permission_check_status`: the reference writes `checking` when the hosted safety check holds a tool call for more than 4 seconds, and `done` when it ends (class `j_t`, chunk-apeq4vjx.js offset 1563246). Its caller waits on the vendor's server-side classifier (same chunk, offset 5272517). ADR 0025: Ryuzi runs no step that needs a vendor-hosted check, so there is no check to report.
- `late_allow_not_run` and `inherited_asks_settled`: both belong to a remote session that takes its permission answers from stored events (chunk-jweyq8hm.js offset 192661: `request_id`, a retirement writer and "the next worker"; chunk-7pst6nva.js offset 296952: a parked prompt and "SSE catch-up"). The harness rules say remote sessions do not run there. ADR 0076: remote capabilities wait for Ryuzi's own hosts.
- `permission_retry`: the function `Mmd` builds it (chunk-apeq4vjx.js offset 6340906), and its only caller is the retry action of the `/permissions` panel (chunk-tghfrfc6.js offset 111757), which appends it to the screen's message list. No print path writes it.

## Interfaces

Consumes (exists at this ticket's base):
- The print record writer, which already writes `system/permission_denied` (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.337 run through the probe harness, when a print run with `--output-format stream-json --verbose` has a tool call refused for need of approval, and a terminal run retries a denial from `/permissions`, then the stdout of the print run and the Session file of the terminal run are recorded in a new fixture under `tests/fixtures/print/`, and the fixture states whether `permission_retry` appears on the stdout of the print run, in the Session file only, or nowhere. Verify: manual: the fixture exists and `make docs-check` accepts it, and the pull request names the cases and the reference build.
- [ ] AC2 Given that fixture, when the same print run runs in Ryuzi, then stdout holds a `system/permission_retry` record equal in keys and order to the recorded one if the fixture has one on stdout, and none if it does not. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R33 in `ledger.md` names the new test as proof. Its gap names `permission_check_status` (ADR 0025: no hosted check), `late_allow_not_run` and `inherited_asks_settled` (ADR 0076: remote sessions), and `permission_retry` as well if the fixture shows it written by a path Ryuzi lacks. Verify: `make docs-check` prints no failure for the family folder's ledger, and the row's text names each record with its reason.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`. The existing permission tests are guards.

## Scope

Owns: stream/permission-records.
Touches shared: the stream-json record writer (at most one new record kind).
Out of scope: how a permission is decided, which belongs to F08 and F09. The hosted check and the remote control protocol (ADR 0025, ADR 0076).

## Hints (may be stale)

The existing test is in `apps/cli/tests/print/pre_tool.rs`. The records are written in `apps/cli/src/adapters/input/print/records.rs`. The comparator's source is in `D:\Documents\repo\reference\claude-code-2.1.337\modules`; search single files. The harness rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`.

## Open questions

- R33 lists `permission_check_status`, `late_allow_not_run` and `inherited_asks_settled` as `in`, and ADR 0025 and ADR 0076 rule them out. The spec owner moves them to a `not-copied` or `deferred` row. Until then R33 cannot become `delivered`, and this ticket waits.
- Whether `permission_retry` is a stream record at all depends on the fixture of AC1. If it appears only in the Session file, the text of R33 changes as well.
