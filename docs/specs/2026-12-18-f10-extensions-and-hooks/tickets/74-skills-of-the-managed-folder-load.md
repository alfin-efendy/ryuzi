---
id: f10-extensions-and-hooks/74
type: story
title: "Skills of the managed folder load"
status: draft
blocked_by: []
covers: [R43]
areas: [skills/managed]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 74: Skills of the managed folder load

## Outcome

A skill that an administrator puts into Ryuzi's managed folder is offered in every workspace of the computer, unless `RYUZI_DISABLE_POLICY_SKILLS` turns these skills off. Demo path: in the container image, put a skill into the managed folder, start a print run and read the Skill tool's listing.

## Why

Nothing records skills of the managed folder, and Ryuzi loads none. Spec: f10-extensions-and-hooks R43. The reference reads them as the source `policySettings`, unless `CLAUDE_CODE_DISABLE_POLICY_SKILLS` is set (chunk-apeq4vjx.js).

## Interfaces

Consumes (exists at this ticket's base):
- The container image with both programs, and Ryuzi's system folder on Linux, built by f09-settings-and-policy/26 (not at this base).
- The discovery of skills in the profile and the workspace, and the Skill tool's listing (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded in the container image of ADR 0078, because the reference always reads the system folder of its platform. The cases are: a skill in `/etc/claude-code/.claude/skills`; the same with `CLAUDE_CODE_DISABLE_POLICY_SKILLS` set; one whose name the user, the project, a plugin or a bundled skill has too; one with an inline shell command while `disableSkillShellExecution` is `true`; and the row that `/skills` shows for it. Verify: manual: the new fixture tests/fixtures/extensions/managed-skills-print.json exists, and the pull request names the image, the recording steps and the reference build used.
- [ ] AC2 Given a skill in Ryuzi's system folder, in the place that stands for the reference's `.claude/skills` there, then it is in `system/init`, in the menu and in the Skill listing, and it loads, as recorded. Verify: a test at AS1 inside the container image.
- [ ] AC3 Given `RYUZI_DISABLE_POLICY_SKILLS`, then none of it is offered, and the other skills are as before. Verify: a test at AS1 inside the container image.
- [ ] AC4 Given a name that another source has too, then the one that the recording shows wins. Verify: a test at AS1 inside the container image for each source.
- [ ] AC5 The ledger row of R43 cites the new tests, and its gap names only the folder on Windows and macOS. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec inside the container image, observed through `system/init` and the requests.

## Scope

Owns: skills/managed.
Touches shared: the discovery of skills (one more folder).
Out of scope: reading managed settings (F09), the folder on Windows and macOS (product-parity/D35), and the bundled skills (25).

## Open questions

- This ticket waits for f09-settings-and-policy/26, which builds the container image and fixes Ryuzi's system folder.
