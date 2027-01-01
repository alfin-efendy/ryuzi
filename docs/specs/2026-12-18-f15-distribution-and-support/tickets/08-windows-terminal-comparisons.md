---
id: f15-distribution-and-support/08
type: story
title: "Ryuzi's terminal tests pass on Windows Terminal's console host"
status: ready-for-agent
blocked_by: [10, 13, 14]
covers: [R23]
areas: [certification/whole-lane]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: Ryuzi's terminal tests pass on Windows Terminal's console host

## Outcome

Every terminal test that Ryuzi runs on the inbox console host also runs on the console host that Windows Terminal brings, and passes there, or its difference has a reason that stands in an ADR. Demo path: the command of the lane over all terminal tests, and the table of the differences.

## Why

R23 is `unmeasured`: every AS2 comparison runs on the inbox console host until this certification (ADR 0001, product-parity/D33). The certification is proved on the console host that Windows Terminal brings (product-parity/D51). It writes keys in another form and keeps its cells in another way, so a screen that is right on the inbox host can be wrong there. Ryuzi once dropped Esc and Ctrl+C in Windows Terminal, and no test saw it (ADR 0083). Spec: f15-distribution-and-support R23.

The tests compare Ryuzi with fixtures that hold the reference on the inbox host. Tickets 13 and 14 measure where the reference differs between the two hosts. What they find is the measure for the same cases here.

## Interfaces

Consumes (exists at this ticket's base):
- `the lane on the console host of Windows Terminal`: one command that runs chosen AS2 tests of `apps/cli/tests/` on that host. (from 10)
- `the cases in which the reference's keys, pastes or mouse differ between the two hosts` (from 13)
- `the cases in which the reference's drawing differs between the two hosts` (from 14)
- The terminal tests: those that start `tools/conpty-capture`, most of them in the `terminal_*.rs` files of `apps/cli/tests/` (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given every test that starts `tools/conpty-capture`, when the lane runs them on the console host of Windows Terminal, then a table in the research folder of this spec has the counts of passed and failed tests for each file, the versions of both hosts and the commit. A script lists the tests of the lane on both hosts and finds none that is missing on one. Verify: the script's output in the pull request, and the table is read.
- [ ] AC2 Given a test that fails there, then the table has one row with its name, what differs, and one of three reasons: Ryuzi is wrong, the reference differs in the same way (13 or 14, or a run of its own that this ticket records on both hosts by the same rules), or the test asks for something that only the inbox host does. Verify: no row is without a reason, and each row of the second kind names its fixture.
- [ ] AC3 Given a row in which Ryuzi is wrong, then the fault is repaired here when the change is small, with the test passing on both hosts. Otherwise the family that owns the behaviour gets a ticket, and the row names it. Verify: the tests pass, or the named ticket exists.
- [ ] AC4 Given a test whose right result depends on the host, then it takes the result of the host that it runs on, and says so in its name or its comment. No test is skipped on that host without a row in the table. Verify: read the changed tests, and run them on both hosts.
- [ ] AC5 Given three runs of the lane in a row, then the same tests pass. While they run, no window opens and the foreground window of the desktop does not change. Verify: the three outputs in the pull request, and a check of the foreground window before and after.
- [ ] AC6 `tools/test/` or the README of `tools/conpty-capture` says how to run the whole lane on either host, and how long it takes. Verify: read it and run the command.
- [ ] AC7 The ledger row of R23 is `delivered` with the lane, the fixtures of 13 and 14 and the checklist of 15 as proof, when no row of the table is open and 15 is done. It is `partial` otherwise, and its gap names each open row. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec, on both console hosts.

## Edge cases to pin

- Both hosts get the same environment, `WT_SESSION` included, which the reference and Ryuzi read (`chunk-8ztk2q1k.js`).
- The two hosts can write the same screen in other sequences. A test that compares raw output, and not cells, may differ for that reason alone. It is the third kind of row.
- A test that fails on both hosts is no finding of this ticket.

## Scope

Owns: certification/whole-lane.
Touches shared: the terminal tests of every family, where the result depends on the host.
Out of scope: the switch of the capture tool (10), recording the reference (13, 14), the window itself (15), and further platforms (R24).

## Hints (may be stale)

- Every run uses the quiet-run setup of the owner's probe folder (`quiet-run.ps1` with the window guard, few runs at once).
- The lane has about 1,250 tests. `terminal-shards.ps1` in the same folder splits it into parallel parts.
- Once R23 is delivered, the root spec's sentences that AS2 comparisons run on the inbox host until the certification can change. That is a change of the root spec and not of this ticket.

## Open questions

None.
