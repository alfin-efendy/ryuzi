---
id: f04-provider-access-and-models/51
type: story
title: "A Model near its end shows its retirement warning"
status: ready-for-agent
blocked_by: []
covers: [R72]
areas: [selection/retirement-warning]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 51: A Model near its end shows its retirement warning

## Outcome

A user who selects a Model that will be retired, or was, reads the date and the advice to switch. Demo path: run `/model claude-opus-4-1` and read the row with `⚠`.

## Why

The reference warns with `⚠ <Model> will be retired on <date>. Consider switching to a newer model.` and `was retired on` (`chunk-48dbct1s.js`, `utl`), and 2.1.353 adds Claude Opus 4.1 with its dates on two platforms (changelog 2.1.353). No document of F04 held it before. Spec: f04-provider-access-and-models R72.

No Provider's listing gives the date, so it comes from a table in the Anthropic Provider, beside the windows, the output limits and the effort levels that it already knows of its own Models (`compaction_limits`, `default_output_tokens`, ADR 0034, ADR 0099). The table names no Model that the user did not name, and it changes no request, so it does not touch the rule against invented Models (ADR 0001).

## Interfaces

Consumes (exists at this ticket's base):
- The start rows of the shell, the result row of `/model` and stderr of print mode (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's warning is recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`: the shell's start at 120x40 with `--model`, `/model <id>`, the picker, and `-p --model`, for a Model with a date ahead, for one whose date has passed, and for one without a date. The fixture holds the texts, the stream, the places where the warning is drawn, and how often. Verify: manual: the new fixture tests/fixtures/selection/retirement-warning-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given an Anthropic Model in the table, when it is selected in each of these ways, then the warning equals the recording in its text and place, with the Model named as the recording names it. Verify: a test at the terminal seam and one at the executable seam compare the fixture, with a clock the test sets before and after the date.
- [ ] AC3 Given a dated form of the ID, then the warning is the same. Given any other Model, a Model of another Provider with the same ID, or a Combo, then there is none. Verify: a unit test of the table's lookup.
- [ ] AC4 Given the warning, then the request carries the ID unchanged, the exit status is that of the run without it, and stdout holds none of it. Verify: the print-mode test of AC2.
- [ ] AC5 Each entry of the table holds a Model ID, its retirement date, the address of the vendor's page that gives the date, and the day on which it was read. Verify: a unit test reads every entry and fails on one that lacks a member or whose date is no calendar day.
- [ ] AC6 The ledger row of R72 names the new tests as proof and has no gap but the dates of the cloud platforms (10). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), 120x40, observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. Print mode is observed at AS1.

## Scope

Owns: selection/retirement-warning.
Touches shared: the Anthropic Provider's knowledge of its Models (one table).
Out of scope: moving an old Model to a newer one (19), the dates on the cloud platforms (10), and the warning about an unknown Model (17).

## Hints (may be stale)

The dates for Anthropic's own API are on the vendor's page of Model deprecations. Take them from there on the day of the change, and not from the changelog, which gives those of Bedrock and Vertex only.

## Open questions

None.
