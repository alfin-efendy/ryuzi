---
id: f04-provider-access-and-models/50
type: story
title: "The Stats tab shows the activity of past conversations"
status: ready-for-agent
blocked_by: [25]
covers: [R41]
areas: [usage/stats-data]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 50: The Stats tab shows the activity of past conversations

## Outcome

`/stats` shows how much the profile was used: an activity map, the totals, the streaks and the tokens of each Model, for all time and for the last 7 and 30 days. Demo path: seed a profile with Sessions of several days, open `/stats`, and read the totals.

## Why

25 covers the Stats tab with no conversation. After the first conversation Ryuzi would go on saying `Stats appear after your first conversation`, because nothing records or builds the tab with data. Spec: f04-provider-access-and-models R41.

Static reading of 2.1.337, which the recording confirms or corrects (`chunk-d1n3ca8w.js`): the tab has the parts `Overview` and `Models`, and the ranges `All time`, `Last 7 days` and `Last 30 days`. Overview shows an activity map, `Favorite model`, `Total tokens`, `Sessions`, `Longest session`, `Active days`, `Longest streak`, `Current streak`, `Most active day` and `Peak hour`. Models shows `Tokens per day`. The results are kept in `stats-cache.json` in the profile, and a key copies the tab as a picture.

The numbers of 2.1.337 are no target. It counted the tokens of a response two to three times, and it left out workflow agents and the start of a transcript over 100 MB. 2.1.354 counts each response once and includes both (changelog 2.1.354).

## Interfaces

Consumes (exists at this ticket's base):
- The cost lines of the Usage tab, as `tests/fixtures/settings/status-config-and-cost-120x40.json` records them (from 25), and the Stats tab in the panel's strip.
- The Session journals of the profile with the usage of each reply, the sub-agents' and workflow agents' included (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's Stats tab is recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, at 120x40, with a profile whose transcripts the case writes: Sessions on eight days over six weeks with a gap, two Models, a Session of several hours, a sub-agent, a workflow agent, and replies whose usage the case knows. The fixture holds both parts in each of the three ranges, the keys that switch them, the empty range, and the file that the reference keeps. Verify: manual: the new fixture tests/fixtures/settings/stats-tab-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the same Sessions in Ryuzi's journals, when `/stats` is opened, then the rows of `Overview` and `Models` equal the recording for each range. A Model is named by its ID (ADR 0001). Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given a reply of several content blocks, a reopened Session and a fork, then the tokens of each response count once. Verify: a test of the sums over journals that hold each of the three.
- [ ] AC4 Given sub-agents, workflow agents and a journal over 100 MB, then all of them count whole, and the tab opens with a loading row and without blocking the keys. Verify: a test with a generated journal of that size reads the totals and closes the tab while it loads.
- [ ] AC5 Given a second opening, then only new or changed journals are read again, and the totals equal a fresh reading. Given a kept file that is damaged or of another version, then it is built again. Verify: a test counts the journals that are read, and damages the file.
- [ ] AC6 Nothing of the tab is sent anywhere, and the kept file holds no prompt, no reply and no path. Given a Session without persistence, then it does not count. Verify: a test reads the file, and the mock Provider receives no request.
- [ ] AC7 The ledger row of R41 names the new tests as proof and has no gap but the plan usage of R52 and the copy as a picture. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), 120x40, observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. The sums are also tested in the engine, without a terminal.

## Edge cases to pin

- The bullet of each Model in the legend has the colour of its line in the chart. The reference mixed them up until 2.1.353 (its changelog), and Ryuzi does not copy that.
- Days and the peak hour follow the local time zone, as the recording's own zone shows.
- A Session of another Provider counts as any other. The map and the totals do not part the Providers.

## Scope

Owns: usage/stats-data.
Touches shared: the Stats tab of the Settings panel, and the reader of the Session journals (F06).
Out of scope: the copy of the tab as a picture, whose key the recording names and the ledger gap keeps; the Usage tab (25); the quota of an account (R52); and the vendor's own statistics of remote Sessions (ADR 0076).

## Hints (may be stale)

The tab's present text is in `apps/cli/src/adapters/input/tui/status.rs`. The lines about skills and plugins that the reference's file also holds (`Attribution builds up as you use Claude`) belong to the plugin panel's Stats view (f10-extensions-and-hooks/24).

## Open questions

None.
