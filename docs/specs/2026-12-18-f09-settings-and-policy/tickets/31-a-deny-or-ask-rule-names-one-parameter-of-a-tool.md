---
id: f09-settings-and-policy/31
type: story
title: "A deny or ask rule can name one parameter of a tool server's tool"
status: ready-for-agent
blocked_by: []
covers: [R49]
areas: [permissions/rules-parameters]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: A deny or ask rule can name one parameter of a tool server's tool

## Outcome

A deny or ask rule in a settings file may hold one parameter of a tool server's tool, such as `mcp__github__create_pull_request(repo:acme*)`, and it decides only the calls whose parameter matches. Demo path: put that rule into `permissions.deny`, call the tool with `repo` set to `acme/site` and to `other/site`, and see one call denied.

## Why

2.1.352 added "support in settings files for deny and ask rules on one parameter of an MCP tool". 2.1.337 refuses every such rule with "MCP rules do not support patterns in parentheses" (`chunk-w5hzhzjk.js`, `jEe`), and that text has no hit in the strings of 2.1.358. Ryuzi does not parse the rule (`Rule::parse` in `crates/ryuzi-engine/src/domain/permission/types.rs`), so a user who writes it is protected by nothing. 2.1.354 adds a warning for a rule with a `C:/` path and no parameter name. Spec: f09-settings-and-policy R49.

[ADR 0064](../../../adr/0064-name-a-whole-tool-server-in-a-permission-rule-by-its-owner.md), as amended 2027-01-01, names a tool by its server. The parameter narrows such a rule and changes nothing in how the tool is named.

## Interfaces

Consumes (exists at this ticket's base):
- The reading of a rule, the match of a tool server's tool by its owner, and a call's input (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/settings/mcp-parameter-rules-print.json with a stub tool server. Deny and ask rules: `(repo:acme*)`, `(repo:acme/site)`, `(repo:*)`, a parameter that the call leaves out, one that is a number, a boolean, a list and an object, a nested name, `(C:/work/**)` without a name, `()` and `(*)`, and a rule with a star in the tool's name beside the parameter. The same texts as allow rules, as `--allowedTools` and `--disallowedTools`. Each case records the decision of one call that matches and one that does not, the result text, stderr and the tools offered. A case that starts the stub server is marked as `TASK-HEADER.md` asks. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given each deny and ask rule of AC1, then the call that matches is denied or asked about as recorded, and the other is decided as without the rule. The tool stays offered where the recording offers it. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given an allow rule with a parameter, then it is accepted or refused as recorded, and it never allows a call that the recording does not allow. Verify: a test at the print seam.
- [ ] AC4 Given the `/permissions` form, then each text of AC1 is accepted or refused with the recorded words. Verify: a test at the shell seam compares the recorded frame.
- [ ] AC5 Given a rule without a parameter name, such as `(C:/work/**)`, then the start-up names it as recorded, in the place where 14 puts its warnings. Verify: a test at the shell seam.
- [ ] AC6 The ledger row of R49 has the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Edge cases to pin

- A parameter value that holds a colon or a closing parenthesis.
- A rule for one server whose name is also the start of another server's name (ADR 0064).
- A hook that changes the parameter: the rule is asked about the changed input.

## Scope

Owns: permissions/rules-parameters.
Touches shared: the reading of a rule, which 14 also checks.
Out of scope: rules on the parameters of built-in tools, a whole server's rules (delivered), and the tool servers themselves (F11).

## Open questions

None.
