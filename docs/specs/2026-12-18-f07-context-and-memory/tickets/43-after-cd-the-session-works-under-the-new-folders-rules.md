---
id: f07-context-and-memory/43
type: story
title: "After /cd the Session works under the new folder's rules and instructions"
status: ready-for-agent
blocked_by: [13]
covers: [R50]
areas: [context/change-directory]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 43: After /cd the Session works under the new folder's rules and instructions

## Outcome

After `/cd <path>` the instruction files and the permission rules of the new folder apply, to sub-agents as well, and those of the old project end. Demo path: move from a project that allows a command to one that denies it, and see the command refused.

## Why

Ticket 13 builds the command, its first refusals and the environment update. It leaves the Session under the old folder's permission rules, so a call that the new project denies would run. Spec: f07-context-and-memory R50.

- 2.1.348 repaired "subagents not getting the new folder's `CLAUDE.md` after a `/cd`".
- 2.1.346 repaired the model "not getting a folder's `AGENTS.md` after you `/cd` into it". `AGENTS.md` is Ryuzi's own file name (ADR 0026), so this concerns every Session of Ryuzi.

Static reading of the reference, which the recording confirms or corrects (chunk-wzsfm6gq.js):

- A permission rule for `Cd` can refuse the move.
- A failed move prints `Couldn't move to <folder>. The directory may no longer exist, or the session couldn't be moved. Staying in <folder>.`
- A folder whose settings cannot be read prints `Couldn't move to <folder>: its settings can't be checked from here. Run claude there to review them.`
- After the move a line can follow: `Permission to edit the previous directory's .claude files ended with the move`.
- A folder that is not trusted shows the trust dialog with what its settings would allow, and a project's own grants wait for a yes.

## Interfaces

Consumes (exists at this ticket's base):
- `/cd <path>` moves a running Session and its next request carries the environment update (from 13)
- The instruction loader, the permission rules of each settings source, and the trust dialog with its disclosures (existing).
Produces (exact, because 48 builds on it):
- `one reload of the project's settings when the Session's folder changes`

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358, the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` and two folders A and B that each have an instruction file, a rule file, a settings file and a local settings file, when the cases below run, then they are recorded as tests/fixtures/context/cd-new-folder-120x40.json with the rows, the requests and the decisions. The cases are (a) `/cd` to B and then four calls: one that A allows, one that B allows, one that B denies and one that the user settings allow; (b) the same with a grant for the Session given in A; (c) a prompt after the move that starts a sub-agent; (d) a deny rule and an ask rule for `Cd`; (e) B deleted while its trust dialog is open, and B with a settings file that is no JSON; (f) B not trusted, with an allow rule in its settings, answered with Yes and with Esc; (g) a launch in bypass mode. Verify: manual: the fixture exists, names the build, and `make docs-check` accepts it.
- [ ] AC2 Given the cases (a) and (b), when Ryuzi runs them, then each call is allowed, asked about or refused as recorded. No rule of A's project decides a call after the move. Verify: a test at the shell seam compares the decisions.
- [ ] AC3 Given case (c), then the next main request and the sub-agent's request carry B's instruction files in the recorded place, and A's as recorded. Verify: a test at the shell seam compares both requests after the file name substitutions of ADR 0026.
- [ ] AC4 Given case (d), then the rule decides the move, and its text is the recorded one. Verify: a test at the shell seam compares the rows.
- [ ] AC5 Given the cases (e) and (f), then the Session stays where it is or moves as recorded, with the recorded lines, `ryuzi` and `.ryuzi` in place of the reference's names (ADR 0003, ADR 0005). After Esc nothing of B is loaded. Verify: a test at the shell seam compares the rows, the mode and the next request.
- [ ] AC6 Given case (g), then the mode and the lines after the move equal the recording. Verify: the same test.
- [ ] AC7 Given the new tests, when the ledger is updated, then the gap of R50 in `ledger.md` names only what ticket 48 builds. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40, observed through the screen and the requests that the mock Provider records. In the harness a folder inside the working folder is trusted and a sibling folder is not.

## Edge cases to pin

- A move to a subfolder of A keeps A's instruction files, because the walk from the subfolder finds them.
- The Session's journal stays where the recording leaves it. The reference moves the transcript, and Ryuzi's `/resume` must find the Session from B or from A as recorded.
- A Session grant names a path or a command and not a project. Whether it outlives the move is what case (b) records.

## Scope

Owns: context/change-directory.
Touches shared: the permission policy (F08, F09), the instruction loader, the trust dialog (F09) and the sub-agents' context (F12).
Out of scope: hooks, skills, commands, agents and tool servers of the new folder (48), a quoted or dragged-in path, which is one change for `/add-dir`, `/cd` and `/export`, and `set_cwd` of the control protocol (f11-peer-and-control-protocols/40).

## Hints (may be stale)

Risk high: a wrong rule after the move can let an Action run unasked. The reference's reload is in `oQn` and `wo` of chunk-wzsfm6gq.js.

## Open questions

None.
