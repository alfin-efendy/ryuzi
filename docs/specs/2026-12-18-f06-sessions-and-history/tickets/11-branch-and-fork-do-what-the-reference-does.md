---
id: f06-sessions-and-history/11
type: story
title: "/branch and /fork do what the reference does"
status: ready-for-agent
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

Static reading of the reference, which the recordings confirm or correct:

- `/branch` (chunk-d8v0fbb6.js) reports `Branched session "<name>". You're now in the new one (<id>). Back to the original: /resume <id>`, and `Couldn't branch the session: No messages to branch` in an empty conversation.
- `/fork` (chunk-b21rcwm7.js) refuses with `Nothing to fork yet. Send a message first.` in an empty conversation and with a text that starts `Can't fork: this session isn't being saved` when the Session is not persisted. It also refuses in safe mode, in bare mode and for a piped prompt, and it tells the Model that the fork is a separate Session.
- With background Sessions turned off, `/fork <directive>` is another command: it starts a background sub-agent that holds the whole conversation (chunk-apeq4vjx.js).

## Interfaces

Consumes (exists at this ticket's base):
- The Session fork of print mode and of `--resume <id> --fork-session` in the shell, which copies the parent's records with `requestSessionId` and leaves the parent unchanged (ADR 0027; existing, `apps/cli/tests/sessions.rs::print_forks_keep_the_original_request_ancestry`, `apps/cli/tests/terminal_sessions.rs::the_shell_forks_history_without_changing_the_parent`).
- The two entries `/branch [name]` and `/fork [prompt]` of the command menu, which do nothing on Enter (existing).
- The background service that a `--bg` launch starts, with the lock, the Session list and the restart of a Session whose process died (R39 and R40 of f12-background-and-delegated-work), and its copy of a conversation as a background Session (existing; ADR 0089, f12/R47, f12/R49).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `/branch`, `/branch <name>` and `/fork [prompt]` are recorded as tests/fixtures/sessions/branch-120x40.json and tests/fixtures/sessions/fork-background-120x40.json, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. The recording shows the grid, the Session the user is in afterwards, the picker, the journals and the next request for each. It also holds each refusal of the static reading above (both commands in an empty conversation, `/fork` in a Session that is not persisted, in safe mode, in bare mode and with a piped prompt), and `/fork <directive>` with background Sessions turned off. Verify: manual: the fixtures exist and name the reference build, and the pull request names the recording steps.
- [ ] AC2 Given a conversation with one answered Turn, when `/branch` and `/branch <name>` run, then the grid and the Session the user is in afterwards equal the recording, the new Session holds the copied records with `requestSessionId` naming their origin and the parent's journal is unchanged byte for byte (ADR 0027), and the name is the Session's name as `/rename` sets it. Verify: a test at the shell seam compares tests/fixtures/sessions/branch-120x40.json; the journals are compared by what they hold and by the fork ancestry, not by the reference's other record kinds (ADR 0010).
- [ ] AC3 Given a conversation, when `/fork` and `/fork <prompt>` run, then the copy is a new background Session, the current Session keeps working, and the grid and the journals equal the recording in the same way as AC2. Verify: a test at the shell seam compares tests/fixtures/sessions/fork-background-120x40.json.
- [ ] AC4 Given each refusal that AC1 records, when the command runs, then the recorded text appears, no Session is created and no request is sent. Given background Sessions turned off, when `/fork <directive>` runs, then a background sub-agent starts with the conversation as recorded, and the request it sends is compared by its facts (ADR 0025). Verify: a test at the shell seam compares both fixtures, one case per refusal.
- [ ] AC5 The ledger rows of R20, R21 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/branch-fork.
Touches shared: the background Session rules of F12.
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01), the background service itself and the commands that manage it (F12) and the other rows of this family.

## Open questions

None.
