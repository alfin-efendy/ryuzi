---
id: f10-extensions-and-hooks/24
type: story
title: "/skill-doctor shows unused skills"
status: ready-for-agent
blocked_by: [40]
covers: [R41]
areas: [skills/doctor]
size: M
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

Nothing records `/skill-doctor`, and Ryuzi lists the name as not available (ADR 0038). The reference's command reads only this machine's sessions, so it serves no hosted service, and ADR 0038 (amended 2027-01-01) takes the name off its list once this ticket delivers it. Spec: f10-extensions-and-hooks R41.

Static reading of the reference, which the recording confirms or corrects:

- The command is there when the vendor's flag or the variable `CLAUDE_CODE_LANTERN_PRISM` turns it on (chunk-6z5pm8e4.js, `C7`).
- In the shell it has no screen of its own. It opens the `/plugin` panel on a fifth view, Stats, under the line `/skill-doctor moved. Skill usage and context costs are in this Stats tab.` (chunk-fcskcxbk.js, chunk-z1mp3hbr.js). Ryuzi's panel has no Stats view, so this ticket builds it.
- Print mode has a form of its own that writes its result as text (chunk-apeq4vjx.js).

Ryuzi has no flag and needs no variable for it: the command is always there.

## Interfaces

Consumes (exists at this ticket's base):
- The `/plugin` panel with its Discover, Installed, Marketplaces and Errors views (existing). Ticket 40 brings its screens in line with the recordings first, so that the new view is added to them once.
- The Session journals of the profile, which hold the skills each Session used (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `/skill-doctor` is recorded as a fixture beside the existing ones, in the shell and as `-p "/skill-doctor"`, through the stock harness under the rules of its `TASK-HEADER.md`, with `CLAUDE_CODE_LANTERN_PRISM=1`. It covers a session with no skill, a session in which one of three skills was used, a plugin skill, and sessions of the last seven days in the profile that give the usage counts and the last-used times. When the command is refused while `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` is set (`tests/fixtures/discovery/slash-args-row-120x40.json`, launch 4), the case runs without it and with every connection held on loopback, and the fixture says so. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given loaded skills of which some are unused, when `/skill-doctor` runs in the shell, then the `/plugin` panel opens on its Stats view and the screen equals the recording. The names, the counts, the table columns and the one-line texts are compared word for word, with `.claude/skills` read as `.ryuzi/skills` (ADR 0005). The lines about skills synced from claude.ai have no counterpart (R70 is deferred). Given `/plugin`, then the same view is reached with the panel's keys. Verify: a test at AS2 compares the fixture.
- [ ] AC3 Given the same sessions, when `-p "/skill-doctor"` runs, then stdout and the exit status equal the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC4 `/skill-doctor` is no longer refused with `/skill-doctor is not available in Ryuzi.`, and it is not in the list of unavailable names of ADR 0038. Verify: a test at AS2 and a check of that list in the command table.
- [ ] AC5 The ledger row of R41 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 on conhost, as the root spec defines it, and AS1 for the print form.

## Scope

Owns: skills/doctor, with the Stats view of the plugin panel.
Touches shared: the command table's list of unavailable names (one entry removed) and the plugin panel (one view added).
Out of scope: The skills panel (23), the panel's other views (40), and skills synced from a vendor account (F14, R70).

## Open questions

None.
