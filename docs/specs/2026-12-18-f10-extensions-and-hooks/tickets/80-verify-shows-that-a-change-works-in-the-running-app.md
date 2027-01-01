---
id: f10-extensions-and-hooks/80
type: story
title: "/verify shows that a change works in the running app"
status: ready-for-agent
blocked_by: [79]
covers: [R42]
areas: [skills/verify]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 80: /verify shows that a change works in the running app

## Outcome

`/verify` starts the app, drives it to the changed code and reports `PASS`, `FAIL`, `BLOCKED` or `SKIP` with what it saw. Demo path: change the text that a command prints, type `/verify` and read the report with the command's real output.

## Why

Ryuzi has no `/verify`. Spec: f10-extensions-and-hooks R42, ADR 0109. What the reference does, by static reading of 2.1.337 (chunk-q28p4etq.js, the registration of `tot`) and the skill's file of 2.1.358:

- It finds the change: the commits against the upstream and the uncommitted changes, or what the user named where there is no repository.
- It looks at the change where a user meets it: the terminal, a request to a server, the screen, or the public interface of a library. Tests and a type check do not count, and a change without such a place is `SKIP`.
- It takes a skill of the project for a handle on the app: first one whose name starts with `verifier-`, then one that starts with `run-`. Without either it starts from the project's own files, and writes down what worked as the project's skill `verify`, which then takes the place of the bundled one.
- It tries at least one thing beside the expected way, and keeps the output as evidence.
- A person can start it. Whether the Model can is a flag of the vendor (`tengu_opal_circuit`), and the listing that 2.1.337 sends does not hold it.

## Interfaces

Consumes (exists at this ticket's base):
- `the files of a bundled skill` (from 79)
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, then the requests and the records are recorded for `/verify`, `/verify` with a sentence, a Skill call of `verify`, and both again in a project that has a skill `verify` of its own. Verify: the new fixture tests/fixtures/extensions/verify-skill-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given `/verify [<what to check>]`, then the body holds the facts of the Why in Ryuzi's words (ADR 0025, ADR 0079), names `/run-skill-generator` for an app that cannot be started, and its files hold one example for a command line program and one for a server. Verify: a test at AS1 reads the request and the files.
- [ ] AC3 Given the Skill tool, then the Model can load the skill or not, as the recording shows. The listing and the refusal equal it. Verify: a test at AS1.
- [ ] AC4 Given a project with a skill `verify` in `.ryuzi/skills`, then that one runs for `/verify`, as recorded. Verify: a test at AS1.
- [ ] AC5 Given a change that would delete, publish or send something outside the workspace, then the body asks not to drive it and to name what was left out. Verify: a test at AS1 finds the rule in the body.
- [ ] AC6 `/verify` was tried on a real Model on two tasks: a changed command option, and a change of a comment alone. The first report holds the command's real output and one try beside the expected way. The second is `SKIP`. Verify: manual: the pull request names the Model and holds both reports. The run needs the owner's yes.
- [ ] AC7 The ledger row of R42 cites the new fixture and tests and loses `/verify` from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with a workspace on disk, observed through the requests.

## Edge cases to pin

- A repository without an upstream: the change is measured against the remote's default branch, and without a remote it is the uncommitted one.
- The skill that `/verify` writes goes into the folder of the unit that it started, not into the root of a monorepo.

## Scope

Owns: skills/verify.
Touches shared: none.
Out of scope: starting the app (79), and reviewing the code (75).

## Open questions

None.
