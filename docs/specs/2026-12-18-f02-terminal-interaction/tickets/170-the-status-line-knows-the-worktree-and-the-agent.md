---
id: f02-terminal-interaction/170
type: story
title: "The status line's input names the worktree and the agent"
status: ready-for-agent
blocked_by: []
covers: [R27, R29]
areas: [terminal/status-line-members]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 170: The status line's input names the worktree and the agent

## Outcome

A status line script sees in which worktree the Session works and as which agent it runs, and a plugin can give the command for the sub-agents' rows. Demo path: start `ryuzi --worktree feature --agent reviewer` with a status line script that prints its stdin. `worktree` and `agent` are there.

## Why

The ledger says that these members are missing "in these Sessions", and Sessions in a worktree and with `--agent` exist since F12 was built. `apps/cli/src/adapters/input/tui/status_line.rs` writes neither. The reference adds `agent: {name}` and `worktree: {name, path, branch, original_cwd, original_branch}` when they apply (chunk-7efwbsvy.js), and `workspace.git_worktree`. R29 also lacks the command that a plugin gives. Spec: f02-terminal-interaction R27, R29.

## Interfaces

Consumes (exists at this ticket's base):
- The Session's worktree and its agent type (existing, F12), and the runner of the status line commands.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with a status line command that writes its stdin to a file, when the Session starts with `--worktree`, enters and leaves a worktree by tool, starts in a linked git worktree without the option, starts with `--agent`, and has a pull request for its branch through a stand-in `gh`, then the members are recorded with their order. The command starts a shell, so the cases are marked as the header asks. Verify: the new fixture tests/fixtures/terminal/status-line-members-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each Session, then the stdin has the recorded members with Ryuzi's values, and a member that does not apply is absent. Verify: a test at the terminal seam compares the fixture. The member `pr` is compared once 171 has built its source, and until then the ledger names it.
- [ ] AC3 Given a move into a worktree during the Session, then the command runs again and its input names the worktree. Verify: the same test.
- [ ] AC4 Given a plugin whose settings hold `subagentStatusLine`, then its command runs with `CLAUDE_PLUGIN_ROOT` and `CLAUDE_PLUGIN_DATA` set (ADR 0046), in a trusted folder only, and the user's own command wins as the source reads it. Verify: a test with a plugin from a folder.
- [ ] AC5 The ledger rows of R27 and R29 cite the fixture and tests and lose these parts of their gaps. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: terminal/status-line-members.
Touches shared: the settings that a plugin contributes (F10).
Out of scope: `prompt_cache` members that no Provider reports, and managed settings (F09).

## Open questions

None.
