---
id: f12-background-and-delegated-work/125
type: story
title: "A Session in a worktree keeps its writes out of the shared checkout"
status: ready-for-agent
blocked_by: []
covers: [R58]
areas: [worktree/fence]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 125: A Session in a worktree keeps its writes out of the shared checkout

## Outcome

A Session that works in a worktree is refused a write to the checkout it shares with others, while ordinary shell commands run as usual. Demo path: run `ryuzi -w try`, ask for a change of a file by its path in the main checkout, and read the refusal.

## Why

Measured on 2.1.337 on 2026-12-26: while a foreground Session works in a worktree that it entered, resumed or got from `-w`, the reference refuses its Write to the shared checkout with "This session is isolated in the worktree …". Ryuzi only asks, and refuses a background Session alone (`closed_to_write` in `crates/ryuzi-engine/src/application/tools/worktree.rs`). Spec: f12-background-and-delegated-work R58.

2.1.345 names the fault that such a fence had: "Fixed worktree sessions and subagents refusing ordinary Bash commands, such as loops and `source`". The reference also refuses a command whose working directory is the shared checkout (chunk-apeq4vjx.js, `nIa`).

Recorded and not built beside it: a status line command runs in the folder of the worktree and is told of it (`tests/fixtures/background/worktree-shell-120x40.json`, status-line).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` in a worktree from `-w`, from EnterWorktree, entered with `path` and resumed, when Edit, Write, NotebookEdit and Bash target the shared checkout, another worktree, a folder outside the repository and the worktree itself, and when Bash runs a `for` loop, `source <file>`, `cd` into the worktree and a redirect inside it, then the results are recorded, in the default mode and with bypass. Verify: the new fixture tests/fixtures/background/worktree-fence-358-print.json exists and names 2.1.358. Cases that need a shell are marked as the header asks.
- [ ] AC2 Given a foreground Session in a worktree, in both Clients, then a file tool's write to the shared checkout or to another worktree of the repository is refused with the recorded first sentence and Ryuzi's words after it, in every permission mode as recorded. A write outside the repository is judged as today. Verify: a test per tool and way of entering.
- [ ] AC3 Given a loop, `source`, a pipe or a command with a redirect inside the worktree, then it is not refused by the fence. Verify: a test per command of the fixture.
- [ ] AC4 Given a command whose working directory is the shared checkout, then it does what the recording shows, and a command that only reads there runs. Verify: a test compares the fixture.
- [ ] AC5 Given ExitWorktree, or `worktree.bgIsolation` `none` in a background Session, then the fence follows the recording: gone after the exit, and kept between the worktree and its repository. Verify: a test per case.
- [ ] AC6 Given a status line command in a Session that entered a worktree, then it runs in the worktree's folder and its input names that folder. Verify: a test compares status-line.
- [ ] AC7 The ledger row of R58 names the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS4 of the root spec: the executable in a temporary git repository, seen through the worktree list, the branches, the files and the requests.

## Edge cases to pin

- A path through a link or in another letter case.
- The Session's own memory and plan files lie outside the repository and stay writable.
- A submodule in the worktree.

## Scope

Owns: worktree/fence.
Touches shared: `crates/ryuzi-engine/src/domain/isolation.rs` and the permission check of the file tools.
Out of scope: a repository without commits (126); the sandbox, which is deferred (product-parity/D52); a sub-agent with a worktree of its own, which is fenced already.

## Open questions

None.
