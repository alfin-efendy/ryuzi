---
id: f12-background-and-delegated-work/24
type: story
title: "--tmux and the tmux hints"
status: ready-for-agent
blocked_by: [22]
covers: [R53, R57]
areas: [background-tmux]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: --tmux and the tmux hints

## Outcome

R53, R57 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: start the shell with `RYUZI_TMUX_SESSION`, `RYUZI_TMUX_PREFIX` and `RYUZI_TMUX_PREFIX_CONFLICTS` set and read the tmux session and the detach hint. Then run `-w <name> --tmux` with a `tmux` stub first on the PATH and read what Ryuzi asks it to do.

## Why

The open work of R53, R57. Spec: f12-background-and-delegated-work R53, R57. The comparator's three variables are `CLAUDE_CODE_TMUX_SESSION`, `CLAUDE_CODE_TMUX_PREFIX` and `CLAUDE_CODE_TMUX_PREFIX_CONFLICTS`, which ADR 0004 renames to `RYUZI_TMUX_SESSION`, `RYUZI_TMUX_PREFIX` and `RYUZI_TMUX_PREFIX_CONFLICTS`. The generic `TMUX_PANE` keeps its name.

## Interfaces

Consumes (exists at this ticket's base):
- The shell notice area (existing).
- The root help row of `--tmux` (existing).
- `Session worktree creation applies the branch, folder, lock and settings of 22` (from 22)
Produces (exact, because later tickets and the ledger build on it):
- Proof of tmux notices and launch handling

## Acceptance criteria

- [ ] AC1 Record terminal startup with CLAUDE_CODE_TMUX_SESSION unset, then CLAUDE_CODE_TMUX_SESSION=c12tmux and CLAUDE_CODE_TMUX_PREFIX=C-b. Repeat with CLAUDE_CODE_TMUX_PREFIX_CONFLICTS true and false. Match absence, the ordinary detach hint and the doubled prefix hint. Verify: AS2 conhost at 120×40 against tmux-hints-120x40.json and `chunk-95501bc6.js` tmux-session. Substitute Ryuzi in the conflict explanation.
- [ ] AC2 On a pipe run -w c12wt --tmux, the classic form --tmux=classic, --tmux without -w and --tmux before a subcommand. Compare worktree effects, refusal or stub arguments after ticket 22’s name substitutions. Verify: AS1 against tmux-launch-piped.json and `chunk-ht86dyvc.js` --tmux. Match both output streams, exit status and the stub log.
- [ ] AC3 Name 24 on R53 and R57. Keep R57 partial for unmeasured tmux and iTerm2 panes unless the recording proves Windows refuses the launch and the refusal matches. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

Use tmux-hints-120x40.json for AC1 and tmux-launch-piped.json for AC2. Seed a tmux.exe or tmux.cmd stub that logs argv and exits successfully. Set PATH through case env with the stub directory first and Git’s cmd folder included. Keep system directories. For real shell or hook execution follow TASK-HEADER.md. Mark the case and extraction command for the authorized outside-sandbox run. Never leave the sandbox yourself.

The family spec's Testing decisions, by the seam of each criterion: AS2 on conhost for the start screen (an interactive view), and AS1 for the command line and the stub's log.

## Edge cases to pin

- `RYUZI_TMUX_PREFIX_CONFLICTS` set to a value the recording treats as false: the plain hint shows.

## Scope

Owns: background-tmux, and the state and proof of the ledger rows of R53, R57.
Touches shared: the start screen's notice list (one notice), the `-w` launch path of 22 (the `--tmux` step after the worktree exists).
Out of scope: the teammate panes (27).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The notice is `tmux-session` in chunk-95501bc6.js. The refusal before a subcommand is in chunk-ht86dyvc.js.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
