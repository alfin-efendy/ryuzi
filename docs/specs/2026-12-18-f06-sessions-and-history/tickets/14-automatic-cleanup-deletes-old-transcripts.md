---
id: f06-sessions-and-history/14
type: story
title: "Automatic cleanup deletes old transcripts"
status: ready-for-agent
blocked_by: []
covers: [R26]
areas: [sessions/retention]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: Automatic cleanup deletes old transcripts

## Outcome

Transcripts older than `cleanupPeriodDays` (default 30, minimum 1) are deleted by a cleanup that runs in the background after start and records its last run in `.last-cleanup` in the profile folder. A print run can collect its own transcript locally when `RYUZI_TRANSCRIPT_LOCAL_GC` is set. Demo path: age three journals, start Ryuzi, wait for `.last-cleanup`, and see which journals remain.

## Why

Ryuzi accepts `cleanupPeriodDays` and deletes no transcript. Spec: f06-sessions-and-history R26.

Static reading of the reference, which the recordings confirm or correct:

- The cleanup starts 5 seconds after launch (chunk-a14k6j9k.js offset 15535, `Xpc=5000`). It is skipped when `.last-cleanup` is younger than 24 hours. After a run it writes the current time, as an ISO 8601 string, into `.last-cleanup` in the profile folder.
- The period is `cleanupPeriodDays` of the user's settings, a positive integer, 30 when absent (chunk-w5hzhzjk.js offset 212811). A settings value of 0 or a negative number is rejected by the settings schema.
- A launch without persistence (`--no-session-persistence`) skips the cleanup (chunk-zfd91rnv.js offset 7845, reason `diskless`).
- The cleanup is also skipped when the period that applies cannot be known: a settings file cannot be read or parsed, the settings have errors and one of them sets `cleanupPeriodDays`, or `--setting-sources` leaves out the user settings and no other source sets the key (the same place, `settings_unknowable`, `settings_invalid_key_set` and `user_source_disabled`). Without this rule a broken `settings.json` that says 365 days would lose transcripts at 30.
- The sweep of the reference removes many kinds of old files (chunk-zfd91rnv.js offset 49290). This ticket compares those that Ryuzi writes too: the Session journals, the folder that Ryuzi keeps beside a journal under the same Session ID, the Session's file backups in `file-history`, its task list in `tasks`, the debug logs, and `.last-cleanup`. Other files the recording shows deleted are not compared.
- `CLAUDE_CODE_TRANSCRIPT_LOCAL_GC` set to `true` or `keep` in a print run without a host (no `sdkUrl`, no `CLAUDE_CODE_REMOTE`) turns on the transcript store's own garbage collection (chunk-8wnzpmd9.js offset 18564 `Ya`, chunk-apeq4vjx.js offset 535926 `CYo`). By ADR 0004 the Ryuzi variable is `RYUZI_TRANSCRIPT_LOCAL_GC`. The store's size thresholds are 5242880 and 20971520 bytes in the same chunk.

## Interfaces

Consumes (exists at this ticket's base):
- The settings reader, which accepts `cleanupPeriodDays` and returns it (existing; Ryuzi reads no value from it for a cleanup).
- The profile's project folders, one journal per Session ID, and the folder kept beside a journal (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's cleanup is recorded as tests/fixtures/sessions/session-cleanup.json on a seeded profile whose journals have set ages, with `os.utime` in the harness case's `prepare`. The cases are (a) no setting, journals aged 10, 29 and 31 days; (b) `cleanupPeriodDays` set to 7 and to 1, with journals aged 6, 8 and 2 days; (c) a second launch within 24 hours of the first, with a newly aged journal; (d) `--no-session-persistence`; (e) a print run with `CLAUDE_CODE_TRANSCRIPT_LOCAL_GC` set to `true`, to `keep` and unset, on a journal larger than 21000000 bytes; (f) a user settings file that is no JSON, one with an invalid value for another key beside `cleanupPeriodDays` set to 365, and `--setting-sources project` with the key in the user settings only, each with journals aged 40 days; (g) an old and a young Session that each have file backups and a task list, beside an old debug log. The recording names the delay before `.last-cleanup` appears, the time written in it, the deleted and kept files, and the journal after case (e). Verify: manual: the fixture exists and `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given journals older and younger than the period, when Ryuzi starts and the delay of the recording has passed, then the old journals are deleted, the young ones are kept and `.last-cleanup` holds the time as recorded, for each of cases (a) to (d). A second launch within 24 hours leaves the aged journal in place. Verify: a test at the executable seam compares the profile tree with the fixture. The timestamp is compared by its form, not its value.
- [ ] AC3 Given the cases of (f), when Ryuzi starts and the delay has passed, then no journal is deleted and `.last-cleanup` is written or not as recorded. Given case (g), then the files of the old Session and the old log go or stay as recorded, and those of the young Session stay. Verify: a test at the executable seam compares the profile tree for each.
- [ ] AC4 Given a print run with `RYUZI_TRANSCRIPT_LOCAL_GC` set to `true`, to `keep` and unset, when the run ends, then its own transcript file is as tests/fixtures/sessions/session-cleanup.json records for case (e). If the recording shows no difference between the three cases, the test pins that no difference exists. Verify: a test at the executable seam compares the fixture.
- [ ] AC5 The ledger row of R26 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run and `index.md` committed. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status, the profile tree and the Session journal, against the mock Provider. Files that exist only while a run is going are observed and not compared (ADR 0015).

## Edge cases to pin

- A journal with an age exactly at the period: the recording decides.
- The running Session's own journal is never deleted. The reference touches its file once an hour while it runs (chunk-apeq4vjx.js offset 651357). This is static reading, since a recording would need more than an hour.

## Scope

Owns: sessions/retention.
Touches shared: the settings reader (F09), which already accepts `cleanupPeriodDays`.
Out of scope: `desktopSessionCleanupPeriodDays` (R27, deferred), the files of the reference's sweep that Ryuzi does not write, the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
