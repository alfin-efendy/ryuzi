---
id: f03-command-and-mention-discovery/09
type: story
title: "The @ list's rows and agent entries match their recordings"
status: ready-for-agent
blocked_by: []
covers: [R20, R25]
areas: [discovery/mention-list]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: The @ list's rows and agent entries match their recordings

## Outcome

The @ list shows files and the user and project agents with the recorded rows whatever the name of the folder the test runs in, and the loaded agent files' absolute paths appear for a query as recorded in each of the three run-directory forms. Demo path: type `@shared` in a git folder with agent files and compare with the rows `tests/fixtures/discovery/agent-mentions-120x40.json` records for each form.

## Why

Rows R20 and R25 are partial: the agent list test assumes one run-directory form, so its outcome depends on the letters of the test root, and the recording holds three forms. The 60-cell cut of agent descriptions is already compared (`descriptions_wide_120x40` is in the ledger proof of R25). Spec: f03-command-and-mention-discovery R20, R25.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). Among them the test that compares `tests/fixtures/discovery/descriptions-wide-120x40.json`.
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/agent-mentions-120x40.json`, which records `runDirForms` A, B and C (a run directory named `kq1` or `kq2`; `shared-agent-no-desc-1` or `-2`; `shared-agent-no-descx-1` or `-2`), when the agent steps (`@`, `@shared`, `@agent`, `@no-desc`) are replayed in a test root named as each form under a parent folder whose path holds no query's letters in order, then the rows equal the rows recorded for that form: `@shared` lists the three agent files' absolute paths in form A, and in forms B and C the run directory on its first row and the last of those paths below the fifth row. Verify: a test at the terminal seam, run once for each of the three names.
- [ ] AC2 Given the same test run in a test root of a fourth name that holds none of the query letters, then the rows equal those of form A. Verify: the same test, fourth case.
- [ ] AC3 The ledger rows of R20 and R25 name the new tests as proof, and their gaps say only what waits for F12 (the built-in agent rows) and the plugin agent rows, which ticket 06 compares. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

Folders: the recording's agent files are in the profile's `agents\` and `<workspace>\.claude\agents\`. Ryuzi's are the profile's `agents\` (ADR 0004) and `<workspace>\.ryuzi\agents\` (ADR 0005), and the absolute paths in the rows use them.

What a replay cannot compare, by decision:
- The built-in agent rows (F12). The fixtures hold their descriptions as `{agentRow 'name'}` placeholders, because their prose is not copied; the replay leaves them out of the recorded lists, as the existing test does.
- The footer row, because Ryuzi has no auto mode (ADR 0025) and draws the footer of its default mode (`tests/fixtures/authorization/mode-cycle-no-auto-120x40.json`).
- What a submitted agent mention sends (F07).

Guard, not a criterion: the tests that compare the recorded @ lists outside git and in git, and `descriptions_wide_120x40`, keep passing.

## Scope

Owns: discovery/mention-list.
Touches shared: the test harness of `apps/cli/tests/terminal_discovery.rs` (new cases).
Out of scope: the built-in agents (F12), the plugin agent rows (06), tool server resources (14).

## Hints (may be stale)

The merge of paths and agents is `crates/ryuzi-engine/src/domain/mention.rs`; the test that assumes form A is `agent_rows_in_the_mention_list` in `apps/cli/tests/terminal_discovery.rs`.

## Open questions

None.
