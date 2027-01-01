---
id: f09-settings-and-policy/38
type: story
title: "Restricted mode confines the file tools and leaves no approval to a rule"
status: ready-for-agent
blocked_by: [06]
covers: [R8]
areas: [settings/restricted-effects]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: Restricted mode confines the file tools and leaves no approval to a rule

## Outcome

With `--restricted`, the file tools stay inside the working directories, bypassPermissions is refused, no plugin's language server starts, and only a person or the configured permission handler approves a write to settings, git and tool-configuration files. Demo path: run `ryuzi -p --restricted --dangerously-skip-permissions` and read the refusal.

## Why

06 builds the tools and the sources of restricted mode. The option's help text names four more effects (`chunk-ht86dyvc.js`): it "starts no plugin language servers, confines the file tools to the working directories (--add-dir included), refuses bypassPermissions, and lets only a person or the configured permission handler approve writes to settings, git and tool-configuration files". No ticket held them. A host starts a run restricted because it does not trust what the run reads, so each of the four closes a way out. Spec: f09-settings-and-policy R8.

## Interfaces

Consumes (exists at this ticket's base):
- `restricted mode, as the option and RYUZI_RESTRICTED turn it on` (from 06)
- The protected names of `crates/ryuzi-engine/src/domain/permission/hook_paths.rs` (existing). f08-actions-and-tools/28 makes the list whole.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/settings/restricted-effects-print.json and its form at 120x40. In restricted mode: a Read, a Write, a Glob and a Grep inside, outside and in an `--add-dir` folder, with and without an allow rule in `--settings`; `--dangerously-skip-permissions`, `--permission-mode bypassPermissions` and `permissions.defaultMode` in `--settings`; a Write of the project's settings file, of `.git/config` and of `.mcp.json` with an allow rule, with a PreToolUse hook that allows, with a PermissionRequest hook, with `--permission-prompt-tool` and with a person's Yes; and a plugin with a language server. Each case records the decision, the result text, stderr, the exit status and the processes. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given a file tool and a path outside the working directories, then the call is refused as recorded, whatever rule allows it. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given bypassPermissions from an option or from `--settings`, then it is refused as recorded, before any request. Verify: a test at the executable seam compares stderr and the exit status.
- [ ] AC4 Given a write to a settings, git or tool-configuration file, then an allow rule and a PreToolUse hook's allow do not let it through, and the answers that the recording takes do. Verify: a test at each seam compares the fixture.
- [ ] AC5 Given a plugin with a language server, then no server starts. Verify: a test with a stub server that writes a file. It is added when f08-actions-and-tools/12 is done, and until then the ledger names it.
- [ ] AC6 The ledger row of R8 cites the new tests, and its gap names only what waits for a ticket of another family (the clause on `--tools` and the language servers). `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Scope

Owns: settings/restricted-effects.
Touches shared: the decision of an edit (F08) and the start of a launch.
Out of scope: the tools and the files that restricted mode removes (06), and managed settings with it (26).

## Open questions

None.
