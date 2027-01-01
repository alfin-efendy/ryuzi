---
id: f11-peer-and-control-protocols/64
type: story
title: "The client reloads skills and adds a working root"
status: ready-for-agent
blocked_by: [02]
covers: [R49]
areas: [control/reload-skills]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 64: The client reloads skills and adds a working root

## Outcome

The client reloads the skills (`reload_skills`) and adds a working root (`register_repo_root`) over the control protocol. Demo path: add a skill to the workspace during a stream-json run, write `reload_skills`, then `register_repo_root` with a subfolder of the workspace, and read both replies.

## Why

Nothing records the two requests, and Ryuzi answers neither. What they do exists: the shell reloads skills and adds a folder with `/add-dir`. The other three requests of the row wait for commands that other specs build, so they are ticket 40. Spec: f11-peer-and-control-protocols R49.

## Interfaces

Consumes (exists at this ticket's base):
- The reader of `control_request` lines (subtype, `request_id`, payload) and the single writer of `control_response` (`success` or `error`) that carries the request's `request_id` (from 02)
- The reload of skills and the added folders of the shell, with their rules for a path (existing, F10, f09/R42 and f09/R43).
- The instruction files that Ryuzi reads from `AGENTS.md` (existing, ADR 0026).
Produces (exact, because 40 builds on it):
- `the reload of a stream-json run`: the one step that changes the skills and folders of a running print Session between two requests, and that says in the reply what it loaded.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as the fixture tests/fixtures/protocols/stream-json-control-reload-skills.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`: a stream-json client on piped stdin and stdout, the scripted mock Provider on loopback, no sign-in and nothing read from the user's home. The cases are `reload_skills` with a skill that is added, changed and removed after the start; and `register_repo_root` (`directory`, `reload_claude_md`, `reload_skills`) with a strict subfolder of the working folder, with a subfolder of an `--add-dir` folder, with the same folder twice, with a folder outside both, with a file, and with a relative path. Each is followed by a user record. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `reload_skills`, then the reply equals the recording, and the next request offers the added skill, the changed text and not the removed one. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `register_repo_root` with a strict subfolder of the working folder or of an added folder, then it is a working root from the next request on, and the reply carries its resolved absolute path. The same folder again, a folder outside, a file and a path that is not taken get the recorded errors and change nothing. Verify: a test at AS1 compares the fixture and edits a file in the added root.
- [ ] AC4 Given `reload_claude_md` or `reload_skills` in that request, then the instruction files and the skills of the new root are in the next request. The key keeps its name (ADR 0037), and the files are Ryuzi's (ADR 0026). Given `reload_plugins` `true`, then the folder is added, and until ticket 40 is done the reply reports no reloaded plugin. Verify: a test at AS1 for each key.
- [ ] AC5 Given either request while a Turn runs, then it takes effect as recorded and never in the middle of a request to the Provider. Verify: a test at AS1 with a held reply.
- [ ] AC6 The ledger row of R49 cites the new fixture and tests, and its gap names only the requests of ticket 40. `make docs-index` was run and its `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the request bodies.

## Edge cases to pin

- A folder that the workspace's rules deny stays denied after it is added.
- A root in an untrusted folder brings no hook and no tool server (ADR 0052).

## Scope

Owns: control/reload-skills.
Touches shared: none.
Out of scope: `reload_plugins`, `reload_output_styles` and `set_cwd` (40), the hook event DirectoryAdded (f10-extensions-and-hooks/12), and workspace trust (F09).

## Open questions

None.
