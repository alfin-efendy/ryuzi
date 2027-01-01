---
id: f09-settings-and-policy/33
type: story
title: "A worktree of another repository asks before it is used"
status: ready-for-agent
blocked_by: []
covers: [R51]
areas: [trust/other-repository]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 33: A worktree of another repository asks before it is used

## Outcome

When the Model wants to work in a worktree of another repository that the user has not trusted, such as a submodule, a person is asked first. Demo path: in a trusted repository with a submodule, let the Model enter a worktree of the submodule, and see the question.

## Why

2.1.341: the Model asks "before it uses a worktree of another repository, such as a submodule, that you haven't trusted". The strings of 2.1.358 hold "You haven't trusted the repository at <path>" and "To trust it, start Claude Code there once, or name it with --add-dir." Ryuzi's EnterWorktree takes only a worktree that `git worktree list` shows for the Session's own repository (`crates/ryuzi-engine/src/application/tools/worktree.rs`), and nothing records how the reference takes the others. The worktree tools are f12-background-and-delegated-work's; the trust that decides is this family's. Spec: f09-settings-and-policy R51.

## Interfaces

Consumes (exists at this ticket's base):
- EnterWorktree with `path`, and the trust record of a repository's top folder (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/settings/worktree-of-other-repository-120x40.json and its print form. EnterWorktree gets the path of a worktree of the Session's own repository, of a submodule, of a repository beside it and of one inside the working directory; each with the other repository untrusted, trusted, and named with `--add-dir`; and a sub-agent with worktree isolation starts in a submodule. Each case records the question, the decision, the result text and the working folder afterwards. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given a worktree of another repository that is not trusted, then the shell asks as recorded, Yes lasts as long as recorded, and No leaves the Session where it is. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given print mode or `dontAsk`, then the call is refused with the recorded facts and Ryuzi's name. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given the other repository is trusted or added, then the worktree is entered or refused as recorded. Given one of the Session's own repository, then today's behaviour stays. Verify: a test at each seam, and the tests of `tests/fixtures/background/worktree-tools-print.json` stay green.
- [ ] AC5 Given a Session in such a worktree, then no hook, tool server or setting of the other repository is used before the answer. Verify: a test with a hook that writes a file.
- [ ] AC6 The ledger row of R51 has the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Edge cases to pin

- A linked worktree of the other repository that lies elsewhere: f12-background-and-delegated-work/127 gives it the trust of its main checkout. Whichever ticket lands second keeps both tests.

## Scope

Owns: trust/other-repository.
Touches shared: the EnterWorktree tool (F12).
Out of scope: making and removing a worktree (F12), and the trust dialog at the start (34).

## Open questions

None.
