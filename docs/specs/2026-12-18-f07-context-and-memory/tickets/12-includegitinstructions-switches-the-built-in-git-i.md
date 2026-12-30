---
id: f07-context-and-memory/12
type: story
title: "includeGitInstructions switches the built-in git instructions"
status: ready-for-agent
blocked_by: [11]
covers: [R19, R49]
areas: [context/git-instructions]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: includeGitInstructions switches the built-in git instructions

## Outcome

The `includeGitInstructions` setting and the variable `RYUZI_DISABLE_GIT_INSTRUCTIONS` include or leave out the built-in commit and pull request instructions, and whatever else the recording shows that they switch. The `attribution` setting and the deprecated `includeCoAuthoredBy` set the attribution text that the Model is told to put on commits and pull requests. Demo path: set `includeGitInstructions` to `false` in the user settings file and read the system field of a print request in a git repository.

## Why

Nothing records the key, its switch or the attribution settings, and Ryuzi reads none of them. In the comparator, one test of the key and the switch (`Bnn`) also decides whether the git status is read for the git context reminder, so the recording observes both. Spec: f07-context-and-memory R19, R49.

## Interfaces

Consumes (exists at this ticket's base):
- The system field builder, the git context reminder (R21) and the attribution reminder (R23), which Ryuzi sends only with the Bash tool (existing).
- The settings reader and the key-order list that already names `includeGitInstructions`, `attribution` and `includeCoAuthoredBy` (existing).
Produces (exact, because no other ticket builds on it):
- Nothing.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.337 run offline in print mode in a git repository, when the cases below run, then the observations are recorded in the new fixture tests/fixtures/context/git-instructions-print.json. The cases are `includeGitInstructions` (a) unset, (b) `true` and (c) `false`, and the variable `CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS` with (d) `1` and the key unset, (e) `1` and the key `true`, (f) `0` and the key `false`, (g) `0` and the key unset. Each case records the blocks of the system field, the blocks of the first user message and whether the section with the commit and pull request instructions is present. Verify: the file exists with the members of `tests/fixtures/context/file-mentions-more-print.json`, and `make docs-check` exits 0.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases with `RYUZI_DISABLE_GIT_INSTRUCTIONS` in place of the comparator's name (ADR 0004), then the system field holds or lacks the section as recorded, the git context reminder is present or absent as recorded, and the variable wins over the key as recorded. The section is found by the commands it names, `git commit` and `gh pr create`, because its prose is Ryuzi's own (ADR 0025). Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R19 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC4 Given the pinned reference build run offline in print mode, when the cases below run with the Bash tool offered, then the observations are recorded in the new fixture tests/fixtures/context/attribution-settings-print.json. The cases are `attribution` set to (a) an object with `commit` and `pr` texts, (b) an object with `commit` set to the empty string, (c) `false`, (d) `true`, and `includeCoAuthoredBy` set to (e) `false` and (f) `false` together with the object of (a). Each case records the attribution reminder of the first user message. Verify: the file exists with the members named in AC1, and `make docs-check` exits 0.
- [ ] AC5 Given that fixture, when Ryuzi runs the same cases, then the attribution reminder holds the `commit` and `pr` texts of the settings verbatim, and is absent, empty or unchanged in the cases where the recording shows that. With no attribution setting the reminder stays as Ryuzi sends it today. Verify: a test at the executable seam compares the fixture, and the existing test `the_attribution_reminder_goes_only_with_the_bash_tool` keeps passing.
- [ ] AC6 The ledger row of R49 in `ledger.md` names the new test as proof and has the state `partial`, with a gap that names `RYUZI_SUPPRESS_SESSION_ATTRIBUTION` and the Session link, which exist only for a remote session. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The texts that the user puts in the `attribution` setting are the user's own and are compared verbatim. The recording is made through the harness's print cases with `user_settings`, `env` and a workspace that `prepare` turns into a git repository, with the loopback mock Provider, a dummy key and no sign-in. The existing tests of the area stay as guards.

## Edge cases to pin

- The variable set to `0` while the key is `false`: the variable wins, so the instructions are included.

## Scope

Owns: context/git-instructions.
Touches shared: none.
Out of scope: the commit and pull request commands themselves (F08). The Session link in a commit or pull request: the reference adds it only for a remote or Remote Control session, which the harness cannot run.

## Hints (may be stale)

It waits for 11 because both tickets change the one system prompt builder. The comparator's own default attribution text names the vendor's product, so with no setting Ryuzi keeps its own reminder (ADR 0003, ADR 0044).

## Open questions

None.
