---
id: f10-extensions-and-hooks/25
type: story
title: "Bundled skills and managed skills load or are turned off"
status: draft
blocked_by: []
covers: [R42, R43]
areas: [skills/bundled-and-managed]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: Bundled skills and managed skills load or are turned off

## Outcome

The bundled skills are offered unless `disableBundledSkills` or `RYUZI_DISABLE_BUNDLED_SKILLS` turns them off, two variables turn off the two named bundled skills, and skills from managed settings load unless `RYUZI_DISABLE_POLICY_SKILLS` is set. Demo path: print a turn and read the Skill tool's listing.

## Why

Ryuzi ships no bundled skill and loads none from managed settings. Spec: f10-extensions-and-hooks R42, R43. The reference's variables are `CLAUDE_CODE_DISABLE_BUNDLED_SKILLS`, `CLAUDE_CODE_DISABLE_POLICY_SKILLS`, `CLAUDE_CODE_DISABLE_CLAUDE_API_SKILL` and `CLAUDE_CODE_DISABLE_CLAUDE_CODE_SKILL`. Ryuzi reads them under `RYUZI_` and never reads `CLAUDE_*` (ADR 0004). A recording sets the reference's name and a Ryuzi test sets Ryuzi's name.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for its bundled skills and for the skills of its managed folder is recorded as a fixture beside the existing ones: the default listing, `disableBundledSkills`, `CLAUDE_CODE_DISABLE_BUNDLED_SKILLS`, each of the two named variables, a skill in the managed folder, and `CLAUDE_CODE_DISABLE_POLICY_SKILLS`. The cases of the managed folder are taken in the container image of ADR 0078, because the pinned build always reads the system folder of its platform. The other cases are made through the stock harness under the rules of its `TASK-HEADER.md` (print mode, a loopback mock Provider, no sign-in). Verify: manual: the fixture exists, and the pull request names the image, the recording steps and the reference build used.
- [ ] AC2 Given no switch, then the names of the bundled skills in `system/init`'s `skills` and in the Skill tool's listing are the names of the set that the open question below fixes, in the recorded order. Each listing line's description and each skill's body are Ryuzi's own wording to the same behaviour, and a test compares the facts they carry and not their words (ADR 0025, ADR 0079). Verify: a test at AS1 compares the names and the facts against the fixture.
- [ ] AC3 Given `disableBundledSkills`, `RYUZI_DISABLE_BUNDLED_SKILLS` and each of the two named variables, then each turns off what it names. `disableBundledSkills` removes the bundled skills and workflows entirely, keeps the built-in slash commands typable but hidden from the Model, and leaves plugins, `.ryuzi/skills/` and `.ryuzi/commands/` alone (chunk-w5hzhzjk.js). Verify: a test per switch at AS1.
- [ ] AC4 Given a skill in Ryuzi's managed folder, then it loads, and `RYUZI_DISABLE_POLICY_SKILLS` stops it, as the AC1 recording shows. Verify: a test at AS1 inside the container image, with the skill in Ryuzi's own system folder.
- [ ] AC5 The ledger rows of R42, R43 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests. The managed-folder cases run inside the container image.

## Edge cases to pin

- The set that the open question fixes is read from 2.1.358, which adds `/eval-builder` (2.1.347, "beta on paid Claude plans"). When it is in the set, it is offered for every Provider.
- When `/code-review` is in the set, it is the one of 2.1.358 and not of 2.1.337. Its argument hint is `[--fix] [--comment] [<pr#>|<branch>|<path>] [--stack] [--max-findings <n>|all] [--include-nits] [--include-pre-existing]`. `--stack` reviews a branch with those it is stacked on and groups the findings by branch (2.1.352). Below the highest effort it hides minor findings and older bugs unless the two `--include` flags are given (2.1.348, 2.1.352). The entries name Opus 5.5 and Fable, and in Ryuzi the rule holds for every Model. A mistyped flag is named with the list of the valid ones (2.1.349). Without a target it reviews only the current branch of a stack (2.1.347). Findings about security or the repository's `REVIEW.md` have a label, and none is called important (2.1.347).
- A switch that names a bundled skill which Ryuzi does not ship changes nothing and gives no error.

## Scope

Owns: skills/bundled-and-managed.
Touches shared: none.
Out of scope: Reading managed settings in general (F09), the tool servers themselves (F11), and the vendor's catalog tools (F14).

## Open questions

- Which bundled skills does Ryuzi ship? The reference's default listing holds 17 bundled skills and workflows: `batch`, `claude-api`, `code-review`, `dataviz`, `debug`, `deep-research`, `doctor`, `fewer-permission-prompts`, `loop`, `plugin-authoring`, `run`, `run-skill-generator`, `security-review`, `simplify`, `update-config`, `verify` and `workflow-authoring` (`tests/fixtures/discovery/slash-menu-120x40.json`). Ryuzi ships none, and its menu tests leave them out. ADR 0046 says Ryuzi does not copy the comparator's bundled content. Each shipped skill needs its own text, and some name the vendor's product or hosted service, such as `claude-api`. A decision on the set, and on the Ryuzi names of the two variables for the `claude-api` and `claude-code` skills, is needed before this ticket is built.
- Waits for f09-settings-and-policy/26, which builds the container image and Ryuzi's managed settings reader and system folder. This ticket becomes ready-for-agent once 26 is done, with the image, the folder and the place of a managed skills folder added under Consumes.
