---
id: f15-distribution-and-support/10
type: task
title: "conpty-capture runs on Windows Terminal's console host"
status: ready-for-agent
blocked_by: []
covers: [R23]
areas: [certification/console-host]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: conpty-capture runs on Windows Terminal's console host

## Outcome

With `CONPTY_DLL` set, `tools/conpty-capture` runs a scenario on the console host that Windows Terminal ships, and without it on the inbox console host as before. Demo path: run one scenario that presses Esc after `CSI > 5 u` on both hosts, and read `1b` from the one and `CSI 27 u` from the other.

## Why

The two hosts encode keys differently, and every AS2 comparison runs on the inbox host. Ryuzi once dropped Esc and Ctrl+C in Windows Terminal, and no test could see it (ADR 0083, `esc-ctrlc-rca.md` in the owner's probe folder). ADR 0083 decides this lane: "The new lane will use that switch." ADR 0001, as amended on 2027-01-01, makes this console host the one that the Windows Terminal certification runs on (product-parity/D51). A patched copy of the harness ran on this host on 2026-12-20, without a window. Spec: f15-distribution-and-support R23. f02-terminal-interaction/54 waits for it.

## Interfaces

Consumes (exists at this ticket's base):
- `tools/conpty-capture`, its scenario file, and `apps/cli/tests/common/shell.rs`, which starts it (existing).
Produces:
- `CONPTY_DLL=<path to conpty.dll>`, a variable of `tools/conpty-capture`: the pseudo-console functions come from that library, which starts the `OpenConsole.exe` beside it.
- `the lane on the console host of Windows Terminal`: one command that runs chosen AS2 tests of `apps/cli/tests/` on that host.

## Acceptance criteria

- [ ] AC1 Given no `CONPTY_DLL`, then the tool behaves as before. Verify: its own tests and the terminal lane pass without a change to a fixture.
- [ ] AC2 Given `CONPTY_DLL`, when a scenario asks for the kitty flags with `CSI > 5 u` and presses Esc, Ctrl+C and Ctrl+D, then the program reads `CSI 27 u`, `CSI 99;5 u` and `CSI 100;5 u`, and on the inbox host `1b`, `03` and `04`. Verify: a test of the tool on each host. The one for Windows Terminal's host is `#[ignore]` with a reason that names the variable.
- [ ] AC3 Given `CONPTY_DLL` that names no file, a file without the three functions, or a folder without `OpenConsole.exe`, then the tool ends with an error that names the path and never falls back to the inbox host. Verify: a test per case.
- [ ] AC4 The README says where the two files come from (the package `Microsoft.Windows.Console.ConPTY`, MIT, version 1.25.260303002-preview), how to unpack them outside the repository, and their SHA-256. The tool refuses files with another checksum. Nothing downloads them, and no binary is added to the repository. Verify: read the README, and a test with a changed copy.
- [ ] AC5 While a scenario runs on that host, no window opens. Verify: the test of AC2 reads the host process's main window handle and finds 0.
- [ ] AC6 Given the lane, then the tests for Esc, for Ctrl+C twice and for Shift+Enter of the prompt run on that host and pass, with the keys pressed again after six quiet seconds. Verify: the command of the lane, which `tools/test/` or the README names, and its output in the pull request.
- [ ] AC7 A dated amendment of ADR 0083 says that the lane is built and names its command and the variable. ADR 0001 needs no change: it already says what the certification runs on, and that the inbox host stays the comparison terminal until then. The README's limit that this console host "could not be launched" is gone. Verify: `make docs-index` and `make docs-check` pass, and both texts are read.
- [ ] AC8 The gap of R23 in `ledger.md` names this lane as proof of the console host alone. The row stays open for the comparisons (08, 13, 14) and the checklist (15). Verify: read the row, and `make docs-check` prints no failure.

## Test seam

The tool's own tests, and AS2 of the root spec with the other host.

## Scope

Owns: certification/console-host.
Touches shared: `tools/conpty-capture`, and the start of a launch in `apps/cli/tests/common/shell.rs`.
Out of scope: the window of Windows Terminal (15), the comparisons of every family (08, 13, 14), and recording the reference on this host (13 and 14, and f02-terminal-interaction/54 for its own case).

## Hints (may be stale)

- `D:/ryuzi-probes/orchestrator/tmp/f02-tuitest/openconsole-probe.md` holds the measurements, and `patch-openconsole.py` beside it the change of about 90 lines in `conpty.rs`.

## Open questions

None.
