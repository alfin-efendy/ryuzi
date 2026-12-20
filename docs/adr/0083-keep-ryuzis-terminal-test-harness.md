# 0083. Keep Ryuzi's terminal test harness

- Status: accepted
- Date: 2026-12-20
- Decided by: the orchestrator under owner delegation. The owner had reserved the adoption decision. On 2026-12-20 the owner asked the orchestrator to decide as it recommends and report back.
- Kind: process, terminal tests
- Deviates from reference: no
- Spec: product-parity/D33
- Amends: none
- Amended by: none
- Superseded by: none

## Context

Ryuzi's terminal tests drive the packaged binary and compare what the console shows with recordings of the reference. Under [ADR 0001](0001-parity-contract.md), the inbox Windows console host (`conhost`) remains the comparison terminal until Windows Terminal certification.

Waiting for quiet output after a step took 50.4% of baseline launch time. Codex and grok-build both wait for expected text in their pseudo-terminal tests. PhotoCraft, a graphical editor, advances frames in process. An in-process drawing test alone cannot show how the Windows console host rewrites output or encodes keys.

## Decision

Ryuzi keeps `tools/conpty-capture` and `apps/cli/tests/common/shell.rs` as the engine of its terminal tests. The orchestrator declined to adopt `microsoft/tui-test`. The harness changes in three steps to shorten the terminal lane.

- **Step A is on main.** The tests set `quietMs` in `settle` to 150 ms after a step. The capture tool keeps its 400 ms default for recordings. After the program exits, `fastAfterExit` skips the gaps after keys and caps the quiet window at 50 ms, including during cleanup. With `HARNESS_TIMING_DIR` set, `record_timing` appends a line per launch to `<dir>/<pid>.jsonl`.
- **Step B replaces sleeps that wait for a draw.** Each such step waits for the expected text to appear.
- **Step C splits the longest tests.** In the baseline, `more_keys_after_esc` alone took 443.7 s across its launches.

The terminal lane ran 8 tests in parallel. The runs covered different numbers of tests.

| Measure | Before (400 ms) | Step A (150 ms) |
|---|---|---|
| Tests | 377 | 415 |
| Test process time | 6,866 s | 4,397 s |
| Settle | 3,422 s | 1,192 s |
| After-exit cleanup | 417 s | 62 s |
| Lane | 18.8 min | 13.8 min (12 workers running) |
| Whole gate | 38 min (412 terminal tests) | 24 min (422) |

The baseline lists 359 tests with launch timings and 377 in the pool. The table uses the later handover's pool count and its rounded cleanup time (416.8 s in the baseline). After step A, sleeps still took 1,829 s of 4,279 s of launch time.

## Options not chosen

- **Use `microsoft/tui-test` as the engine.** The source review at `93d61d3c` found that the child always inherits the parent environment. Tests cannot disable terminal replies. The library sends no Win32 input records and leaves no gap between keys in a single write. It starts `OpenConsole.exe` even for comparisons recorded on `conhost`. It cannot terminate the process tree through a job object or close the console while leaving the child running. Its screen model lacks the kitty keyboard stack, `modifyOtherKeys`, modes 2026 and 2031, and the full list of mouse modes. Its escaped log gives wall-clock times without the byte offsets and monotonic times that `Capture` needs.
- **Use `tui-test` only for screen comparisons.** It can supply visible cells, styles and the cursor. Even those launches would inherit the parent environment and answer queries that the scenarios leave unanswered. Clearing the environment would require an intermediate process. The library also reflows rows on resize where the recording harness truncates or pads them.
- **Leave the harness unchanged.** Waiting for quiet took 3,422 s in the baseline. The harness spent 543.1 s on steps after the program had exited.

## Consequences

The shorter window exposed tests that relied on the old delay. The editor hint test now waits for the footer it compares. The Turn key tests keep their previous timing margin.

The harness will add a separate lane for the Windows Terminal console host. ADR 0001 records that access was denied when the harness tried to launch that host. A later probe succeeded with a patched copy of the harness. It used `CONPTY_DLL` to load `conpty.dll`, which starts the adjacent `OpenConsole.exe`. The new lane will use that switch. Its own record will amend ADR 0001 when the lane is built.

The probe reproduced the owner's intermittent loss of Esc and Ctrl+C. In fullscreen the keys worked at launch. After 6 s idle, typing again caused the shell to request the kitty keyboard protocol on the alternate screen. The console host of Windows Terminal 1.25 then sent `CSI 27 u` for Esc and `CSI 99;5 u` for Ctrl+C. The shell dropped both. The inbox host kept sending `1b` and `03`, so the same test passed there. After ticket 02, two presses of Esc cleared the draft and two presses of Ctrl+C exited on the Windows Terminal host. The finding stays open until the owner repeats the smoke test in Windows Terminal.

## Evidence

- [ADR 0001](0001-parity-contract.md) and [Product parity](../specs/2026-12-17-product-parity/spec.md) give the comparison rule and its limit in D33.
- `D:/ryuzi-probes/orchestrator/HANDOVER-2026-12-20-F02-B.md` records the decision, measurements and work left for the console host lane.
- `D:/ryuzi-probes/orchestrator/tmp/f02-tuitest/baseline-base1.txt` gives the baseline breakdown and the longest tests.
- `D:/ryuzi-probes/orchestrator/tmp/f02-tuitest/static-read.md` compares `microsoft/tui-test` at `93d61d3c` with the harness.
- `D:/ryuzi-probes/orchestrator/tmp/f02-tuitest/ref-codex.md`, `D:/ryuzi-probes/orchestrator/tmp/f02-tuitest/ref-grok-build.md` and `D:/ryuzi-probes/orchestrator/tmp/f02-tuitest/ref-photocraft.md` describe how the projects wait for screen changes.
- `D:/ryuzi-probes/orchestrator/tmp/f02-tuitest/esc-ctrlc-rca.md` traces the missed keys. `D:/ryuzi-probes/orchestrator/tmp/f02-tuitest/openconsole-probe.md` compares the hosts and records the replay after ticket 02.
- Commits `f51bf196` and `b4aa1ad8` cover step A in [the test driver](../../apps/cli/tests/common/shell.rs) and [the capture tool](../../tools/conpty-capture/src/main.rs), including the timing adjustments.
