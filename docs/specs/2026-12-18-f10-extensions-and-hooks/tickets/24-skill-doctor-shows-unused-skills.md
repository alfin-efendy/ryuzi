---
id: f10-extensions-and-hooks/24
type: story
title: "/skill-doctor shows unused skills"
status: draft
blocked_by: []
covers: [R41]
areas: [skills/doctor]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: /skill-doctor shows unused skills

## Outcome

`/skill-doctor` shows which loaded skills are unused and cost context. Demo path: open the shell with three skills, use one and run `/skill-doctor`.

## Why

Nothing records `/skill-doctor`, and Ryuzi lists the name as not available (ADR 0038). Spec: f10-extensions-and-hooks R41.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `/skill-doctor` is recorded as a fixture beside the existing ones, in the shell and as `-p "/skill-doctor"`. The reference defines the command twice (chunk-apeq4vjx.js): an interactive form and a print form that is enabled only in print mode. The recording is made through the stock harness under the rules of its `TASK-HEADER.md`, with `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` unset, because the reference refuses the command while it is set (`tests/fixtures/discovery/slash-args-row-120x40.json`, launch 4), and with every connection held on loopback. It covers a session with no skill, a session in which one of three skills was used, a plugin skill, and sessions of the last seven days in the profile that give the usage counts and the last-used times. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given loaded skills of which some are unused, when `/skill-doctor` runs in the shell, then the screen equals the recording. The names, the counts, the table columns and the one-line texts are compared word for word, with `.claude/skills` read as `.ryuzi/skills` (ADR 0005). The lines about skills synced from claude.ai have no counterpart (R70 is deferred). Verify: a test at AS2 compares the fixture.
- [ ] AC3 Given the same sessions, when `-p "/skill-doctor"` runs, then stdout and the exit status equal the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC4 `/skill-doctor` is no longer refused with `/skill-doctor is not available in Ryuzi.`, and it is not in the list of unavailable names of ADR 0038. Verify: a test at AS2 and a check of that list in the command table.
- [ ] AC5 The ledger row of R41 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 on conhost, as the root spec defines it, and AS1 for the print form.

## Scope

Owns: skills/doctor.
Touches shared: the command table's list of unavailable names (one entry removed).
Out of scope: The skills panel (23), and skills synced from a vendor account (F14, R70).

## Open questions

- ADR 0038 (its owner edit of 2026-12-12) lists `/skill-doctor` among the 27 names that show `/<name> is not available in Ryuzi.`, and says a name leaves the list only when a ticket delivers a working local counterpart under that ticket's own ruling. The reference's command reads only this machine's sessions, so it serves no hosted service. The ADR needs an amendment that takes the name off its list before this ticket is built.
- Whether the reference's command can be recorded at all with every connection on loopback: it must run with `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` unset, and no recording has been made that way.
