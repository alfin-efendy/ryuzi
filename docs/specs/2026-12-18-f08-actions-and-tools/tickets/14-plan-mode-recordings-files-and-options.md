---
id: f08-actions-and-tools/14
type: story
title: "Plan mode matches its recordings, plan files and options"
status: ready-for-agent
blocked_by: []
covers: [R26, R27, R28]
areas: [plan-mode]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: Plan mode matches its recordings, plan files and options

## Outcome

The "Ready to code?" dialog offers the clear-context choice when `showClearContextOnPlanAccept` is true. Plan files go under `plansDirectory` where it is set and valid. `--plan-mode-instructions` and the two agent-count variables change the plan-mode reminder in the request as recorded. `--plan-mode-required` and its variable are read, and take effect for a teammate only (F12). Demo path: enter plan mode with each option and setting, and compare the dialog, the plan file's place and the request with the recordings.

## Why

`showClearContextOnPlanAccept`, `plansDirectory`, `--plan-mode-instructions` and the plan variables are not measured, and Ryuzi only parses the two plan options. Spec: f08-actions-and-tools R26, R27, R28, with the deviation of ADR 0041. The dialog without these settings, and `tests/fixtures/authorization/plan-header-restore-120x40.json`, are compared already.

## Interfaces

Consumes (exists at this ticket's base):
- The "Ready to code?" dialog without auto mode, the plan file in the profile's `plans` folder and the plan-mode reminder (existing, ADR 0041).
- The shell's `/clear` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `showClearContextOnPlanAccept`, `plansDirectory`, `--plan-mode-instructions`, `--plan-mode-required`, `CLAUDE_CODE_PLAN_MODE_REQUIRED`, `CLAUDE_CODE_PLAN_V2_AGENT_COUNT` and `CLAUDE_CODE_PLAN_V2_EXPLORE_AGENT_COUNT` are recorded as fixtures, with the harness of `stock/TASK-HEADER.md`. The cases are (a) the dialog with `showClearContextOnPlanAccept` true, each choice taken, and the next request; (b) `plansDirectory` set to a folder inside the project, to one outside it, to one under a folder the comparator loads files from (`.claude/skills`); (c) `--plan-mode-instructions` with a marker text in print mode with `--permission-mode plan`, and without `-p`; (d) each count variable unset and set to 2, 10, 0, 11 and `abc`; (e) a lone Session started with `--plan-mode-required`, and one with the variable, that enters plan mode and exits it. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--plan-mode-instructions` without `-p`, then the launch ends with the recorded error line and exit status. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given case (a), then the dialog's choices and the choice that clears the context equal the recording, and choosing it leaves the next request and the journal as recorded. A label that names the comparator's assistant names Ryuzi (ADR 0003), and no choice names auto mode (ADR 0041). Given case (b), then the plan file's name and place equal the recordings, and a `plansDirectory` that the reference refuses is refused and the default `plans` folder is used. A folder the reference loads files from is Ryuzi's `.ryuzi` folder here (ADR 0005). Verify: a test at the shell seam compares the fixtures.
- [ ] AC4 Given case (c), then the user's text appears word for word in the plan-mode reminder at the place the recording shows, Ryuzi's own phase text is absent, and Ryuzi's own preamble and its `ExitPlanMode` footer stay. Given case (d), then the plan-mode reminder carries the plan-agent count and the explore-agent count at the places the recording shows: the default is 1 plan agent and 3 explore agents, a value from 1 to 10 replaces it, and any other value leaves the default. The reminder's words are Ryuzi's own, compared by the facts they carry (ADR 0025, ADR 0079). Verify: a test at the print seam compares the fixtures, with the variables set under the names `RYUZI_PLAN_V2_AGENT_COUNT` and `RYUZI_PLAN_V2_EXPLORE_AGENT_COUNT` (ADR 0004).
- [ ] AC5 The ledger rows of R26 and R27 in `ledger.md` have the state `delivered` with the new tests as proof and no gap, and the row of R28 has the state `partial` with the gaps named in Scope. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk, and the shell in a pseudo-console at 120x40 with keys in and the cell grid out. Guard, not a criterion: `plan_header_restore` and the other plan dialog tests keep passing.

## Edge cases to pin

- By the reference's code, `--plan-mode-required` and its variable take effect only where a team identity is set (`--agent-id`, `--agent-name`, `--team-name`): `ExitPlanMode` then sends a plan approval request to the team lead. Case (e) shows that a lone Session changes nothing. The recording decides.
- By the reference's code, the plan-agent count appears in the reminder only when it is above 1.

## Scope

Owns: plan-mode, including the reading of `showClearContextOnPlanAccept`, `plansDirectory`, `--plan-mode-instructions`, `--plan-mode-required` and the three variables.
Touches shared: the settings reader (two keys), the plan-mode reminder text, the root option parser (two options, already parsed).
Out of scope: the keybinding actions of the dialog (F02), the teammate's plan approval request to a team lead (F12), and the reference's default of 3 plan agents for a max-20x, team or enterprise subscription. A harness run has no sign-in, so that default cannot be recorded; its gap stays in the ledger row of R28 together with the teammate request.

## Open questions

None.
