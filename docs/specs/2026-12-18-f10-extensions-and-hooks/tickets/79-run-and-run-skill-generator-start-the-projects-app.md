---
id: f10-extensions-and-hooks/79
type: story
title: "/run and /run-skill-generator start the project's app"
status: ready-for-agent
blocked_by: [25]
covers: [R42]
areas: [skills/run]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 79: /run and /run-skill-generator start the project's app

## Outcome

`/run` starts the app of the project and shows a change at work, and `/run-skill-generator` writes a skill for the project that says how to build, start and drive its app. Demo path: in a small web server's folder type `/run` and read the answer of a request to it.

## Why

Ryuzi has neither skill. Spec: f10-extensions-and-hooks R42, ADR 0109. What the reference does, by static reading of 2.1.337 (chunk-y9wktfe3.js, chunk-dabcwc10.js, chunk-318pwxsh.js) and the files of 2.1.358:

- `/run` is for a person and for the Model. It first looks for a skill of the project that already says how to start the app. Without one it follows one of six patterns, each in a file of its own: a command line program, a server, a terminal program, a desktop app, a web page and a library.
- `/run-skill-generator` is for a person alone. It writes `run-<name>` into the skills folder of the unit that it starts: a short `SKILL.md`, and a driver script where the app needs one. It is done when the app was started and used in this session, and every command in the file was run and worked. A skill that already covers the app is mended and not written again, which 2.1.353 fixed for the root of a monorepo.
- A bundled skill that has files writes them into a private folder, and its body opens with `Base directory for this skill:` and that folder (chunk-aqaj5vq8.js, `Bbc`).

## Interfaces

Consumes (exists at this ticket's base):
- `the table of bundled skills` (from 25)
- The skills of nested project folders (existing).

Produces (exact, because 80 and 83 build on it):
- `the files of a bundled skill`: an entry of the table can name files. At the skill's first load in a Session they are written into a folder that only the user can read, and the body opens with that folder's path.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, then the requests and the records are recorded for `/run`, `/run` with a word, a Skill call of `run` and of `run-skill-generator`, and `/run-skill-generator`; the folder that the body names, its files by name and size, and whether it is there after the run; a Read of one of its files in the `default` mode; and the same skill loaded twice in one Session. Verify: the new fixture tests/fixtures/extensions/run-skills-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the first load of a bundled skill with files, then the files are in a private folder under Ryuzi's temporary folder, the body opens with `Base directory for this skill:` and its path, and a Read there runs without a question, as recorded. A second load writes nothing twice. A file that somebody changed in between is written again before the body names the folder, and when that cannot be done the load fails with a reason. Verify: a test at AS1 reads the request and the folder.
- [ ] AC3 Given `/run`, then the body says in Ryuzi's words (ADR 0025, ADR 0079) to look for a project skill first, in the folder of the change and above it, and else to take the pattern of the app's kind from the six files, and to report what the running app showed and not what its tests say. Verify: a test at AS1 reads the request and the six files for these facts.
- [ ] AC4 Given `/run-skill-generator`, then the body asks for the two files of the Why in `.ryuzi/skills/run-<name>` of the unit, and names when it is done. Given a project that has such a skill, in the folder or below it, then it asks to mend that one. The Model cannot start this skill. Verify: a test at AS1 for both cases reads the request, and one for the refused Skill call.
- [ ] AC5 Given the patterns, then each one names commands that exist on Windows, and a program that the user may not have is checked before it is used. Verify: a test runs each command of the patterns for a command line program and a server on the Windows runner.
- [ ] AC6 `/run-skill-generator` and then `/run` were tried on a real Model on one task: a small HTTP server with one route. The written skill starts it, and `/run` shows the route's answer. Verify: manual: the pull request names the Model and holds the skill and the reply. The run needs the owner's yes.
- [ ] AC7 The ledger row of R42 cites the new fixture and tests and loses the two skills from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with a workspace on disk, observed through the requests and the files.

## Edge cases to pin

- A temporary folder that cannot be written: the skill loads without its files and says so.
- Two Sessions of one computer at the same time do not share or remove each other's folder.
- The reference names a browser program of its own in its web pattern. Ryuzi's text names programs that the user can install.

## Scope

Owns: skills/run.
Touches shared: the load of a bundled skill (its files).
Out of scope: `/verify` (80), and the user's browser as a tool (F14).

## Open questions

None.
