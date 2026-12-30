---
id: f07-context-and-memory/37
type: story
title: "A reopened Session starts at its last compaction as recorded"
status: ready-for-agent
blocked_by: [35]
covers: [R35]
areas: [compaction/resume-screen]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 37: A reopened Session starts at its last compaction as recorded

## Outcome

A Session that was compacted and then reopened shows the conversation as the reference does, which by its source starts at the last compaction. Demo path: finish two Turns, run `/compact`, exit, run `ryuzi --continue` and compare the top of the screen with the recording.

## Why

Ryuzi replays every record, so all earlier Turns come back with no sign that they are no longer sent. The reference's source loads a conversation from its last compaction, in either renderer, but no fixture holds the screen of a reopened compacted Session. Spec: [f07-context-and-memory R35](../spec.md#requirements).

## Interfaces

Consumes (exists at this ticket's base):
- The journal's compaction record, its summary and its kept messages (existing).
- The banner entry and the replacement of the compacted entries (from 35).
Produces:
- The transcript of a reopened Session from its last compaction.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run under the measuring rules of `AGENTS.md` and `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, at 120x40, in fullscreen, in the classic renderer and with `--ax-screen-reader`, when a Session with two Turns, `/compact` and a third Turn is reopened with `--continue` and with `--resume <id>`, then the whole screen and the scrollback are recorded, with the list that `/rewind` then offers. Further cases record a Session compacted automatically, one compacted twice, and one that ended right after `/compact`. Verify: the new fixture tests/fixtures/context/compact-resume-120x40.json exists, names the renderer of each case, and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi reopens the same Sessions, then the rows match in each renderer: the banner, the saved-file line, the kept reply, the `/compact` echo and the later Turns. Verify: a new AS2 test in `apps/cli/tests/terminal_compaction.rs` compares each case.
- [ ] AC3 Given a reopened compacted Session, when `/rewind` opens, then it offers the recorded prompts, and restoring one gives its Turns and its messages. Verify: the test of AC2 compares the list and restores the oldest point offered.
- [ ] AC4 Given a reopened compacted Session, when a prompt is sent, then the request is the one sent today: the summary, the kept reply and the later messages. Verify: `compact_changes_future_requests_and_survives_a_restart` and `compact_after_read_restores_the_attachment_on_resume` pass with their request assertions unchanged.
- [ ] AC5 Given a Session that was never compacted, or whose summary was not saved, when it is reopened, then every Turn is shown. Verify: the tests of `apps/cli/tests/terminal_sessions.rs` for such Sessions pass unchanged.
- [ ] AC6 The ledger row of R35 cites the new tests and fixture and names ticket 38 if that is still open; otherwise its state is `delivered`. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec at 120x40: a first launch writes the journal against the loopback Provider, a second one reopens it.

- Changed: `apps/cli/tests/terminal_compaction.rs` and, where it reopens a compacted Session, `apps/cli/tests/terminal_sessions.rs`.
- Must stay green: `terminal_screen_reader`, `terminal_shell`, and `rewind_compact_restores_the_original_messages`, `rewind_summary_after_full_compaction` and `rewind_summary_command_after_restore` in `apps/cli/src/adapters/input/tui/tests/panel.rs`.

## Edge cases to pin

- The recording wins over this ticket and over the source.
- A rewind summary also writes a compaction record. Its screens are recorded in `rewind-summarize-120x40.json` and `rewind-summarize-digits-120x40.json`, and Ryuzi's match with them must not change.
- With two compactions, the first one's banner and summary are not shown unless the recording shows them.
- The resume picker's preview and a sub-agent's transcript are built by the same function. Leave them as they are unless AC1 records them.

## Scope

Owns: compaction/resume-screen.
Touches shared: the replay of the journal into the shell's transcript, the `/rewind` points of a reopened Session.
Out of scope: what a reopened Session sends, compaction before the next message of an old Session (26), the live screen (35, 36), and Ctrl+O (38).

## Hints (may be stale)

- The function that changes most is `transcript` in `apps/cli/src/adapters/input/tui/conversation.rs`. It walks all records and turns `Message::Summary` into `Entry::Summary`. The reopening path, `preview` and the `/rewind` rebuild in `conversation/key_handling.rs` use it, and the rebuild needs the full list.
- The same function records each `/rewind` point's place in the transcript, so a point before the compaction needs a place although its rows are gone.
- In the reference (source only, chunk-7r965gvd.js and chunk-d6s07s7y.js), fullscreen draws the boundary only when it is the first message, which it is after a resume.

## Open questions

None.
