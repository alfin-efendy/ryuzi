---
id: f12-background-and-delegated-work/26
type: story
title: "A sub-agent runs in a temporary worktree"
status: ready-for-agent
blocked_by: [01, 22, 25]
covers: [R61, R78]
areas: [agent-worktree]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: A sub-agent runs in a temporary worktree

## Outcome

R61, R78 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: in print mode in a temporary git repository, call Agent with `isolation` `worktree` and read the kept or removed worktree. Then run `/batch <instruction>` and read the request that carries the plan.

## Why

The open work of R61, R78. Spec: f12-background-and-delegated-work R61, R78. The prompt that `/batch` expands to is a bundled prompt, which Ryuzi words itself (ADR 0025, ADR 0079). Its facts and the command's name and arguments are the comparator's.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R61, R78 name (existing).
- The Agent launch and completion notification (existing, R3).
- `Agent` input including isolation and 01 AC3’s remote case (from 01)
- `Session worktree creation applies the branch, folder, lock and settings of 22` (from 22)
- `an accepted ADR in docs/adr/ that records the folder where Ryuzi creates a worktree, the rule that names its branch and the reason text of its git lock` (from 22)
- `EnterWorktree and ExitWorktree change and restore the working directory` (from 25)
Produces (exact, because later tickets and the ledger build on it):
- `an isolated child runs in a temporary worktree and returns its retained path and branch on change`

## Acceptance criteria

- [ ] AC1 For the completed result fields see `chunk-g998fret.js`, `Er`. Given a git repository and an Agent call with `isolation` `worktree`, then the sub-agent runs with a new worktree as its working directory, using `agent-<agentId>` as the worktree name (`chunk-g998fret.js` calls `hYn` from `chunk-w5hzhzjk.js`). For ordinary Git use `.ryuzi/worktrees/agent-<agentId>` under the repository and branch `worktree-agent-<agentId>` (`chunk-nxp9v23a.js`, `UBe`, `_t`, `TGo` and `rQe`, `chunk-yx01g0pp.js`, `J_n` and `Nye`, ADR 0005). When the sub-agent changed a file, its result carries `worktreePath` and `worktreeBranch` and the worktree and the branch stay. When it changed nothing, the worktree and the branch are deleted when it ends. The `worktree` settings of ticket 22 apply (`baseRef`, `symlinkDirectories`, `sparsePaths`). Given `cwd` together with `isolation` `worktree`, then the call is refused as the recording shows, because the schema says the two are mutually exclusive. Verify: an AS3 test with the mock Provider in a temporary repository, which compares the requests, the tool results and the stream records and checks the repository's folders and branches, against a new recording of the reference that this ticket adds under `tests/fixtures/background/`.
- [ ] AC2 Given a sub-agent run in a worktree by `isolation` `worktree`, when it calls EnterWorktree without `path`, then the call is refused with the recorded text, and with a `path` that names an existing worktree of the repository the switch affects that sub-agent only and not its parent. Verify: an AS3 test with the mock Provider against the same new recording. Check that a child with an explicit cwd override cannot create another worktree through EnterWorktree or call ExitWorktree (`chunk-706v46py.js`, cwd override refusals). If 01 finds no public input for it, mark this branch source-only and unmeasured under R58.
- [ ] AC3 R78: given print mode with the prompt `/batch` and no instruction, then the request carries a request for the missing instruction and the kinds of examples in the recording. Given `/batch migrate from react to vue` in a git repository, then the request carries Ryuzi's own expansion, which carries these facts: research and plan first, then a split into independent units (5 to 30), one background Agent call with `isolation` `worktree` for each unit, and a pull request opened by each unit's agent. Given the same prompt in a folder that is no git repository and no worktree hook, then the request carries the short refusal that says worktrees cannot be created here. `/batch` is offered only to the user and not to the Model's Skill tool. The test compares the usage, refusal and expansion by the facts above, and lists each fact beside the test (ADR 0025, ADR 0079). Verify: an AS3 test with the mock Provider against a new recording of the reference that this ticket adds, taken in print mode with the three cases, in a repository the driver made. The recording does not run `gh`: the harness reaches loopback only.
- [ ] AC4 The ledger rows of R61 and R78 in `ledger.md` read `delivered` with the applicable tests of AC1 to AC3 and AC5 as their proof and 26 as their ticket, or `partial` with a `gap:` that names unrecorded cases and any missing F10 worktree hooks (root spec, ledger states and D37). The row of R58 also names the test of AC2 in its proof. `make docs-index` was run and the changed `index.md` is committed. Verify: read the two rows, then `make docs-check` prints no failure for the family's `ledger.md`.
- [ ] AC5 Without a remote service, use 01’s recorded outcome for Agent `isolation: "remote"`. For an ordinary local spawn `chunk-g998fret.js` `uo` falls back to worktree isolation with a Git root and local execution without one. Keep any recorded validation refusal. Verify: AS3 reuse 01 AC3 and record whichever of repository and non-repository it lacks. Compare the working directory, child request or refusal and retained or removed checkout. Add the proof to R61.
- [ ] AC6 Amend 22’s ADR with a dated note on the generated Agent name, the folder and branch rules shared with `-w` and any recorded differences. Preserve the original decision. Verify: compare AC1’s paths and branch with the note, normalizing only the generated id. Run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). In the case's `env`, add Git's `cmd` directory to the harness PATH, set `GIT_ALLOW_PROTOCOL=file`, `GIT_TERMINAL_PROMPT=0` and point `GIT_SSH_COMMAND` at a logging stub that exits 255. Check it never runs (product-parity/D38, register wave 9). Seed commits and local repositories in `prepare`. Use separate print cases with a no-op child and an allowed relative Write, and seed the switch target before launch. Test foreground completion and a background launch separately. For the background case compare only worktree effects and completed result members `worktreePath` and `worktreeBranch`. Ticket 39 owns notification timing (R3). The batch bounds come from `chunk-q28p4etq.js` (`Ht`, `Wt`).

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, and checks the repository the calls changed.

## Scope

Owns: agent-worktree, and the state and proof of the ledger rows of R61, R78.
Touches shared: the slash-command table (one entry for `batch`) and the expansion of a bundled prompt command in print mode, the Agent tool's `isolation` handling from 01. 02, 03, 05 and 26 change Agent launch preparation in `application/tools/agent.rs`. Land one change at a time and rebase after each landing.
Out of scope: actual cloud execution (server and web-app phase, spec note under R61), the hook events of worktrees (F10), and the opening of real pull requests.

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The `/batch` definition is in chunk-q28p4etq.js (`name:"batch"`, with `userInvocable` true and `disableModelInvocation` true). The Agent tool's `isolation` and `cwd` keys are in chunk-g998fret.js.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
