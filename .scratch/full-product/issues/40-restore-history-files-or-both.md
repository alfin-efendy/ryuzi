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
- 2026-12-14, steps 1 to 4 of the delivery list above are built: the backups and their records, the panel, the confirmation, and `Restore conversation`. This entry records the first four steps. The later `6cda211` implementation and the comparison below cover steps 5 to 9.
  - What a user gets. An interactive Session keeps the content a file had before its first Edit or Write and, at each later prompt, a new version of every tracked file that changed; the journal gets the `file-history-snapshot` and `file-history-delta` records of `rewind-backups-120x40.json`. Print mode keeps neither. `/rewind`, `/undo`, `/checkpoint` and Esc twice on an empty composer open the panel of `rewind-picker-open-cancel-120x40.json`; Enter on a prompt opens the confirmation of `rewind-confirmation-120x40.json`; `Restore conversation` does what `rewind-conversation-120x40.json` shows: the history and the transcript are cut at the prompt, its text is in the composer, nothing is written, and the next prompt is recorded as a child of the record before the cut, followed by the `last-prompt` record.
  - Found while building: a reopened Session read every record of the journal in the file's order, so after a restore the removed turns were shown and sent again. The reader now follows the parents back from the last record; a record whose parent is no earlier record of the file follows the one before it, so a journal without parents or with a damaged line reads as before. This is the part of step 8 that concerns the history; the panel after a reopen is still step 8.
  - Decisions made while building, none of them measured on the comparator:
    - The backups lie in `file-history/{session}` of the data directory whose `projects/{project}/` holds the journal. A journal anywhere else keeps none.
    - A tracked file that cannot be read or copied when a prompt is sent keeps its last version, and the prompt is sent. A prompt is not refused for a backup.
    - A prompt withdrawn with Esc before any reply is not an entry of the panel.
    - A version number moves past a backup file of the same name that an earlier launch left.
    - Every file a tool reports as changed is tracked, a notebook changed through NotebookEdit among them. The measurement used Edit and Write only.
  - Left as it is until the later steps:
    - `Restore code and conversation`, `Restore code`, `Summarize from here` and `Summarize up to here` are drawn, so that the screens match, and Enter on them leaves the confirmation open (steps 5 to 7; the summarize options are not measured).
    - The prompts of an earlier launch are not offered (step 8), and neither are the prompts from before a `/compact` (step 9): going back to them needs their messages from the journal, which a restore does not fetch yet.
    - The prompt that a finished background command sends is an entry like any other. The comparator was not measured for it.
  - Differences from the fixtures that follow from settled ones: the transcript above the panel is four rows shorter where the comparator shows its auto-mode rows (ADR 0025, ADR 0041); the command menu lists Ryuzi's commands, so the `/rewind` row is cut where the comparator's wider list shows it whole (ADR 0003); the journal holds fewer records between two prompts, since Ryuzi writes none for a request, its cost or the exit. The Esc double-press uses the time limit the composer already had; the comparator's limit is not measured.
  - Checks, on the branch before integration: the unit tests of the binary (955 passed), the print-mode session tests (20), the pseudo-console session tests with the ignored ones (9), the print-mode edit tests (5), formatting and the lints. New tests: the records and files of the five prompts of `rewind-backups-120x40.json`, the panel and confirmation rows against their fixtures, the restore and the parent of the next prompt in process and through a pseudo-console, a reopen after a restore, a withdrawn prompt, a prompt after a summary, a file that cannot be read, and a print-mode edit that keeps no backup. One existing test was changed: the fork test compared the child's first lines with the parent's lines, and the parent's snapshot records, which have no ID, are not copied into a fork; it now compares the records that have an ID. What the comparator does with the backups of a forked Session is not measured.
- 2026-12-14, steps 5 to 9 of the delivery list are built on the integration line, on top of the notebook work. Both Delivery boxes stay open: no Ryuzi build has been compared with the comparator at the seams. That comparison needs runs of the comparator and is put off, at the owner's request to spend less on measuring agents; what stands in for it are tests against the fixtures.
  - Step 5, `Restore code`: every tracked file that differs goes back whole to its version at the chosen prompt, and a tracked file created since is deleted (`rewind-files-120x40.json`, both cases). Conversation, transcript and journal stay; the next request carries the comparator's note for each rewritten file, with the restored lines and their numbers.
  - Step 6, `Restore code and conversation`: both from the one option (`rewind-both-120x40.json`); the next prompt's snapshot gives the restored file a new version and the deleted file an entry without a backup.
  - Step 7, failures (cases `readonly`, `nobackup`, `nobackupboth`, `missing` of `rewind-edges-120x40.json`): every replacement is checked before any file is touched, so one file that cannot be written or one missing backup changes nothing, and the two failure rows stay until Esc. A tracked file the user deleted is written back. With `Restore code and conversation` and a failing file restore the conversation has gone back, as the comparator does (`identity.undecided.partialBoth`, decided by the owner's ruling that open behaviour follows the comparator).
  - Step 8, reopen (`rewind-reopen-120x40.json`): the prompts of the surviving chain are offered after `--resume` and `--continue`, never the removed ones; the parents, the snapshots and the tracked files are rebuilt from the journal's records.
  - Step 9 (cases `clear`, `clearrestore`, `compact`): after `/clear` the first row reopens the earlier Session on Enter and `/clear` is an entry of the new one; after a compaction the earlier prompts stay entries and a restore to one takes the original messages from the journal.
  - Found in review and corrected before the commit: the note after `Restore code` had an ending the comparator does not send (the text is now the one in evidence `a4d7a0cc-f171-4f55-be19-1830034a45c2`, cases `files` and `filesbash`); the redrawn change of a reopened transcript ignored an Edit's `replace_all` and a relative path; and one state left the confirmation open after the files had been restored.
  - Decisions made while building, none measured on the comparator:
    - The note lists the restored lines that lie in the changed runs with their context, runs parted by a line `...`. Both measured notes list a whole short file; more than one run, a run that does not cover the file, and the width of the context are not measured.
    - A tracked file whose folder is gone counts as one that cannot be written, so the restore changes nothing.
    - After a reopen, a file whose first backup record lies on a removed branch has no known content for the prompts before it: a restore to such a prompt leaves that file alone.
    - When the files were restored and the journal cannot give the conversation, the panel says so until Esc and the next request carries the notes for the rewritten files. When only the conversation was asked for, the confirmation stays open and nothing changes.
    - Ryuzi's journal marks the record of a `/clear` that starts a Session and the summary record of a compaction with `checkpoint`, which is how a reopened Session finds them as entries. The comparator's journal has no such member.
    - A notebook changed through NotebookEdit is backed up and restored like any file; its change is not redrawn in a reopened transcript.
  - Checks so far: the worker's runs in its sandbox (the restore tests of the binary, 31; the print-mode session tests; the pseudo-console restore, reopen, clear, export and fork tests; the two notebook pseudo-console tests; formatting and the lints), where only the tests that open sockets failed.
  - Still open: `Summarize from here` and `Summarize up to here` are drawn and do nothing (not measured); everything the characterization lists as not measured; a second failure during the roll-back of a failed restore; a restore while another program changes the same files.
- 2026-12-14, The terminal test `rewind_both_restores_the_files_and_branches` for `fixtures/sessions/rewind-both-120x40.json` compared the screen before the selection mark moved to its row once. It passed alone three times and in a rerun of the terminal Session test file on the same revision. The check needs to wait for the selection to settle. Whether a key can be lost there remains open.
