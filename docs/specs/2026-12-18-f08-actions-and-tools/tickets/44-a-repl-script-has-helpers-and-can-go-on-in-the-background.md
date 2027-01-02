---
id: f08-actions-and-tools/44
type: story
title: "A REPL script has the helpers of the reference and can go on in the background"
status: cancelled
blocked_by: [23]
covers: []
areas: [tools/repl-helpers]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 44: A REPL script has the helpers of the reference and can go on in the background

## Outcome

Cancelled on 2027-01-02: the probe of 23 showed that 2.1.358 does not turn REPL mode on in the harness (tests/fixtures/authorization/repl-mode-probe-print.json), and [ADR 0107](../../../adr/0107-turn-on-repl-mode-without-the-refusals-that-name-the-vendor.md) builds nothing in that case. 23 holds R53. The number 44 stays with this file. The rest of this file is the text before the cancellation.

A script of REPL mode runs a shell command as `` $`git status` ``, reads and edits files with `file`, `edit` and `write`, and finds tools with `searchTools`. A script that takes long goes on while the Model works. Demo path: let the mock's reply run `` ({status: $`git status`, head: file('a.txt').slice(1, 3)}) `` and read the result.

## Why

A file in the executable of 2.1.358 declares the globals of a script (`core.bash.async.d.ts`), and `chunk-ar95wx5w.js` shows how a long script goes on. A Model that knows the mode writes scripts with these names, so a script fails without them. Spec: f08-actions-and-tools R53.

| Group | Names |
|---|---|
| Shell | `$` as a template tag and as a function, with `nothrow`, `throws`, `quiet`, `timeout`, `cwd`, `env`, `text`, `lines`, `json`, `$.escape` and `$.ShellError` |
| Files | `file` with `text`, `json`, `lines`, `exists` and `slice`; `edit` in its single and its batch form; `write` |
| Output | `log`, `self`, `preview`, and a `console` that is kept in memory, with `tail`, `buffer` and `dropped` |
| Time and text | `sleep`, `setTimeout`, `setInterval` and their `clear` forms, `atob`, `btoa`, `running` |
| Tools | `searchTools`, `describeTool` and `tools` |

## Interfaces

Consumes (exists at this ticket's base):
- `the REPL tool, with a context that lives as long as its Session, a host that runs each nested call under its own decision, and the switch that turns REPL mode on` (from 23)
- The Bash, Read, Edit and Write tools, and the notice with which background work tells the Model that it has ended (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/authorization/repl-helpers-print.json: one script for each name of the table, with its failure (a command that exits 1, `edit` with no match and with two, a missing file, an empty query); a command that the rules refuse; an output over the limit of a shell result; a script that runs longer than the reference waits for, with a second script after it; and a script that logs after it has ended. Each case records the result, the nested calls with their decisions, the requests, the records and the files. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given `$` with a command, a value, an array and a raw part, then the command line that runs, the quoting of each value, and the members of what it resolves to equal the recording. Given a command that exits 1, then it throws unless `nothrow` was asked. Verify: a test at the print seam compares the fixture, with values that hold quotes, spaces, `$(...)` and line breaks.
- [ ] AC3 Given `file`, `edit` and `write`, then the files, the values and the errors equal the recording, and a batch `edit` with one anchor that does not match writes nothing. Verify: a test at the print seam compares the fixture and reads the files.
- [ ] AC4 Given any helper that reads, writes or runs something, then it makes the nested call of its tool, which is decided as in 23. A refused one fails in the script as recorded and has no effect. Verify: a test at the print seam for `$`, `edit` and `write` under a deny rule.
- [ ] AC5 Given `log`, `console`, `preview`, the timers and the text functions, then what reaches the Model equals the recording, and timers end with the script that set them. Verify: a test at the print seam compares the fixture.
- [ ] AC6 Given `searchTools` and `describeTool`, then they answer with the Session's tools, those of a connected tool server included, and with `error` as recorded. Verify: a test at the print seam with `tools/mcp-peer`.
- [ ] AC7 Given a script that outlives the reference's wait, then the call answers that the script goes on, later scripts run beside it, its output arrives where the recording shows it, and the end of the Session ends it with its commands. Verify: a test at the print seam compares the fixture, and no process is left.
- [ ] AC8 The ledger row of R53 cites the new tests, and its gap names only what 45 holds. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies, the stream records and the files left on disk.

## Edge cases to pin

- 2.1.340: a read or an edit may take up to 5 minutes before the script fails.
- A command that outlives its timeout moves to the background, and the value of `$` names its task and its file.
- The helpers of an agent's team (`core.bash.async.d.ts` has none; the source names a `team` block) are left out unless the recording shows one in the main conversation. The gap of R53 then names them.
- On a computer without Git Bash, `$` runs PowerShell (11).
- The reference's text for too many scripts at once names its Poll tool (`chunk-ar95wx5w.js`), which only a hosted Session has (f12-background-and-delegated-work R35). Ryuzi does not offer that tool, so no text of Ryuzi names it.

## Scope

Owns: tools/repl-helpers.
Touches shared: the host of 23.
Out of scope: the shell's screen (45).

## Open questions

None.
