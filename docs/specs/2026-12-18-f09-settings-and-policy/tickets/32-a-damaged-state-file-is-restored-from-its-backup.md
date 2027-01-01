---
id: f09-settings-and-policy/32
type: story
title: "A damaged state file ends a print run, or is restored from its backup"
status: ready-for-agent
blocked_by: []
covers: [R50]
areas: [settings/state-backup]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: A damaged state file ends a print run, or is restored from its backup

## Outcome

A global state file that is not valid JSON ends a print run with a text that names the file. With `RYUZI_RESTORE_CONFIG_FROM_BACKUP` set, the run restores the newest good backup and goes on. Demo path: cut `.ryuzi.json` in half, run `ryuzi -p "Hi"` with and without the variable.

## Why

2.1.348 added `CLAUDE_CODE_RESTORE_CONFIG_FROM_BACKUP`: with it set, `claude -p` restores a damaged state file "from its newest good backup instead of exiting". Ryuzi reads a damaged file as no file in print mode (`GlobalState::read` in `crates/ryuzi-engine/src/adapters/output/profile.rs`), so a folder the user trusted counts as untrusted and nobody is told. It makes one backup only, at the first start (`back_up` in the same file), so there is no newer one to restore. Spec: f09-settings-and-policy R50.

2.1.340 mended a crash when the state file held an invalid value. Ryuzi looks at each value by itself and replaces a `projects` member of another type, so the new tests pin that it does not end. 2.1.339 mended the file being replaced with defaults when it could not be read, such as a file that a cloud drive keeps online only. Ryuzi writes nothing when the read fails; a test pins that too.

The name, by [ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md): `RYUZI_RESTORE_CONFIG_FROM_BACKUP`. Ryuzi never reads the `CLAUDE_` name.

## Interfaces

Consumes (exists at this ticket's base):
- The state file's locked update, its replacement through a file beside it, and the `backups` folder (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/settings/damaged-state-file-print.json and its form at 120x40. The state file is cut in half, empty, an array, and valid with `projects` set to a number; the `backups` folder holds none, one good, and a newer damaged one beside an older good one; the variable is unset, `1` and `0`. One case lets an ordinary run write the state file three times and lists the backups that it leaves. Each case records stdout, stderr, the exit status, the requests and every file of the profile. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given a damaged state file and no variable, then a print run ends as recorded, with a text that names `.ryuzi.json` and the variable's Ryuzi name, and the file is unchanged. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given the variable and a good backup, then the newest good one takes the file's place, the damaged file is kept where the recording keeps it, and the run goes on with the trust that the backup holds. Given no good backup, then the run ends as recorded. Verify: a test at the print seam compares the files.
- [ ] AC4 Given an ordinary write of the state file, then Ryuzi leaves a backup when the recording does and keeps as many. Verify: a test of the profile adapter.
- [ ] AC5 Given a damaged state file, then the shell starts or ends as recorded and never writes over the file without saying so. Verify: a test at the shell seam.
- [ ] AC6 Given a state file whose values have another type, or one that the system refuses to read, then no run panics and the file keeps its bytes. Verify: a test of the profile adapter for each.
- [ ] AC7 The ledger row of R50 has the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out. The backups are read after the run (AS4).

## Edge cases to pin

- Two runs that restore at the same moment: the lock of the state file decides, and both go on.

## Scope

Owns: settings/state-backup.
Touches shared: the state file's update function, which 19 and 25 also change.
Out of scope: a damaged settings file (07, 08), the wait for the lock (25) and the credential store (F04).

## Open questions

None.
