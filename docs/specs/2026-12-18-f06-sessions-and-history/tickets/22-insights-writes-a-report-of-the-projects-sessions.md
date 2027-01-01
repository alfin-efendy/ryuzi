---
id: f06-sessions-and-history/22
type: story
title: "/insights writes a report of the project's Sessions"
status: ready-for-agent
blocked_by: []
covers: [R38]
areas: [sessions/insights]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: /insights writes a report of the project's Sessions

## Outcome

`/insights` analyses the project's Sessions with the Active Model's Provider, writes its report file and lets the Model show the result. Demo path: run it in a project with two seeded Sessions and compare with the fixture.

## Why

Nothing records `/insights`, and Ryuzi lists the command and does nothing on Enter. Spec: f06-sessions-and-history R38. This is the part of ticket 16 that needs a request per Session, a report file and a command expansion of its own.

Static reading of the reference, which the recording confirms or corrects: `/insights` is a command that expands to a prompt. Before it does, it analyses every qualifying Session of the project with helper requests, writes an HTML report file, and builds the text the Model must repeat (chunk-dndtmzbf.js offset 116856). With no qualifying Session the text is `There's nothing to report yet (<n> session(s) found).` and `/insights needs a session with at least two of your messages, lasting about a minute or more.`

Three parts of the reference have no counterpart:

- It sends the content of every qualifying Session. Ryuzi sends only Sessions whose history may go to the Active Model's Provider, because history reaches a different Provider only after consent (ADR 0075). It counts the others as left out, in the sentence that the reference uses for Sessions it could not include.
- It recommends auto mode, which Ryuzi does not offer (ADR 0025).
- It can add statistics of remote Sessions, which are hosted (ADR 0076).

## Interfaces

Consumes (exists at this ticket's base):
- The command menu row for `/insights`, which does nothing on Enter (existing).
- The helper request path to the Active Model's Provider and its configured helper Model (existing, ADR 0007, ADR 0036) and the consent check before a request that carries history (existing, ADR 0075).
- The project's Session journals and the Provider each Turn of them used (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `/insights` is recorded as tests/fixtures/sessions/insights-120x40.json, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, with no qualifying Session, with two seeded Sessions, and with two seeded Sessions beside one that is too short. Each case names the requests that the mock receives, the rows on screen, the files written with their sections, and the text that the command expands to. Verify: manual: the fixture exists and `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given Sessions in the project that used the Active Model's Provider, when `/insights` runs, then the requests that the mock receives, as their count and the facts each carries, the file written and the text that the command expands to equal tests/fixtures/sessions/insights-120x40.json, and the Model's reply is shown as a Turn. The prompts are Ryuzi's own wording and are compared by their facts (ADR 0025, ADR 0079). Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given no qualifying Session, then the command expands to the two sentences above, no helper request is sent and no file is written. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 Given a Session of the project that used another Provider, when `/insights` runs, then nothing of that Session is in any request, and the report and the text count it as left out. Verify: a test at the shell seam with two mock Providers reads every request.
- [ ] AC5 The report holds no recommendation of auto mode and no statistics of remote Sessions, and it loads nothing from the network when it is opened. Verify: a test reads the report file for both and for any address outside the file itself.
- [ ] AC6 The ledger row of R38 in `ledger.md` has the state `delivered` with the new tests as proof, and its text names the three deliberate differences. `make docs-index` has been run and `index.md` committed. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid, the report file and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/insights.
Touches shared: the helper request path (F05).
Out of scope: `/recap` and the away recap (16), and the usage statistics of `/usage` and its alias `/stats` (F04).

## Open questions

None.
