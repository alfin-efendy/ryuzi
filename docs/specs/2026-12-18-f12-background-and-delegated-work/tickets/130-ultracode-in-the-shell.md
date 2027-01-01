---
id: f12-background-and-delegated-work/130
type: story
title: "Ultracode is switched and shown in the shell"
status: ready-for-agent
blocked_by: []
covers: [R70]
areas: [workflow/ultracode]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 130: Ultracode is switched and shown in the shell

## Outcome

`/effort ultracode on` turns workflow orchestration on for the Session, the composer and the footer show it, and a typed `ultracode` is announced and can be ignored with Alt+W. Demo path: type `/effort ultracode on` and see ` ultracode ` in the composer's rule.

## Why

`/effort ultracode` is refused in Ryuzi, and nothing shows that Ultracode is on. Both are recorded (`tests/fixtures/selection/effort-levels-and-ultracode-120x40.json`): `⎿  Ultracode on (this session only): dynamic workflows on every task. Effort stays xhigh.`, `⎿  Ultracode off. Effort stays xhigh.`, the row `Ultracode  on` in the effort panel, `◉ xhigh · ultracode · /effort` in the footer and ` ultracode ` in the composer's top rule. The setting and the keyword exist since ticket 31. Spec: f12-background-and-delegated-work R70.

2.1.346: "Fixed Claude still starting workflows after you turn Ultracode off in a conversation that was compacted". Ryuzi looks for its own notes in the history (`standing` in `crates/ryuzi-engine/src/domain/orchestration.rs`). A summary removes them, so after a compaction no note says that Ultracode is off, while the summary can still speak of it.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when Ultracode is turned on, off, and off after a compaction, when `/effort ultracode` is typed with workflows disabled and on a Model without it, when the keyword is typed and Alt+W pressed twice, and when Claude Opus 5.6, Sonnet 5.6 and Opus 5.5 are selected, then the screens and the requests are recorded. Verify: the new fixture tests/fixtures/background/ultracode-358-120x40.json exists and names 2.1.358.
- [ ] AC2 Given `/effort ultracode on`, `off` and `/effort ultracode`, and Tab in the effort panel, then the Session's state, the answers and the panel equal the recordings, nothing is written to a settings file, and the effort level stays. Verify: tests compare both fixtures.
- [ ] AC3 Given Ultracode on, then the logo, the composer's rule and the footer show it as recorded, in the fullscreen and the classic renderer. Verify: tests compare the cells.
- [ ] AC4 Given the word `ultracode` in a draft, then the recorded notice shows. Alt+W makes the prompt go without orchestration, with `ultracode off · alt+w to undo` or the longer notice, and a second press takes that back. Verify: tests compare the fixture and read the request.
- [ ] AC5 Given Ultracode that is turned off after the conversation was compacted with it on, then the next request says that it is off. Given a compaction while it is on, then the next request has the whole instruction again. Verify: a test per case reads the request.
- [ ] AC6 Given each Model of AC1, then Ultracode is offered for those that the recording offers it for, by the Model's own ID and on every Provider that serves it. Another Model gets the recorded answer with its options. Verify: a test per Model.
- [ ] AC7 Given Ultracode on in the shell, then sub-agents are not held to the limit of concurrent ones when the recording shows so (chunk-g998fret.js, `Ro`). Verify: a test with a limit of 2 and three launches.
- [ ] AC8 The ledger row of R70 names the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec: the shell at 120x40 on conhost, keys in, the cell grid and the requests to the mock Provider out.

## Edge cases to pin

- A job or a notification that starts a Turn.
- A Session that is resumed with Ultracode on: it is off, as it held for that Session's process.
- The keyword inside quotes or a path is no keyword, as today.

## Scope

Owns: workflow/ultracode.
Touches shared: the effort panel and `/effort` (f04-provider-access-and-models/20) and the keybinding action `chat:workflowKeywordToggle`.
Out of scope: `workflow-authoring`, the skill that the reference attaches (f10-extensions-and-hooks/25); managed settings for the two keys (f09-settings-and-policy/26); the agent view's `/effort` (112).

## Open questions

None.
