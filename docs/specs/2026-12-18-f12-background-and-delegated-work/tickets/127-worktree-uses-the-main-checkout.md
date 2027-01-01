---
id: f12-background-and-delegated-work/127
type: story
title: "A worktree uses the trust, memory and servers of its main checkout"
status: ready-for-agent
blocked_by: []
covers: [R82]
areas: [worktree/main-checkout]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 127: A worktree uses the trust, memory and servers of its main checkout

## Outcome

Ryuzi in a linked worktree of a trusted repository asks for no trust, reads and saves the memory of the main checkout, and has its local tool servers. Demo path: trust a repository, run `git worktree add ../try`, start `ryuzi` in `../try` and see no trust question.

## Why

2.1.339: "Windows: Fixed worktrees being refused in VS Code; they now use the main checkout's trust, auto memory and MCP servers, so servers you added in a worktree must be added again". Spec: f12-background-and-delegated-work R82.

Ryuzi finds a repository's root by a `.git` folder and does not read a `.git` file (`crates/ryuzi-engine/src/adapters/output/repository.rs`). A worktree under `.ryuzi/worktrees` lies inside the main checkout, so its trust is that one's. A worktree elsewhere counts as a folder of its own: it asks for trust again and has its own memory and servers.

A `.git` file is a text that anybody can write. A folder that only claims to belong to a trusted repository must not be trusted for it. So the main checkout counts only when git's own entry of the worktree, in the repository's `.git/worktrees`, leads back to this folder.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when it starts in a worktree beside its trusted main checkout, in one of an untrusted repository, and in a folder whose `.git` file names a trusted repository that does not list it, and when a server is added and a memory saved in the worktree and read from the main checkout, then the questions, the profile's entries and the folders are recorded, in the shell and in print mode. Verify: the new fixture tests/fixtures/background/worktree-main-checkout.json exists and names 2.1.358.
- [ ] AC2 Given a linked worktree anywhere whose main checkout is trusted, then no trust question is asked, and print mode counts it as trusted. Given an untrusted main checkout, then the question names it as recorded, and a Yes trusts the main checkout. Verify: a test per case in both Clients.
- [ ] AC3 Given a folder whose `.git` file names a repository that has no entry for it, a repository on a network share, or a link, then the folder is trusted only by its own record. Verify: a test per case.
- [ ] AC4 Given a worktree, then tool servers of the local scope are read from and saved for the main checkout, and the approvals of a project's `.mcp.json` too. A server that was saved for the worktree's own folder before is not read, as the changelog says. Verify: a test reads the profile after `mcp add` in each folder.
- [ ] AC5 Given a worktree, then the project memory folder is the main checkout's. Verify: a test of the folder's path, and, once f07-context-and-memory/30 has landed, a saved memory that the other checkout reads.
- [ ] AC6 Given the settings files and instruction files, then a worktree reads its own, as today. Verify: the existing tests stay green, and one starts in a worktree whose files differ.
- [ ] AC7 The ledger row of R82 names the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS4 of the root spec: the executable in a temporary git repository, seen through the worktree list, the branches, the files and the requests.

## Edge cases to pin

- A worktree whose main checkout was moved or deleted: a folder of its own.
- A worktree of a bare repository.
- A Session that was trusted in the worktree before this change is asked nothing again.

## Scope

Owns: worktree/main-checkout.
Touches shared: the trust check (F09), the tool server configuration (F11) and the memory folder (F07).
Out of scope: what a new worktree gets when it is made (122); a submodule, which is a repository of its own.

## Open questions

None.
