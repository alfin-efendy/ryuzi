---
id: f09-settings-and-policy/11
type: story
title: "A settings deny and an ask rule decide a call as recorded"
status: ready-for-agent
blocked_by: []
covers: [R15, R19]
areas: [permissions/rules-decision]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: A settings deny and an ask rule decide a call as recorded

## Outcome

Rules of every source decide a call in both directions, and a settings deny beats a command-line allow. Demo path: run the cases of the two fixtures in print mode and in the shell, and compare the decisions.

## Why

`permission-ask-rules-modes-120x40-and-print.json` and the deny-against-`--allowedTools` cases of `permission-rule-forms-more-print.json` are compared by no test. Both fixtures are in `tests/fixtures/settings/`. Spec: f09-settings-and-policy R15, R19.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given an ask rule in the user file and a Bash call that the rule matches, when a print run calls Bash under the modes `default`, `acceptEdits`, `plan`, `bypassPermissions` and `dontAsk` (the cases `print-*` of `permission-ask-rules-modes-120x40-and-print.json`, without `print-auto`), then the call is denied without a prompt, the call is listed in `permission_denials`, the exit status is 0 and stderr is empty. In every mode but `dontAsk` the tool result is `Ryuzi requested permissions to use Bash, but you haven't granted it yet.`, marked as an error (the reference's `Claude` becomes `Ryuzi`: ADR 0025, ADR 0003). For an Edit under `acceptEdits` the text is `Ryuzi requested permissions to write to {workspace}\src\a.txt, but you haven't granted it yet.` Verify: a test at the print seam compares the cases.
- [ ] AC2 Given `dontAsk` and an ask rule, then the tool result starts with the recorded functional sentence `Permission to use Bash has been denied because Ryuzi is running in don't ask mode.` The guidance that follows is Ryuzi's own wording with the same facts (ADR 0025, ADR 0079): the test compares the first sentence and those facts, not the words. Verify: a test at the print seam compares the case `print-dontAsk`.
- [ ] AC3 Given `--allowedTools 'Bash(mkdir c09-marker)'` and an ask rule for the same call, then the call is still denied as in AC1 (`print-cli-allow-vs-ask`). Given `--disallowedTools 'Bash(mkdir c09-marker)'` and an ask rule, then the tool result is `Permission to use Bash with command mkdir c09-marker has been denied.` (`print-cli-disallow-vs-ask`). Given two calls that two ask rules match in one response, then both results go back in one request, each denied as in AC1 (`print-multi`). Verify: a test at the print seam compares those cases.
- [ ] AC4 Given an ask rule `Write(src/**)` under `acceptEdits`, then the Write runs and stderr holds no warning in print mode (`print-write-acceptEdits-write-rule`). Verify: a test at the print seam compares the case.
- [ ] AC5 Given the shell and the cases of the fixture's interactive part under `default`, `acceptEdits`, `plan`, `bypassPermissions` and `dontAsk` (without the cases of auto mode, which Ryuzi does not offer: ADR 0025), then each call prompts, runs or is denied as the recording says: an ask rule stops an Edit, and also a Write, under `src` at the file prompt even in `acceptEdits`, and `dontAsk` denies without a prompt. Verify: a test at the shell seam compares the decision of each case (whether a prompt opens, whether the call ran, the files left and the requests). The frames of the prompts belong to F08 and are not compared here.
- [ ] AC6 Given a settings deny and a command-line allow of the same call, then the call is denied. A user deny `Bash(mkdir c09-marker)` against `--allowedTools 'Bash(mkdir c09-marker)'` and against `--allowed-tools 'Bash(mkdir c09-marker)'` gives the tool result `Permission to use Bash with command mkdir c09-marker has been denied.` and creates nothing. A project deny `Read(secret/**)` against `--allowedTools Read` gives `<tool_use_error>File is in a directory that is denied by your permission settings.</tool_use_error>` for the Read of `{workspace}\secret\data.txt`. With `--allowed-tools` alone and no deny, the Bash call runs. Verify: a test at the print seam compares the four cases of the group `command line against a settings deny` of `tests/fixtures/settings/permission-rule-forms-more-print.json`.
- [ ] AC7 The ledger rows of R15, R19 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Scope

Owns: permissions/rules-decision.
Touches shared: none.
Out of scope: The rule forms (12, 13). The warning for a rule that never matches (14). The prompt's frames and the texts after a choice (F08). Auto mode and its cases, which Ryuzi does not offer (ADR 0025).

## Open questions

None.
