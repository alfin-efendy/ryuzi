---
id: f12-background-and-delegated-work/24
type: story
title: "--tmux and the tmux hints"
status: ready-for-agent
blocked_by: [16, 22]
covers: [R53, R57]
areas: [background-tmux]
size: M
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
- The code, tests and fixtures that the ledger rows of R53, R57 name (existing).
- The root help row of `--tmux` (existing).
- `ledger rows R39, R40 of the family are delivered` (from 16)
- `Session worktree creation applies the branch, folder, lock and settings of 22` (from 22)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R53, R57 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given the interactive shell started with `RYUZI_TMUX_SESSION=c12tmux` and `RYUZI_TMUX_PREFIX=C-b`, then the start screen shows the notice `tmux session: c12tmux · detach with C-b d`. Given also `RYUZI_TMUX_PREFIX_CONFLICTS=1`, then it shows `C-b C-b d (press prefix twice - Ryuzi uses C-b)`, where the comparator says `Claude` (ADR 0003). With `RYUZI_TMUX_SESSION` unset, no such notice shows. The comparator's names are the `CLAUDE_CODE_` forms (ADR 0004), and Ryuzi never reads them. Verify: an AS2 test on conhost (ADR 0001) compares the start screen at 120x40 with a new recording of the reference that this ticket adds under `tests/fixtures/background/`, taken with the three comparator variables set in the harness case's `env`.
- [ ] AC2 Given a `tmux` stub first on the PATH that logs its arguments and exits 0, when `-w c12wt --tmux` runs, then Ryuzi asks the stub for what the recording shows the comparator asks it, apart from the names that ADR 0003, ADR 0004 and the ADR of ticket 22 substitute, and the worktree exists as 22 says. Given `--tmux=classic`, then the same holds for the classic form. Given `--tmux` with no `-w`, then Ryuzi refuses as the recording shows. Given `--tmux` before a subcommand, then stderr is the recorded refusal that says `--tmux` can't be combined with the named subcommand, with Ryuzi's command name in place of `claude`. Verify: an AS1 test (argv, pipes, then bytes, exit status and what the stub logged) against a new recording of the reference that this ticket adds. The recording runs the reference through the harness with the stub first on its PATH, as the wave 9 entry of `research/register.md` ran its `GIT_SSH_COMMAND` stub.
- [ ] AC3 The ledger rows of R53 and R57 in `ledger.md` read `delivered` with the tests of AC1 and AC2 as their proof and `—` as their ticket. The harness runs on Windows with a minimal PATH and has no tmux server and no iTerm2 (`conditions` of `tests/fixtures/background/bg-launch-piped.json`), so no recording can show a tmux session that exists or iTerm2 panes. R57 therefore reads `partial` with a `gap:` that names the tmux session and the iTerm2 panes. It reads `delivered` only when the recording of AC2 shows that the reference refuses `--tmux` on Windows and Ryuzi's test equals that refusal. `make docs-index` was run and the changed `index.md` is committed. Verify: read the two rows, then `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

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
