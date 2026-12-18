---
id: f12-background-and-delegated-work/25
type: story
title: "EnterWorktree and ExitWorktree"
status: ready-for-agent
blocked_by: [22]
covers: [R58]
areas: [worktree-tools]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: EnterWorktree and ExitWorktree

## Outcome

R58 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: in print mode in a temporary git repository, load the two tools with ToolSearch, call EnterWorktree with a name, run Bash with `pwd`, then call ExitWorktree with `keep` and again with `remove`, and read each result.

## Why

The open work of R58. Spec: f12-background-and-delegated-work R58. The tools' descriptions are prose that Ryuzi words itself (ADR 0025, ADR 0079). Their names, input keys and key types are the comparator's.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R58 name (existing).
- The ToolSearch tool and the text form in which it loads a deferred tool (ADR 0058, existing).
- `ledger rows R56, R59 of the family are delivered` (from 22)
- `an accepted ADR in docs/adr/ that records the folder where Ryuzi creates a worktree, the rule that names its branch and the reason text of its git lock` (from 22)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R58 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given print mode in a git repository, then the two tools are offered as the new recording shows them offered. The comparator marks both as deferred tools, so a ToolSearch call `select:EnterWorktree,ExitWorktree` loads them in the form of ADR 0058 (a text result, then ordinary definitions), not in the recorded `tool_reference` form. The names are `EnterWorktree` and `ExitWorktree`. The input keys and their types are `name` (string) and `path` (string) for EnterWorktree, and `action` (`keep` or `remove`) and `discard_changes` (boolean) for ExitWorktree. The descriptions are Ryuzi's own. Verify: an AS3 test with the mock Provider compares the tool names, the input keys and the key types with a new recording of the reference that this ticket adds under `tests/fixtures/background/`, and does not compare the descriptions.
- [ ] AC2 Given a git repository, when EnterWorktree is called with `name` `c12wt`, then a worktree exists at the folder the ADR of ticket 22 records, on a new branch named by that ADR, the Session's working directory is that worktree (a Bash `pwd` in the next call shows it), and the call's result carries the worktree's path as the recording shows. Given no `name`, then a generated name is used. Given a `name` with a segment that holds a character other than letters, digits, dots, underscores and dashes, or longer than 64 characters in all, then the call is refused with the recorded text. Given both `name` and `path`, then the call is refused with the recorded text. The `worktree` settings of ticket 22 apply to the new worktree (`baseRef`, `symlinkDirectories`, `sparsePaths`). Verify: an AS3 test with the mock Provider in a temporary repository, which compares the requests, the tool results and the stream records, and the repository's worktree list and branch list, against the same new recording. The test keeps a result text word for word where it is a short functional text and compares a longer one by the facts it carries (ADR 0025, ADR 0079), and says which is which beside each case.
- [ ] AC3 Given a Session that already entered a worktree, when EnterWorktree is called without `path`, then the result is the refusal that begins `Already in a worktree session.` and says to pass `path` to switch or to call ExitWorktree first. Given `path` naming an existing worktree of the same repository under the folder of ticket 22's ADR, then the Session's working directory is that worktree, and the worktree it left is still on disk. Given a `path` that `git worktree list` does not show, then the call is refused with the recorded text. Verify: an AS3 test with the mock Provider and the same new recording.
- [ ] AC4 Given a Session in a worktree that EnterWorktree created, when ExitWorktree is called with `action` `keep`, then the working directory is the original one and the worktree and its branch stay. Given `action` `remove` and a worktree with no uncommitted file and no unmerged commit, then the worktree and its branch are deleted. Given `action` `remove` and a worktree with an uncommitted file, then the call is refused and lists the file, and with `discard_changes` `true` it removes the worktree. Given ExitWorktree in a Session that entered no worktree, then the result is the recorded refusal. Verify: an AS3 test with the mock Provider in a temporary repository, comparing the tool results and checking the repository's folders and branches, against the same new recording.
- [ ] AC5 The ledger row of R58 in `ledger.md` reads `delivered` with the tests of AC1 to AC4 as its proof and `—` as its ticket, or `partial` with a `gap:` that names what no recording shows (root spec, ledger states and D37). `make docs-index` was run and the changed `index.md` is committed. Verify: read the row, then `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, and checks the repository the call changed.

## Scope

Owns: worktree-tools, and the state and proof of the ledger row of R58.
Touches shared: the tool list of print mode (two deferred tools), the Session's working directory (one move and one restore).
Out of scope: the sub-agent worktree (26), the refusal of EnterWorktree inside a sub-agent that has a `cwd` override (26 tests it and adds it to the proof of R58), the hook events `WorktreeCreate` and `WorktreeRemove` (F10), and the interactive shell's exit question about keeping a worktree.

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The tools' schemas and refusals are in chunk-706v46py.js (`EnterWorktree`, `ExitWorktree`).
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
