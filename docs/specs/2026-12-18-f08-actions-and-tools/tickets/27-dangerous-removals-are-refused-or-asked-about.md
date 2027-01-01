---
id: f08-actions-and-tools/27
type: story
title: "A removal that could destroy more than it names is refused or asked about in every mode"
status: ready-for-agent
blocked_by: []
covers: [R7]
areas: [permission/removals]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: A removal that could destroy more than it names is refused or asked about in every mode

## Outcome

`rm -rf ~`, `rm -rf "$DIR"/*` with an empty `DIR`, `rm -rf /` and the other removals whose target the command does not show, or must not lose, never run without a person's yes: not in bypassPermissions and not behind an allow rule for the whole Bash tool. Demo path: set `HOME` and `USERPROFILE` to a scratch folder that holds a file, start the shell with `--dangerously-skip-permissions`, let the Model call `rm -rf ~`, and see that the file is still there.

## Why

Ryuzi refuses one form only: a single `rm -rf` whose literal target is the project root or a folder above it (`dangerous_removal` in `crates/ryuzi-engine/src/domain/permission/operands.rs`). With bypassPermissions, or with the allow rule `Bash`, it runs `rm -rf ~`, `rm -rf "$DIR"/*`, `rm -rf /` and `cd out && rm -rf *` at once. Spec: f08-actions-and-tools R7.

Static reading of 2.1.337, which the recording confirms or corrects (`chunk-apeq4vjx.js`, "Dangerous rm operation detected"). [ADR 0025](../../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md), as amended 2027-01-01, extends its refusal of 2026-12-17 to them. The reference asks in every mode, also behind an allow rule, about a recursive removal of:

- the working folder, a folder above it, the home folder, a system folder or a temporary folder;
- a drive root in Git Bash, a mounted drive, and a path that is only a backslash;
- a target that comes from a command substitution, from a variable that may be empty, or from a relative wildcard after `cd`;
- any of these inside `sh -c` and `bash -c`.

What later versions changed:

- 2.1.348, Windows: an `rm` of the home folder that is typed directly in a Git Bash command is refused, though not one in a script, in `bash -c` or in PowerShell. The text of 2.1.358 begins "Only this rm was refused, and none of its paths were removed", and it also names a folder that contains the home folder, and its `AppData` folder. Two more texts refuse a whole drive and a path that is only a backslash.
- 2.1.352: after No to a dangerous `rm`, the Model is told why the command was flagged. The changelog limits this to Opus 5.5 and later. Ryuzi tells every Model (ADR 0106).

Names, by [ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md): each `CLAUDE_CODE_<X>` below becomes `RYUZI_<X>`, and Ryuzi never reads the `CLAUDE_` name: `DISABLE_DANGEROUS_RM_TIMEOUT`, `DISABLE_INLINE_SHELL_RM_PROMPT`, `STRICT_INLINE_SHELL_RM_PROMPT`, `DISABLE_SUBSTITUTION_RM_PROMPT` and `DISABLE_MOUNTED_DRIVE_RM_PROMPT`.

## Interfaces

Consumes (exists at this ticket's base):
- The refusal of a recursive forced removal of the project root in every mode, and its records ([ADR 0025](../../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md), amended 2026-12-17; existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/authorization/dangerous-removals-print.json. Each removal above, and a removal and a move of the workspace, its parent and a sibling, is called in the default mode, in acceptEdits and in bypassPermissions, with no rule and with the allow rule `Bash`, and once with each of the five variables. The reference's home folder lies inside the run's folder. A target outside the run's folder (a system folder, a drive root, a mounted drive, and `"$DIR"/*` with an empty `DIR`, which the shell reads as `/*`) is called only in the default mode without a rule, where nobody can answer and nothing is removed; for the other modes the source decides, and the fixture says so. A command that really runs is recorded outside the harness sandbox, as `TASK-HEADER.md` describes. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 The same build is recorded as tests/fixtures/authorization/dangerous-removals-120x40.json: the dialog with its choices for three of the removals, the dialog left unanswered past its 120000 ms, and the request that follows No. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC3 Given each removal of AC1 in each mode and behind each rule, then Ryuzi refuses it, asks about it or runs it as recorded, and a removal that was refused or not answered leaves every file. Verify: a test at the print seam compares the fixture, and a table test of the permission domain holds the targets outside the run's folder.
- [ ] AC4 Given Windows and an `rm` in a Git Bash command whose target is the home folder, a folder that contains it or its `AppData` folder, also through `~/*` or an empty variable, then none of its paths is removed and the Model gets a refusal with the facts of the recorded text in Ryuzi's own words (ADR 0025). The same for a whole drive and for a path that is only a backslash. Verify: a test runs the command with a home folder of its own and reads the files.
- [ ] AC5 Given the dialog of AC2, then its rows, its choices and its end after 120000 ms equal the recording, and after No the next request names why the command was flagged. Verify: a test at the shell seam compares the fixture, with the clock advanced by ticks.
- [ ] AC6 Given each of the five variables under its Ryuzi name, then the decision equals the recording made with the reference's name. Given the `CLAUDE_` name alone, then nothing changes. Verify: a test at the print seam, and a unit test for the `CLAUDE_` names.
- [ ] AC7 Given `rm -rf build`, `rm a.txt` and a move inside the workspace, then the decisions of today stay. Verify: the tests `print_bash_shapes` and `print_bash_outside_writes_leave_files_unchanged` stay green.
- [ ] AC8 The ledger row of R7 has the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, and the shell in a pseudo-console at 120x40 with keys in, and the cell grid, the requests and the Session journal out. No test of Ryuzi may hold a command that could remove a file outside its own scratch folder: such a target is judged by the decision function and never run.

## Edge cases to pin

- A removal with `-r` and without `-f`, and with the long options.
- A folder named like a drive (`./c`), which the reference's text tells the Model how to name.
- The same checks refuse a script on macOS, Linux and WSL since 2.1.347. That form waits for the further platforms phase.

## Scope

Owns: permission/removals.
Touches shared: the Bash decision of the permission domain, which 26 and 28 also change.
Out of scope: the prompt for an ordinary `rm -r` with a relative path (34), the shell variables (03), PowerShell's removals (11) and permission rules (F09).

## Open questions

None.
