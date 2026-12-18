---
id: f06-sessions-and-history/11
type: story
title: "/branch and /fork do what the reference does"
status: draft
blocked_by: []
covers: [R20, R21]
areas: [sessions/branch-fork]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: /branch and /fork do what the reference does

## Outcome

`/branch [name]` branches the conversation at this point, and `/fork [prompt]` copies it into a new background Session while the current one keeps working. Demo path: run each and compare with its recording.

## Why

Nothing records what `/branch` or `/fork` does, and Ryuzi lists both and does nothing on Enter. R21's background Session runs under F12. Spec: f06-sessions-and-history R20, R21.

## Interfaces

Consumes (exists at this ticket's base):
- The Session fork of print mode and of `--resume <id> --fork-session` in the shell, which copies the parent's records with `requestSessionId` and leaves the parent unchanged (ADR 0027; existing, `apps/cli/tests/sessions.rs::print_forks_keep_the_original_request_ancestry`, `apps/cli/tests/terminal_sessions.rs::the_shell_forks_history_without_changing_the_parent`).
- The two entries `/branch [name]` and `/fork [prompt]` of the command menu, which do nothing on Enter (existing).
- The background service that a `--bg` launch starts, with the lock, the Session list and the restart of a Session whose process died (R39 and R40 of f12-background-and-delegated-work, ticket 16 of that spec). It does not exist at this ticket's base, and no ticket of this spec delivers it.

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `/branch`, `/branch <name>` and `/fork [prompt]` are recorded as tests/fixtures/sessions/branch-120x40.json and tests/fixtures/sessions/fork-background-120x40.json, by the measuring rules of `AGENTS.md`. The recording shows the grid, the Session the user is in afterwards, the picker, the journals and the next request for each. Verify: manual: the fixtures exist and name the reference build, and the pull request names the recording steps.
- [ ] AC2 Given a conversation with one answered Turn, when `/branch` and `/branch <name>` run, then the grid and the Session the user is in afterwards equal the recording, the new Session holds the copied records with `requestSessionId` naming their origin and the parent's journal is unchanged byte for byte (ADR 0027), and the name is the Session's name as `/rename` sets it. Verify: a test at the shell seam compares tests/fixtures/sessions/branch-120x40.json; the journals are compared by what they hold and by the fork ancestry, not by the reference's other record kinds (ADR 0010).
- [ ] AC3 Given a conversation, when `/fork` and `/fork <prompt>` run, then the copy is a new background Session, the current Session keeps working, and the grid and the journals equal the recording in the same way as AC2. Verify: a test at the shell seam compares tests/fixtures/sessions/fork-background-120x40.json.
- [ ] AC4 The ledger rows of R20, R21 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/branch-fork.
Touches shared: the background Session rules of F12.
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01), the background service itself and the commands that manage it (F12) and the other rows of this family.

## Open questions

- Which ticket delivers the background service that `/fork` needs: AC3 cannot be built before ticket 16 of f12-background-and-delegated-work lands, and an edge to a ticket of another spec cannot be stored here. The orchestrator decides the order (or splits R21 into a ticket of its own after that one), and 11 is then rewritten and set `ready-for-agent`.
