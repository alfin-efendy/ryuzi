---
id: f15-distribution-and-support/06
type: story
title: "The hand-fetched executable runs on a clean Windows"
status: ready-for-agent
blocked_by: [12]
covers: [R13]
areas: [distribution/clean-install]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: The hand-fetched executable runs on a clean Windows

## Outcome

The release executable, fetched as one file, answers `--help`, `--version` and `doctor` on a GitHub Windows runner that never had Ryuzi, without a request and without a look at another assistant's files. Demo path: start the workflow by hand and read its record.

## Why

R13 is `partial`: the tests run the built executable from fresh folders, not a fetched release, and no check runs it on a clean Windows (AS6). The owner decided on 2027-01-01 that a GitHub runner with an isolated profile folder is the clean Windows (D15 of `../spec.md`). Spec: f15-distribution-and-support R13 (product-parity/D13).

What the run proves: the file alone is enough, it starts without Ryuzi's build folder, it makes its profile where the variables point, it sends nothing, and it leaves another assistant's files alone.

What it does not prove, which the record says too:

- That the executable starts without the Visual C++ runtime. The runner has Visual Studio and its runtimes. Ticket 12 covers this with its list of DLLs, and AC6 repeats that check on the fetched file.
- That it runs on Windows 11. The runner is Windows Server 2025, and its user is an administrator.
- Anything on a screen. The commands run in a pipe.

## Interfaces

Consumes (exists at this ticket's base):
- `the list of the DLLs that the executable may import`, in a test of `apps/cli/tests/` (from 12)
- The workflow files in `.github/workflows/` and the rules for them in the ci-security-pipeline spec: actions pinned to a full commit SHA, `contents: read`, no secret, and a check by actionlint and zizmor (existing).
- `cargo build --locked --release`, which `make release` runs (existing, `Makefile`).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the workflow, when a person starts it, then one job on `windows-2025` builds the release executable and uploads that one file with its SHA-256, and the list of ticket 12 as a text file of its own for AC6. A second job on a fresh runner fetches the executable into a folder of its own, without a checkout of the repository and without Cargo. Verify: the log of the run, and `node --test tools/ci/test/*.test.mjs` passes, with a case that a secret or an action without a pinned commit in this workflow is found.
- [ ] AC2 Given the second job, where `USERPROFILE`, `HOME`, `APPDATA`, `LOCALAPPDATA`, `TEMP` and `TMP` point into an empty folder, `PATH` holds Windows's own folders and no variable holds a key, when `ryuzi --help`, `ryuzi --version` and `ryuzi doctor` run in a pipe, then each prints its answer. `--help` and `--version` exit with 0. `doctor` exits with 0 once ticket 02 is done. Before that it exits with 1, because it counts the missing profile folder as a problem, and its output then has the line `Profile folder: missing` and `Result: 1 problems found`. Verify: the record holds each exit status with the first and the last line of its output.
- [ ] AC3 Given a firewall rule that blocks every outgoing connection of the executable and the audit of connections turned on, when the three commands have run, then the event log has no connection of `ryuzi.exe`, permitted (5156) or blocked (5157). As a control, another program under such a rule tries one connection, and the log has it. Verify: the record holds both counts.
- [ ] AC4 Given a folder `.claude` with a marker file and a file `.claude.json` in the profile folder, and the audit of file access on both, when the three commands have run, then both have the same hash as before and the event log has no access by `ryuzi.exe` (4663). As a control, another program reads the marker file, and the log has it. Verify: the record holds the hashes and both counts.
- [ ] AC5 Given a profile folder whose path holds a space, and then a folder of the executable that nobody may write, then each command of AC2 still answers and exits. Verify: the record holds both runs.
- [ ] AC6 Given the fetched file, when its imported DLLs are listed, then each stands on the list of ticket 12. The record also names which Visual C++ runtime DLLs the runner has in its `System32` folder. Verify: the record holds both lists.
- [ ] AC7 The record is kept as tests/fixtures/cli/clean-install-run.json, with the commit, the SHA-256, the runner's image and its version, the facts of AC2 to AC6, and the three points above that the run does not prove. It holds no path of a person. Verify: manual: a person compares it with the log of the run, and `make docs-check` accepts it.
- [ ] AC8 The ledger row of R13 is `delivered` with the record and the test of ticket 12 as proof. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS6 of the root spec: the executable in an isolated operating-system profile, here a runner that is thrown away after the run.

## Edge cases to pin

- A Ryuzi that finds no profile folder makes one, or `doctor` reports it as missing. Both count as an answer, and no other problem may stand in the report.
- `doctor` prints another report once ticket 02 is done. The record holds only its first and last line, so a later run may differ there.
- Windows marks a file that a browser fetched, and it asks before the first start. The runner's fetch sets no such mark, and the record says so.

## Scope

Owns: distribution/clean-install.
Touches shared: one new workflow file, and `tools/ci/test/workflows.test.mjs`. That test refuses a workflow file that `tools/ci/classify.mjs` does not list, and it asks every listed one for a `classify` job and a gate. This workflow starts by hand and has neither, so the test gets it as a workflow without a gate and keeps its other rules for it: pinned actions, `contents: read` alone, no secret, no `pull_request_target`, no `continue-on-error` and a time limit for each job. The CI and the Security workflow do not change.
Out of scope: publishing a release, an installer (R14), an updater (R15), signing, and the content of the answers (F01, ticket 02 of this spec).

## Hints (may be stale)

- GitHub starts a workflow by hand only once its file is on `main`. Let the workflow also run for a pull request that changes the workflow file itself, so that it is seen before the merge.
- A private repository pays for Windows minutes from one small monthly pool (Constraints of the ci-security-pipeline spec). So the workflow has no schedule and does not run for other pull requests.
- The user of the runner is an administrator, which the firewall rule and both audits need (`auditpol`, `New-NetFirewallRule`, `wevtutil`).
- The image behind `windows-2025` changes. The log of a run names its version.

## Open questions

None.
