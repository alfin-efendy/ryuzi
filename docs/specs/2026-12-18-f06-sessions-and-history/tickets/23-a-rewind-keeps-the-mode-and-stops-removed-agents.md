---
id: f06-sessions-and-history/23
type: story
title: "A rewind keeps the mode, stops removed work and names a missing backup"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [sessions/rewind-restore]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: A rewind keeps the mode, stops removed work and names a missing backup

## Outcome

After `/rewind` the Session is in the right permission mode, the agents and the background commands that the removed messages had started are stopped, every file that can go back goes back, and a file without a usable backup is named. Demo path: send a prompt in `acceptEdits`, leave, reopen the Session in `default`, rewind to that prompt and read `default` in the footer.

## Why

The reference changed `/rewind` after 2.1.337, and Ryuzi was built from recordings of 2.1.337. Spec: f06-sessions-and-history R22.

- **The mode.** In 2.1.337 a rewind sets the permission mode that the chosen prompt was sent in (chunk-7efwbsvy.js, `toolPermissionContext`). Since 2.1.354 it keeps the current mode when the prompt is from before a resume or `/branch`, and a plan mode prompt still turns plan mode on. Ryuzi changes no mode at a rewind.
- **Agents.** Until 2.1.347 a rewind left agents running that the removed messages had started. Ryuzi's restore stops none (`apps/cli/src/adapters/input/tui/conversation/key_handling.rs`).
- **Background commands.** 2.1.341, on Windows: "Fixed commands that Claude runs continuing after you quit the app, and background commands after you rewind". Ryuzi's restore stops no command either. The first half cannot happen: Ryuzi's commands end with it.
- **A missing backup.** Since 2.1.347 the reference says when a file has no usable backup. Ryuzi restores nothing and gives only a count: `No files were restored: 1 file failed (backup missing, or the file could not be updated)`.
- **A prompt that was taken back.** Until 2.1.353 a rewind in a resumed Session skipped files that such a prompt had changed. Ryuzi skips them too, because its rule follows a recording of 2.1.337 (`tests/fixtures/sessions/rewind-reopen-120x40.json`, `compare` in `crates/ryuzi-engine/src/domain/rewind.rs`).
- **Two summaries.** Until 2.1.346 `Summarize from here` lost part of the conversation when the chosen message comes before an earlier summary. No test of Ryuzi covers that order.

## Interfaces

Consumes (exists at this ticket's base):
- The rewind panel, its restore of the conversation and the files, and its two summaries (existing).
- The file backups of a Session and the checkpoint of each prompt, whose record holds the prompt's mode (existing).
- Stopping a background agent or a background command, as the agent keys and the background list do (existing, F12).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358 and the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the cases below run, then they are recorded as tests/fixtures/sessions/rewind-mode-agents-backup-120x40.json with the screen, the footer's mode, the files and the requests of each. The cases are (a) a Session with one prompt in `default`, one in `acceptEdits` and one in `plan`, rewound to each from another mode; (b) the same three after `--continue` and after `/branch`; (c) a prompt whose reply starts a background agent that waits for a held reply, and one whose reply starts a background command that writes a line each second, both rewound while the work runs, each beside one that an earlier prompt started; (d) two edited files, the backup of one deleted from the profile, rewound with `Restore code`; (e) a prompt that edits a file and is taken back, then an exit, a `--continue` and a `Restore code` to the prompt before it, and the same restore in a compacted Session that `/resume` opens in a running shell; (f) three prompts A, B and C, `Summarize from here` on C and then on B, and one more prompt. Verify: manual: the fixture exists, names the build, and `make docs-check` accepts it.
- [ ] AC2 Given the cases (a) and (b), when the prompt is restored, then the footer and the mode of the next prompt equal the recording: a prompt from before the resume or the branch keeps the current mode, and a prompt sent in plan mode turns plan mode on. Verify: a test at the shell seam compares both for each case.
- [ ] AC3 Given case (c), when the conversation is restored to a prompt before the agent's start, then the agent is stopped, its held reply changes nothing, and its rows are gone as recorded. The background command ends with every program it had started, its file grows no more, and the Model is told of it only as recorded. An agent and a command that a kept message started go on. Verify: a test at the shell seam with two agents and two commands, one of each on each side of the prompt.
- [ ] AC4 Given case (d), when the files are restored, then the screen names the file that has no usable backup as recorded, and the other file is restored or left as the recording shows. Verify: a test at the shell seam compares the rows and both files' bytes.
- [ ] AC5 Given case (e), when the files are restored, then the file that the taken-back prompt changed holds its content from before that prompt, and every file of the compacted Session holds its content from before the chosen prompt (2.1.353 repaired both). Verify: a test at the shell seam compares the files' bytes with the recording.
- [ ] AC6 Given case (f), when the second summary is taken, then its request holds B's messages and the first summary's text, and the next request holds A's messages whole and the new summary. Verify: a test at the shell seam reads both requests.
- [ ] AC7 Given the new tests, when the ledger is updated, then the gap of R22 in `ledger.md` no longer names these six points and its proof names the tests. What ticket 12 closes stays there until 12 is done. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid, the files and the Session journal out, against the mock Provider.

## Edge cases to pin

- A prompt that was sent in `bypassPermissions` does not turn that mode on unless the launch allows it (ADR 0025).
- After `/resume` of a Session without file backups, `Restore code` is not offered, and no file of the Session that was left is touched. Ryuzi keeps the backups of each Session apart, so this is a guard (2.1.353).
- A Session resumed right after a compaction writes a new backup beside the earlier ones and over none of them. This is a guard too (2.1.348).
- A rewind to the prompt before a compaction or a clear: work that started before the kept prompt goes on.
- An edit that was refused makes no backup, so a later rewind leaves the user's own change to that file alone. This is a guard (2.1.345).

## Scope

Owns: sessions/rewind-restore.
Touches shared: the rewind panel (12) and the agents and background commands of F12.
Out of scope: the choices and digits of the confirmation (12), `--rewind-files` (13), whether backups are taken (f08-actions-and-tools/18), and the keys (F02).

## Hints (may be stale)

The mode is set where `Decision::Restore` restores the conversation. The journal's `rewind` already gives the mode of the branch it goes back to, for the mode key. The mode is a permission, so the risk is high: a wrong one can let an Action run unasked.

## Open questions

None.
