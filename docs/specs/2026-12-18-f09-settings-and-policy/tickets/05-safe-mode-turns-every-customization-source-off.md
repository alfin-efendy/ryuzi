---
id: f09-settings-and-policy/05
type: story
title: "--safe-mode turns every customization source off"
status: ready-for-agent
blocked_by: []
covers: [R7]
areas: [settings/safe-mode]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: --safe-mode turns every customization source off

## Outcome

`--safe-mode` and `RYUZI_SAFE_MODE` start a Session with every customization source turned off. Auth, model selection, the built-in tools and permissions work as usual. Demo path: run `ryuzi -p --safe-mode` in a workspace with project instructions, skills and hooks, and compare what the request carries and what runs with the recording.

## Why

Nothing records safe mode. Ryuzi shows `--safe-mode` in help only and reads no safe-mode variable. By ADR 0004, the reference's `CLAUDE_CODE_SAFE_MODE` is `RYUZI_SAFE_MODE`. Spec: f09-settings-and-policy R7.

By the option's help text (chunk-ht86dyvc.js: "Start with all customizations (CLAUDE.md, skills, installed plugins, hooks, MCP servers, custom commands and agents, output styles, workflows, custom themes, keybindings, and more) disabled"), the sources are those listed. The reference reads the option or the variable (chunk-71qygjwr.js: "Ie(process.env.CLAUDE_CODE_SAFE_MODE)||Wkn("--safe-mode")"). The recording decides which values of the variable count.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Fixtures record the reference's safe mode, through the stock harness (print mode and a terminal, against the scripted mock Provider on loopback, with a dummy key, no sign-in and nothing read under the user's home). The cases are the option, and the variable with the values `1`, `true`, `0` and an empty value. For each customization source that the workspace and the profile seed (an instruction file, a skill, a hook that writes a marker file, a tool server in `.mcp.json`, a custom command, an agent file, an output style and a plugin), each case records what the request carries, what runs and what the shell lists, with the mode on and off. The harness sets `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1`, so the instruction-file cases unset it through the case's `unset` key. The cases in which the reference starts a shell (the hook) run in the harness's lane for such cases, outside its sandbox. The plugin is a local folder, because the harness contacts no other host. Verify: manual: the fixtures exist in `tests/fixtures/settings/`, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--safe-mode`, when a print run starts in a workspace with the customizations of AC1, then each source that the recording shows turned off is turned off: the request holds none of the facts it would carry (such as the instruction file's text, the skill's name and the agent file's name), no hook runs, no tool server of the project starts, and the model, the credential and the built-in tools are those of a run without the option. Verify: a test at the print seam compares the fixtures. It compares those facts and what ran, not the words of the prose that Ryuzi sends (ADR 0025, ADR 0079).
- [ ] AC3 Given `RYUZI_SAFE_MODE` with a value that the recording shows to count, then the run behaves as with the option, and a value that does not count leaves it off. Verify: a test at the print seam compares the fixtures.
- [ ] AC4 Given `--safe-mode`, when the shell starts, then the sources turned off in AC2 are off in the shell, as the recording shows. Verify: a test at the shell seam compares the fixtures.
- [ ] AC5 The ledger row of R7 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Scope

Owns: settings/safe-mode.
Touches shared: none.
Out of scope: The sources themselves (F07, F10). A source that Ryuzi does not have at this ticket's base is turned off by the ticket that builds it. The clause that managed settings still apply with safe mode: Ryuzi has no managed source before ticket 26, and 26 records and compares that case.

## Open questions

None.
