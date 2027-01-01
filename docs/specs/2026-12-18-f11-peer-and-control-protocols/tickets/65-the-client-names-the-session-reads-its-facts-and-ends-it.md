---
id: f11-peer-and-control-protocols/65
type: story
title: "The client names the Session, reads its facts and ends it"
status: ready-for-agent
blocked_by: [02]
covers: [R50]
areas: [control/session-facts]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 65: The client names the Session, reads its facts and ends it

## Outcome

The client renames the Session (`rename_session`) or asks for a title (`generate_session_title`), seeds the read state (`seed_read_state`), asks for file suggestions (`file_suggestions`), context use (`get_context_usage`), cost (`get_session_cost`) and usage (`get_usage`), and ends the Session (`end_session`). Demo path: write a `rename_session` request and a `get_context_usage` request and read the replies.

## Why

Nothing records the Session requests, and Ryuzi answers none. What these eight do exists in Ryuzi. The queue is ticket 66. The other two requests of the row wait for work of other specs, so they are ticket 41. Spec: f11-peer-and-control-protocols R50.

## Interfaces

Consumes (exists at this ticket's base):
- The reader of `control_request` lines (subtype, `request_id`, payload) and the single writer of `control_response` (`success` or `error`) that carries the request's `request_id` (from 02)
- The Session's rename and its title request (F06), the context use (F07), the cost and the usage of an account (F04), the file suggestions of the @ list (F03), and the file read state that Edit and Write check (F08) (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the eight requests is recorded as the fixture tests/fixtures/protocols/stream-json-control-session-facts.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`: a stream-json client on piped stdin and stdout, the scripted mock Provider on loopback (`tools/mock-provider/README.md`), no sign-in and nothing read from the user's home. The cases are `rename_session` (`title`, `source`), and the same with the `session_id` of another Session; `generate_session_title` (`description`); `seed_read_state` (`path`, `mtime`) followed by an `Edit` of that file, with the right time and with a wrong one; `file_suggestions` (`query`); `get_context_usage` (`detail`) before and after a Turn; `get_session_cost`; `get_usage` (`skip_behaviors`, `detached`); and `end_session` (`reason`), idle and while a Turn is held. The harness has no sign-in, so `get_usage` is recorded for an API key and the subscription's rate limits are not recorded. The harness has no system ripgrep on its PATH, so the fixture says how `file_suggestions` listed its files. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each request, then exactly one `control_response` follows, it carries the request's `request_id`, and its members and values equal the recording. A value that names the product or its vendor is Ryuzi's (ADR 0003, ADR 0037), and a value that Ryuzi cannot derive is the type's zero value (ADR 0020, ADR 0037). Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `rename_session`, then the Session has the name in `--resume` and in its journal, and the record `system/session_title_changed` stands where the recording has it. Given the ID of another Session, then that one is renamed or the reply is the recorded error. Verify: a test at AS1 reopens the Session by its name.
- [ ] AC4 Given `generate_session_title`, then the title comes from one request to the Active Model's Provider and its configured helper Model (ADR 0007, ADR 0036), and the Session keeps its name unless the recording shows otherwise. Verify: a test at AS1 reads the mock Provider's log.
- [ ] AC5 Given `seed_read_state` with the file's time, then an Edit of that file runs without a Read before it. With another time it is refused as a file that changed. A path outside the workspace's read rules is refused as recorded. Verify: a test at AS1 for each.
- [ ] AC6 Given `file_suggestions`, then the names are those of the @ list for the same text, and no file outside the working folders is named. Verify: a test at AS1 compares the two.
- [ ] AC7 Given `end_session`, then the Session ends as recorded: the Turn that runs is aborted, the process ends as the recording shows, its child processes are gone, and no record follows the reply that the recording does not show. Verify: a test at AS1 compares the fixture and looks for processes that are left.
- [ ] AC8 The ledger row of R50 cites the new fixture and tests, and its gap names only the requests of tickets 41 and 66. `make docs-index` was run and its `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records, request bodies and files around it.

## Edge cases to pin

- A run with `--no-session-persistence`: `rename_session` answers as recorded, and no file is written.
- `get_context_usage`, `get_session_cost` and `get_usage` send no request to the Provider that the recording does not have.
- `fileSuggestion` of an untrusted folder's settings does not run (f03-command-and-mention-discovery/13).

## Scope

Owns: control/session-facts.
Touches shared: none.
Out of scope: `rewind_files` and `side_question` (41), `update_queued_message`, `cancel_async_message` and the queue in the reply to `interrupt` (66), and the effect of each request, which stays with F03 (suggestions), F04 (cost and usage), F06 (rename, title), F07 (context use) and F08 (read state).

## Open questions

None.
