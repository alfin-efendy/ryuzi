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

The "Ready to code?" dialog offers the clear-context choice when `showClearContextOnPlanAccept` is true. Plan files go under `plansDirectory` where it is set and valid. `--plan-mode-instructions` changes the plan-mode reminder in the request as recorded. Text typed while "Yes" is selected goes to the Model as feedback. `--plan-mode-required` and its variable are read, and take effect for a teammate only (F12). Demo path: enter plan mode with each option and setting, and compare the dialog, the plan file's place and the request with the recordings.

## Why

`showClearContextOnPlanAccept`, `plansDirectory`, `--plan-mode-instructions` and the plan variables are not measured, and Ryuzi only parses the two plan options. Spec: f08-actions-and-tools R26, R27, R28, with the deviation of ADR 0041. The dialog without these settings, and `tests/fixtures/authorization/plan-header-restore-120x40.json`, are compared already.

What later versions changed or mended:

- 2.1.341: if the user starts typing while "Yes" is selected, the words go to the Model as feedback.
- 2.1.345: the Model decides whether to use Explore and Plan agents, and suggests plan mode only when the right approach is unclear. `CLAUDE_CODE_PLAN_V2_AGENT_COUNT` and `CLAUDE_CODE_PLAN_V2_EXPLORE_AGENT_COUNT` have no hit in the strings of 2.1.358, so Ryuzi does not read them.
- 2.1.347: plan mode in `claude -p` spent Turns looking for a tool that is not there. Ryuzi's text in print mode must not name ExitPlanMode or AskUserQuestion where the request does not offer them.
- 2.1.352: a plan approved with "clear context" began without the Model being told its working directory, Model, tools, agents and skills.
- 2.1.352: the user was asked to approve a blank plan when the Model had not saved the plan to its file, and a picture pasted into the approval prompt was lost on approval. Ryuzi shows `Exit plan mode?` for a missing or blank plan.

## Interfaces

Consumes (exists at this ticket's base):
- The "Ready to code?" dialog without auto mode, the plan file in the profile's `plans` folder and the plan-mode reminder (existing, ADR 0041).
- The shell's `/clear` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `showClearContextOnPlanAccept`, `plansDirectory`, `--plan-mode-instructions`, `--plan-mode-required` and `CLAUDE_CODE_PLAN_MODE_REQUIRED` are recorded from the reference build 2.1.358 as fixtures, with the harness of `stock/TASK-HEADER.md`. The cases are (a) the dialog with `showClearContextOnPlanAccept` true, each choice taken, and the next request; (b) `plansDirectory` set to a folder inside the project, to one outside it, to one under a folder the comparator loads files from (`.claude/skills`); (c) `--plan-mode-instructions` with a marker text in print mode with `--permission-mode plan`, and without `-p`; (d) the dialog with text typed while "Yes" is selected and sent, the dialog with a pasted picture and Yes, and ExitPlanMode with no plan file, with a blank one and with a `plan` input beside it; one run with `CLAUDE_CODE_PLAN_V2_AGENT_COUNT` at 2 confirms that the name has no effect; (e) a lone Session started with `--plan-mode-required`, and one with the variable, that enters plan mode and exits it. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--plan-mode-instructions` without `-p`, then the launch ends with the recorded error line and exit status. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given case (a), then the dialog's choices and the choice that clears the context equal the recording, and choosing it leaves the next request and the journal as recorded, where the request names the working directory, the Model, the tools, the agents and the skills. A label that names the comparator's assistant names Ryuzi (ADR 0003), and no choice names auto mode (ADR 0041). Given case (b), then the plan file's name and place equal the recordings, and a `plansDirectory` that the reference refuses is refused and the default `plans` folder is used. A folder the reference loads files from is Ryuzi's `.ryuzi` folder here (ADR 0005). Verify: a test at the shell seam compares the fixtures.
- [ ] AC4 Given case (c), then the user's text appears word for word in the plan-mode reminder at the place the recording shows, Ryuzi's own phase text is absent, and Ryuzi's own preamble and its footer stay. The footer names ExitPlanMode only where the request offers it. The reminder leaves the use of Explore and Plan agents to the Model and gives no count. Its words are Ryuzi's own, compared by the facts they carry (ADR 0025, ADR 0079). Verify: a test at the print seam compares the fixtures, and reads the reminder for every tool name that the request lacks.
- [ ] AC5 Given case (d), then the typed text reaches the Model as the recording carries it, the pasted picture is in the next request, and a missing or blank plan is answered as recorded and not shown as a plan. Verify: a test at the shell seam compares the fixtures.
- [ ] AC6 The ledger rows of R26 and R27 in `ledger.md` have the state `delivered` with the new tests as proof and no gap, and the row of R28 has the state `partial` with the gaps named in Scope. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk, and the shell in a pseudo-console at 120x40 with keys in and the cell grid out. Guard, not a criterion: `plan_header_restore` and the other plan dialog tests keep passing.

## Edge cases to pin

- By the reference's code, `--plan-mode-required` and its variable take effect only where a team identity is set (`--agent-id`, `--agent-name`, `--team-name`): `ExitPlanMode` then sends a plan approval request to the team lead. Case (e) shows that a lone Session changes nothing. The recording decides.
- The first Turn after a shell-mode command, `/goal` or a tool server's prompt carries the plan-mode instructions too. 2.1.352 mended that in the reference, and Ryuzi adds them to every Turn in plan mode already; keep a test for it.

## Scope

Owns: plan-mode, including the reading of `showClearContextOnPlanAccept`, `plansDirectory`, `--plan-mode-instructions`, `--plan-mode-required` and its variable.
Touches shared: the settings reader (two keys), the plan-mode reminder text, the root option parser (two options, already parsed).
Out of scope: the keybinding actions of the dialog (F02), and the teammate's plan approval request to a team lead (F12), which stays as the gap of R28.

## Open questions

None.
