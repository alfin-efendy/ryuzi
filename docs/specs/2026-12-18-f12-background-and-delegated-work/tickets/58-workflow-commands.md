---
id: f12-background-and-delegated-work/58
type: story
title: "Expand named workflow commands into prompts"
status: ready-for-agent
blocked_by: [45, 53]
covers: [R80]
areas: [workflow-commands]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 58: Expand named workflow commands into prompts

## Outcome

The user can find and submit a named workflow in the shell. Demo path: enter a custom workflow command with arguments and inspect the next request before the Model calls Workflow.

## Why

The same resolved definitions must drive discovery and invocation. Spec: f12-background-and-delegated-work R80.

## Interfaces

Consumes (exists at this ticket's base):
- `trusted workflow lookup by name and one level of inline child invocation` (from 45)
- `the shell offers Workflow and presents its approval and completion` (from 53)
Produces (exact, because later tickets and the ledger build on it):
- `named workflow prompt commands with per-definition Model selection`

## Acceptance criteria

- [ ] AC1 Map available custom and built-in definitions to prompt commands of kind `workflow` (`chunk-g2z69syr.js`, `getWorkflowCommands` and `m`). Use 45’s winning definition once. Honour the workflow gate (`chunk-g2z69syr.js`, `v`) when 31 is present. Otherwise leave disabled discovery in R80’s gap. Verify: record a custom command, an invalid header and a duplicate name at AS2. Compare tag, description, wrapping and progress on conhost. Record discovery with workflows disabled as well. Test a built-in stand-in against the `[dynamic workflow]` tag and continuation column in `tests/fixtures/discovery/slash-menu-120x40.json`, `menu.entries` for `/deep-research`. Ticket 55 supplies the real entry.
- [ ] AC2 On submission expand in Ryuzi’s words. Ask the Model to run the named workflow. Include its description, when-to-use guidance and ordered phase titles and details when present. Supply the Workflow invocation with `name` and the trimmed string `args`. Omit `args` when empty. When `getPromptForCommand` applies its skill hint, cover the prerequisite for writing or changing scripts. Verify: AS2 and AS3 compare facts with and without optional metadata, whitespace-only input and quoted arguments. No Provider request on menu navigation (ADR 0007). With a text reply no Task starts. With a scripted Workflow call compare normal approval and completion.
- [ ] AC3 Apply `disableModelInvocation` separately from user submission. Verify: record Model selection through Skill for a custom command with no disabling flag (`chunk-bf3xwe2e.js`, `E$r`) and compare availability, expansion or refusal and the following request. Test a disabled built-in with a stub. Record an explicit Workflow call separately to prove 45’s permission rules still apply.
- [ ] AC4 Keep R80 partial with fixtures and tests for 58. Name missing plugin definitions (F10), any unavailable skill guidance, F02 actions and 55’s pending built-in replay. Verify: regenerate the index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079).

Prepare trusted `.claude/workflows` files for the reference and `.ryuzi/workflows` for Ryuzi. Record terminal submissions and print tool calls in separate cases. Use marker results and compare only the prompted facts (`chunk-g2z69syr.js`, `m`).

## Scope

Owns: workflow-commands.
Touches shared: shell command discovery and prompt submission.
Out of scope: plugin contributions (F10), keybinding actions (F02) and the bundled script (55).

## Open questions

None.
