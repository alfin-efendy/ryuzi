---
id: f11-peer-and-control-protocols/41
type: story
title: "The client drives the Session over the control protocol"
status: draft
blocked_by: [02]
covers: [R42, R50]
areas: [control/session]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 41: The client drives the Session over the control protocol

## Outcome

The client renames the Session (`rename_session`) or asks for a title (`generate_session_title`), rewinds files (`rewind_files`), seeds the read state (`seed_read_state`), asks a side question (`side_question`), asks for file suggestions (`file_suggestions`), context use (`get_context_usage`), cost (`get_session_cost`) and usage (`get_usage`), edits or drops a queued message (`update_queued_message`, `cancel_async_message`), and ends the Session (`end_session`). Demo path: write a `rename_session` request and a `get_context_usage` request and read the replies.

## Why

Nothing records the Session requests. The spec gives this row the request, its reply and its correlation and leaves the effect of each to its owner. Three groups of effects do not exist yet: `/btw` has no effect (f05-turns-and-streaming/15), queued prompts are not built (f05-turns-and-streaming/14), and `--rewind-files` is only parsed (f06-sessions-and-history/13). Spec: f11-peer-and-control-protocols R50.

## Interfaces

Consumes (exists at this ticket's base):
- The reader of `control_request` lines and the single writer of `control_response`, one reply per request and correlated by `request_id` (from 02).
- The Session's rename, its context use and the file read state that the Edit and Write tools check (existing).
- The side question of `/btw`, built by f05-turns-and-streaming/15 (not at this base).
- The queue of prompts written while a Turn runs, built by f05-turns-and-streaming/14 (not at this base).
- `interrupt` and its reply (33 builds them first; the orchestrator orders the two).
- The rewind of files to a user message, built by f06-sessions-and-history/13 (not at this base).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the twelve requests is recorded as the fixture tests/fixtures/protocols/stream-json-control-session.json, through the comparator probe harness of `stock/TASK-HEADER.md`: a scripted stream-json client on piped stdin and stdout, the scripted mock Provider on loopback (`tools/mock-provider/README.md`), no sign-in and nothing read from the user's home. The cases are `rename_session` (`title`, `source`), and the same with the `session_id` of another Session; `generate_session_title` (`description`); `rewind_files` (`user_message_id`, `dry_run`) after a `Write` call, with `dry_run` true and false, with an unknown message id; `seed_read_state` (`path`, `mtime`) followed by an `Edit` of that file; `side_question` (`question`) while a Turn is held, with the `system/control_request_progress` records around its reply; `file_suggestions` (`query`); `get_context_usage` (`detail`); `get_session_cost`; `get_usage` (`skip_behaviors`, `detached`); `update_queued_message` and `cancel_async_message` (`message_uuid`) for a user record queued behind a held Turn; `interrupt` with one and with two user records queued behind a held Turn, without and with `cancel_queued` `true`; and `end_session` (`reason`). The harness has no sign-in, so `get_usage` is recorded for an API key and the subscription's rate limits are not recorded. The harness has no system ripgrep on its PATH, so the fixture says how `file_suggestions` listed its files. The raw capture stays outside the repository; the fixture names its evidence ID and lists in `coverage` what it does not cover. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each request, then exactly one `control_response` follows, it carries the request's `request_id`, and its members and values equal the recording. A value that names the product or its vendor is Ryuzi's (ADR 0003, ADR 0037), and a value that Ryuzi cannot derive is the type's zero value (ADR 0020, ADR 0037). Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `rewind_files` with `dry_run` true, then the reply says whether the rewind can run and no file changes; with `dry_run` false the files go back to their state at that user message. Given an unknown message id, then the reply is the recorded error. Verify: a test at AS1 compares the fixture and reads the files after the run.
- [ ] AC4 Given `update_queued_message` and `cancel_async_message` for a record queued behind a held Turn, then the queued message is changed or dropped as recorded and the reply names `message_uuid` and whether it was cancelled. Verify: a test at AS1 compares the fixture.
- [ ] AC5 Given `end_session`, then the Session ends as recorded: the Turn that runs is aborted, the process ends as the recording shows, and no record follows the reply that the recording does not show. Verify: a test at AS1 compares the fixture.
- [ ] AC6 The ledger rows of R42 and R50 in `ledger.md` have the state `delivered`, name the new tests as proof and have no gap, `make docs-index` was run and its `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC7 Given `interrupt` while user records are queued, then the reply lists their uuids under `still_queued` and they run as the next Turns. With `cancel_queued` `true` the reply lists them under `cancelled`, `still_queued` is empty and none of them runs (`chunk-9p64a4yc.js`, the member's description). Verify: a test at AS1 compares the fixture.
- [ ] AC8 Given `side_question`, then the `system/control_request_progress` records with the request's `request_id` stand where the recording has them (f01/R38, D31 of its spec). Verify: a test at AS1 compares the fixture.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records, request bodies and files around it.

## Scope

Owns: control/session.
Touches shared: none.
Out of scope: the effect of each request, which stays with F05 (side question, queued prompts), F06 (rename, title, rewind), F07 (context use, file suggestions) and F04 (cost and usage).

## Open questions

- 41 cannot be built before f05-turns-and-streaming/14, f05-turns-and-streaming/15 and f06-sessions-and-history/13 are done, because AC3 and AC4 and the side question of AC2 call what those tickets build. They are tickets of other specs, so the edge is not stored. The question is the order or a split of the ticket (the eight requests whose effect exists now, and the four whose effect does not: `rewind_files`, `side_question`, `update_queued_message` and `cancel_async_message`); it is open until the owner answers.
