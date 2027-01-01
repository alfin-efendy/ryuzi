---
id: f10-extensions-and-hooks/52
type: story
title: "A hook's input names the Model, a prompt's images and the work still running"
status: ready-for-agent
blocked_by: []
covers: [R77, R8, R11]
areas: [hooks/input]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 52: A hook's input names the Model, a prompt's images and the work still running

## Outcome

A hook learns from its input which Model and context window the Turn has, which images and documents came with a prompt, and at a Stop what still runs or will wake the Session. Demo path: run a turn with a Stop hook while a sub-agent works in the background and read the hook log.

## Why

- The changelog says for 2.1.345: "Added `model` and `context_window.context_window_size` to what tool, permission and Stop hooks receive", and for 2.1.348: "Added `attachments` to the input of `UserPromptSubmit` hooks". Ryuzi writes neither.
- A Stop hook's `background_tasks` lists running shells only and `session_crons` is always empty, although sub-agents, monitors, workflows and scheduled wake-ups exist by now. ADR 0068 wrote the two members before they did.

Spec: f10-extensions-and-hooks R77, R8, R11. The member names come from the types that 2.1.358 ships:

- `model` is the ID of the Model in use, in a sub-agent that sub-agent's. `context_window` holds `context_window_size` in tokens.
- `attachments` is a list of `type` (`image` or `document`), `media_type` and, for an image that could be saved, `file_path`.
- A background task has `id`, `type`, `status`, `description` and, by its kind, `command`, `agent_type`, `server`, `tool` or the workflow's name.
- A cron has `id`, `schedule`, `recurring` and `prompt`.

## Interfaces

Consumes (exists at this ticket's base):
- The input of the hooks of PreToolUse, PostToolUse, PostToolUseFailure, SessionStart, UserPromptSubmit and Stop (existing).
- The running background shells, sub-agents, monitors and workflows, the Cron tools and ScheduleWakeup (existing, F12).
- The context window that Ryuzi knows for a Model (existing).
Produces:
- Nothing that another ticket builds on. 09 and 10 give SubagentStop and PermissionRequest the same two members through the same code.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when hooks log their input, then these cases are recorded: SessionStart, PreToolUse, PostToolUse, PostToolUseFailure and Stop of a print run, and PreToolUse inside a sub-agent of another Model; a prompt with a pasted image and with an image and a document named by `@` in the shell, and a stream-json prompt with an image block; and Stop while a shell, a sub-agent, a monitor and a workflow run and while a cron and a one-time wake-up are scheduled. The hooks start a shell, so the runs are made outside the harness's sandbox, as that file says. Verify: the new fixtures tests/fixtures/extensions/hook-input-members-print.json and tests/fixtures/extensions/hook-input-members-120x40.json exist and name the reference build, and `make docs-check` accepts them.
- [ ] AC2 Given each event of the first group, then its input has `model` and `context_window` in the recorded place and order, and SessionStart has `model` alone. Given a hook inside a sub-agent, then both name the sub-agent's Model. Verify: a test at AS1 for each event compares the fixture.
- [ ] AC3 Given a Model whose window nobody reports, then `context_window` is left out and nothing else changes. Verify: a test at AS1 with a Model that no catalog knows.
- [ ] AC4 Given a prompt with images or documents, then `attachments` lists them as recorded, an image with the path of a saved copy in Ryuzi's profile and a document without a path. Given none, then the member is absent, and a file that the prompt only names is not listed. Verify: a test at AS2 and one at AS1 compare the fixtures, and read the saved copy's bytes.
- [ ] AC5 Given a Stop while work runs, then `background_tasks` lists every kind of the fixture with its members, and a text over 1000 characters is cut with the recorded mark. Verify: a test at AS1 for each kind compares the fixture.
- [ ] AC6 Given a cron and a wake-up that are scheduled, then `session_crons` lists both, with `recurring` true and false, and it is an empty list when none is. Verify: a test at AS1 compares the fixture.
- [ ] AC7 ADR 0068 has an amendment for the two lists. Verify: read the ADR, and `make docs-check` passes.
- [ ] AC8 The ledger row of R77 has the state that its proof allows: `agent_id` and `agent_type` come with 09. The rows of R8 and R11 lose `attachments` and the two lists from their gaps. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs observed through the hook's stdin. AS2 on conhost for the pasted image.

## Edge cases to pin

- The saved copy of an image is kept or deleted as recorded, and its path is never in a request.
- A Stop hook of a print run sees a background sub-agent that the same Turn started.

## Scope

Owns: hooks/input.
Touches shared: the input that the hook adapter writes for every event.
Out of scope: `agent_id` and `agent_type` (09), and the stdin members of `resume` that 08 leaves out.

## Hints (may be stale)

`stop_input` in `crates/ryuzi-engine/src/adapters/output/hooks.rs` writes the two lists. It gets the running shells from `Hook::Stop`.

## Open questions

None.
