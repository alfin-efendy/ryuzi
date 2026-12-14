# P26: Restore history, files or both

ID: P26

Status: ready-for-agent

Milestone: M4

Families: F06, F08

Seams: S4

Requires gates: D0, M2, M3

Predecessors: P22

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P22: Preview and apply a file change](36-preview-and-apply-a-file-change.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Preview affected scope, restore each supported combination in a disposable workspace, then reopen. A cancel changes neither files nor history.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C06](06-characterize-session-lifecycle.md), [C08](08-characterize-action-authorization.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M3, [P22](36-preview-and-apply-a-file-change.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-14, characterization of the comparator for this ticket, on `fix/p26-rewind`, cut from `main` at `e3ca9dc`. It records what the comparator (2.1.337, the pinned binary) does; nothing of Ryuzi was built or run, and the Delivery items above stay open. Method, the eight entries and their evidence IDs are in the comment of the same date on [C06](06-characterize-session-lifecycle.md). The fixtures are in `fixtures/sessions/`: every case ran twice in fresh profiles at 120x40 against the loopback mock, and the two runs agreed after normalization.
  - Delivery list for the implementer, in build order. Each step names the fixture that is its contract.
    1. Backups and their records, which every later step reads: `rewind-backups-120x40.json`. A file is tracked from the first Edit or Write that touches it; the content from before that call is kept as version 1, and nothing is kept for a file that did not exist. Each later prompt keeps a new version of every tracked file that changed since its last one. The session file gets one snapshot record per prompt, listing each tracked file's current version, and one delta record per file first tracked. Print mode keeps no backup and writes no such record. Where Ryuzi keeps the backups and what its journal records are called is open (`identity.undecided` there, and `identity.undecided.fileHistory` of the P22 clearance).
    2. The panel: `rewind-picker-open-cancel-120x40.json`, and case `oneprompt` of `rewind-edges-120x40.json`. `/rewind` with the aliases `/undo` and `/checkpoint`, and Esc twice on an empty composer. One two-row entry per prompt, oldest first, with the summary of its turn's file changes, then `(current)` with the focus. Movement without wrapping. Esc, and Enter on `(current)`, close it and change nothing. A session without a prompt shows `Nothing to rewind to yet.`.
    3. The confirmation: `rewind-confirmation-120x40.json`. The quoted prompt with its age, two preview lines for the focused option, four options when no tracked file would change and six with a warning row when one would. The option list wraps, a digit chooses, Esc and `Never mind` return to the list with the focus kept.
    4. Restore the conversation: `rewind-conversation-120x40.json`. Cut the history at the chosen prompt, redraw the transcript from the top, put the prompt's text into the composer. Touch no file and write nothing; the next prompt is stored as a child of the record before the cut, so the removed turns stay in the file unread.
    5. Restore the files: `rewind-files-120x40.json`. Put every tracked file back whole to its version at the chosen prompt and delete tracked files created since; leave untracked files alone; leave conversation, screen and session file as they are. The next request tells the model that a restored file changed on disk.
    6. Restore both: `rewind-both-120x40.json`. Steps 4 and 5 from one option; the next prompt's snapshot gives the restored file a new version and the deleted file an entry without a backup.
    7. Failure of a file restore: cases `readonly`, `nobackup`, `nobackupboth` and `missing` of `rewind-edges-120x40.json`. A file that cannot be written or a backup that is missing changes no file at all and shows the two failure rows until Esc. A tracked file the user deleted is not a failure: it is written back. With `Restore code and conversation` the comparator has gone back in the conversation although the files failed; whether Ryuzi follows that is a decision to take before step 6 is called done (`identity.undecided.partialBoth`).
    8. Reopen: `rewind-reopen-120x40.json`. `--resume {id}` and `--continue` show and send the history the restore left, and the panel offers only the surviving prompts. The summaries of prompts from before the reopen are less exact there than in the first launch.
    9. `/clear` and compaction: cases `clear`, `clearrestore` and `compact` of `rewind-edges-120x40.json`. After `/clear` the panel has a first row that reopens the earlier session, and `/clear` is an entry of the new one. After a compaction the earlier prompts are still entries, and a conversation restore to one sends the original messages again, not the summary.
  - Not measured, so not covered by any fixture: what Enter on `Summarize from here` or `Summarize up to here` does; a list longer than the panel and long or multi-line prompts; the panel while a turn runs; styles with colors on (every run had `NO_COLOR=1`); the Esc double-press time limit; files outside the workspace, in subfolders, binary or large; a restore that fails for some files and succeeds for others; a file restore after a reopen, across `/clear` or to before a compaction; the limit on kept snapshots; file checkpointing switched off; and Windows Terminal itself (the host was the inbox pseudo console). Strings the fixtures quote under `staticReading` were read in the comparator's bundle and were not seen on a screen.
  - The seam and negative-path comparison this ticket asks for needs a Ryuzi build and is not part of this comment.
