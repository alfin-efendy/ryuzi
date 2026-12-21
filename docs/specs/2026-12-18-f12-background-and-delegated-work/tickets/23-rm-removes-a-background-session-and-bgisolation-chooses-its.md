---
id: f12-background-and-delegated-work/23
type: story
title: "rm removes a background Session and bgIsolation chooses its folder"
status: ready-for-agent
blocked_by: [25, 40, 65]
covers: [R46, R54]
areas: [background-rm]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: rm removes a background Session and bgIsolation chooses its folder

## Outcome

R46, R54 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: start a Session with `--bg -w` and run `rm` with and without uncommitted changes in its worktree. Then start a Session in a repository with `worktree.bgIsolation` unset and set to `none`, and read what its Edit and Write calls in the main checkout get.

## Why

The open work of R46, R54. Spec: f12-background-and-delegated-work R46, R54. The ticket deletes a worktree and a branch, so it is risk high, and the family's rule applies: clean up only owned resources.

## Interfaces

Consumes (exists at this ticket's base):
- The recorded removal cases (existing).
- `a live background Session with a worker id, terminal output, input, resize and shutdown` (from 63)
- `a Client can list the service’s Sessions and stop one by short id` (from 17)
- `logs replays the current worker screen or reports why it cannot` (from 65)
- `background Sessions pass -w through to Session startup and wait for attached approval` (from 40)
- `Session worktree creation applies the branch, folder, lock and settings of 22` (from 22)
- `an accepted ADR in docs/adr/ that records the folder where Ryuzi creates a worktree, the rule that names its branch and the reason text of its git lock` (from 22)
- `EnterWorktree and ExitWorktree change and restore the working directory` (from 25)
Produces (exact, because later tickets and the ledger build on it):
- Proof for R46, R54 and logs after removal

## Acceptance criteria

- [ ] AC1 Remove running, stopped and crashed jobs. End live processes, keep the conversation and drop the entry from --all and logs. Remove a clean owned worktree and branch. Check missing and already removed ids. Verify: AS4 compare streams, status and files with `rm-piped.json` expected.running, stopped, crashed, afterRemoval and negativePaths and `bg-worktree-permission.json` expected.rmRunning and expected.rmClean.
- [ ] AC2 Refuse a dirty stopped job, leaving the job, files and branch intact. Compare the explanation and recovery steps. Verify: AS4 against `bg-worktree-permission.json` expected.rmDirty and the sibling checks below.
- [ ] AC3 Refuse unpushed work. Distinguish --discard-unpushed bound to the reported HEAD and worktree from --force-remove-worktree after a failed removal. Force requires the matching worktree, checks tracked changes including submodules and keeps the branch. Never treat it as permission to discard arbitrary changes. Verify: local AS4 in disposable repositories with matching and stale identifiers against `chunk-06334fgv.js` (qn and cRc). Exercise changed HEAD, changed worktree and failed removal. No harness step can add a commit between launches. Mark both switches read from source and not measured.
- [ ] AC4 Run --bg without -w with worktree.bgIsolation unset, worktree and none. For the first two cases block Edit and Write in the main checkout until EnterWorktree. Check the new worktree receives the edit. With none edit the main checkout directly. Verify: AS4 against bg-isolation-piped.json and `chunk-w5hzhzjk.js` bgIsolation. Compare results, state, refusal grounds and files.
- [ ] AC5 Given a Session started in the main checkout under `worktree.bgIsolation` `none`, when `rm <id>` runs, then no folder and no branch of the repository is deleted: `git worktree list` and `git branch --list` are the same before and after. Given a worktree or a branch that the Session did not create, then `rm` leaves it as it is. Verify: an AS4 test compares the repository's worktree list, branch list and files before and after, with the same new recording as AC4.
- [ ] AC6 Keep R46 partial with both unmeasured switches and missing F10 WorktreeRemove or F02 actions. Name 23 for delivered R54 or keep any F10 worktree gap. Add `logs-piped.json` expected.afterRm proof to R43. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

Use a temporary profile and Workspace at AS4 or AS5. Check one writer per Session, no effects outside owned paths and no surviving workers. End each Session the test started. Stop only owned processes whose ids the test recorded. The detached service can outlive a launch job. For AC2 also compare `remove-dirty-sibling-120x40.json` expected.rmRefused, afterRemove, resumeDrop and resumeKeep. Exercise confirmed removal via the underlying operation in Ryuzi. Check the sibling files, branch, lock and process are unchanged. For AC4–5 prepare a disposable repository before launch, add Git’s cmd directory to PATH via case env and allow only the needed local tools. Seed a completed print conversation with -p --session-id <known UUID>. Use --bg --resume with that full id, then stop by its first eight characters (bg-resume.json expected.idle). Never use --bg --session-id to choose a short id (bg-launch-piped.json negativePaths[3]). Finish each case with stop for each surviving Session and check service exit. Never interpolate a random short id or mix terminal and print launches. Resume with a prompt and compare each setting separately. Use rm for the deletion case and stop any survivor. If launching a shell fails, follow TASK-HEADER.md and mark that case for the authorized outside-sandbox recording.

The family spec's Testing decisions: an AS4 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change.

## Edge cases to pin

- `rm` while the Session still runs in its worktree: its processes end, and the worktree and branch are deleted as well (the `rmRunning` entry).

## Scope

Owns: background-rm, and the state and proof of the ledger rows of R46, R54.
Touches shared: the settings reader (the `worktree.bgIsolation` key acted on), the tool gate that refuses Edit and Write in the main checkout of a background Session.
Out of scope: `stop` and the conversation (17), the agent view’s removal keys (F02).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/rm-piped.json; tests/fixtures/background/bg-worktree-permission.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.
- The folder, the branch rule and the lock text come from the ADR that 22 records. How the background service names processes, pipes and profile files is recorded by 16.

## Open questions

None.
