---
id: f10-extensions-and-hooks/02
type: story
title: "Hooks declared in --settings and managed settings run"
status: draft
blocked_by: []
covers: [R1]
areas: [hooks/sources]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: Hooks declared in --settings and managed settings run

## Outcome

A print run runs the hooks declared in the `--settings` source and in managed settings beside the hooks of the user, project and local files. Demo path: run a print turn with a `--settings` file that declares a PreToolUse hook and read the hook log.

## Why

Hooks from `--settings` and managed settings do not run today. A plugin's Stop handlers run (ADR 0068, amended 2026-12-19), and only their order against the Stop hooks of the settings is not measured. Spec: f10-extensions-and-hooks R1.

## Interfaces

Consumes (exists at this ticket's base):
- The hook runner of print mode, which runs the command hooks of six events (SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, PostToolUseFailure, Stop) from the user, project and local files and from a plugin's handlers (existing).
- The `--settings` source: the option accepted with a file or inline JSON, and its place after the three files in the precedence (from `f09-settings-and-policy/03`, a ticket of another spec, so no edge of this set holds it).
- Ryuzi's managed settings source in its own system folder, and the container image that records and compares it (from `f09-settings-and-policy/26`, a ticket of another spec).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the cases `flag-outside`, `flag-inside` and `flag-inline` of `print.cases` in `tests/fixtures/extensions/user-and-flag-hooks-untrusted-120x40-and-print.json`, when a print run starts with `--settings` naming a file outside the workspace, a file inside it, or the hooks object as one line of JSON, then the SessionStart, UserPromptSubmit and PreToolUse hooks of that source run as the recording of the `user` case shows: the stream-json hook records, the hook's stdin and the requests. The cases run in a trusted and in an untrusted workspace, because ADR 0052 lets the hooks of the command line run in both. Verify: a test at AS1 per case compares the fixture, as `apps/cli/tests/print/pre_tool.rs::user_hook_events` does for the `user` case.
- [ ] AC2 The reference's behaviour for hooks declared in managed settings, and for one event declared by the user, project, local, `--settings` and managed sources together, is recorded as a fixture beside the existing ones. So are a managed hook that cannot start, one that times out and one that prints broken JSON, with text and with json output, to a terminal and to a pipe, and a managed PostToolUse hook that rewrites the output of a call that failed. It is taken in the container image of `f09-settings-and-policy/26`: the reference's Linux build 2.1.358 with `/etc/claude-code` written inside the container, against the mock Provider with a dummy key and no account. Nothing is written to a folder or a registry key of the development machine. Verify: manual: the fixture exists, and the pull request names the image, the recording steps and the reference build used.
- [ ] AC3 Given a hook in Ryuzi's `managed-settings.json` in `/etc/ryuzi` inside the container, when a print run reaches its event, then the hook runs as AC2's recording shows, also in an untrusted workspace (ADR 0052), and its order against the other sources is the recorded one. Verify: a test at AS1 inside the container image compares the fixture.
- [ ] AC4 The reference's behaviour for the Stop handlers of a plugin's `hooks/hooks.json`, run in one Turn beside Stop hooks of the user, project, local and `--settings` sources, is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. The hooks start a shell, so the run is made outside the harness's sandbox, as the existing hook fixtures state in their `conditions`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC5 Given a loaded plugin whose `hooks/hooks.json` declares Stop handlers, when a print turn ends a reply, then they run in the order of AC4's recording against the Stop hooks of the settings files. Verify: a test at AS5 with a versioned plugin folder compares the fixture.
- [ ] AC6 Given a hook of managed settings that could not run, timed out or returned invalid JSON, when a print run goes on without it, then stderr has the warning of AC2's recording (2.1.348: "a warning on stderr when `claude -p` continues although a managed hook couldn't run, timed out or returned invalid JSON"). On Windows only a run with text output in a terminal writes it. Verify: a test at AS1 inside the container image for each failure, and a unit test of the Windows rule.
- [ ] AC7 The ledger row of R1 in `ledger.md` has the state `delivered` with the new tests as proof and no gap, and `index.md` is regenerated by `make docs-index`. Verify: `make docs-check` prints no failure for the family folder, and the change holds the new `index.md`.

## Test seam

AS1 of the root spec for the `--settings` and managed cases: print runs with pipes and a fresh profile, observed through the hook's stdin and log, the stream records and the requests. The managed cases run inside the container image, with a managed settings file in Ryuzi's own system folder there. AS5 for the plugin case: a versioned plugin folder in a temporary profile and workspace.

A request is compared by its roles, its content-block kinds, its tool results and the text a hook supplies. Short functional texts (`tool_result` and `tool_use_error` texts, the hook notice prefixes of ADR 0046) are compared as recorded, with identity spans substituted (ADR 0003). The system prompt, tool descriptions and other long guidance prose are Ryuzi's own wording (ADR 0025), so a recording's lengths and wording for them are not compared.

## Edge cases to pin

- A managed PostToolUse hook cannot turn a failed call into a success by rewriting its output (2.1.354). 06 builds the rule for every source, and the recording of AC2 holds the managed case.
- The `flag-inside` case: a `--settings` file inside the workspace still runs its hooks in print mode (ADR 0052 lets hooks of the command line run).

## Scope

Owns: hooks/sources.
Touches shared: none.
Out of scope: Hooks that run in the interactive shell (16), how the sources combine for other keys (`f09/R3`), and the trust gate for a workspace's own hooks (`f09/R38`).

## Hints (may be stale)

The test `apps/cli/tests/print/hooks.rs::settings_option_is_unsupported_and_starts_no_hook` pins the refusal of `--settings` today. `f09-settings-and-policy/03` changes that behaviour first, so this ticket does not own that test. The command runner and its source reading are in `crates/ryuzi-engine/src/adapters/output/hooks.rs`, and the event table in `crates/ryuzi-engine/src/application/hooks.rs`. The Stop order of the three settings files is in `apps/cli/tests/print/stop.rs::trusted_sources_run_in_order`.

## Open questions

- Waits for `f09-settings-and-policy/03` (the `--settings` source) and `f09-settings-and-policy/26` (the managed settings source and the container image). The ticket set cannot hold an edge to another spec, so the order is the orchestrator's: this ticket starts after both are done, and becomes `ready-for-agent` then.
