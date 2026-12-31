---
id: ci-security-pipeline/09
type: story
title: "A pull request that adds a vulnerable dependency turns the Security Gate red"
status: done
blocked_by: [02, 06, 08]
covers: [R9, R10]
areas: [security/workflow, security/dependency-policy]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: "https://github.com/alfin-efendy/ryuzi/pull/230"
---

# 09: A pull request that adds a vulnerable dependency turns the Security Gate red

## Outcome

A pull request that brings in a vulnerable or yanked version, a licence outside the list or a source other than crates.io turns "Security Gate" red. A Saturday run finds advisories published since. Demo path: put an old version with an advisory into a lock file on a branch, open a draft pull request, and read which advisory the job names.

## Why

Vulnerable dependencies must be found before a merge, and later advisories must not turn unrelated pull requests red. Spec: ci-security-pipeline R9, R10, Policies in the repository.

## Interfaces

Consumes (exists at this ticket's base):
- `cargo deny check advisories` exits 0 for the root and for each of the six packages under `tools/`, with yanked versions denied (from 02)
- One function or command that gives the changed paths of a run, with the old and the new path of a moved file. When the commit to compare with is missing, is no ancestor or is all zeros, it says that every job has to run (from 06)
- The workflow file `.github/workflows/security.yml` with the job ids `classify`, `secrets` and `security-gate`; the last one is shown as "Security Gate" (from 08)
- One step that downloads a released program, compares its SHA-256 with the value kept in the workflow, and fails when they differ (from 08)
Produces (exact, because 10 and 13 build on it):
- The job id `dependencies` in `security.yml`, with its output of `classify`

## Acceptance criteria

- [ ] AC1 With `deny.toml`, cargo-deny 0.22.3 exits 0 for each of the seven manifests at this ticket's head. Verify: its output for each manifest.
- [ ] AC2 The job fails for each of these faults, planted one at a time: `serde_json` 1.0.154 in a lock file, `serde_core` 1.0.229 in a lock file, a dependency whose licence is not on the epic's list, and a dependency from a git address. Verify: the job's commands in a temporary clone, one run for each fault, with the line that names it.
- [ ] AC3 The unmaintained `paste` and the unsound `lru` 0.12.5 appear in the log as warnings, and the job stays green. Verify: the job's output at this ticket's head.
- [ ] AC4 Ryuzi's own crates, which have no licence field, do not fail the licence check. Verify: the same output.
- [ ] AC5 Given a pull request or a push that changes a `Cargo.toml`, a `Cargo.lock`, `deny.toml` or `security.yml`, at any depth, classify says `true` for `dependencies`. Given any other pull request or push, it says `false`. Verify: tests of the classify script, one for each file kind and one for another path.
- [ ] AC6 Given a Saturday run or a run started by hand, classify says `true` for `dependencies`. The same holds when the commit to compare with cannot be used. Verify: tests of the classify script.
- [ ] AC7 A fault in one manifest does not keep the others from being checked, so that one run names every fault. Verify: two faults planted in two manifests, and both in the output.

## Test seam

The commands of the `dependencies` job against temporary clones with one planted fault each, and the classify script.

## Edge cases to pin

- An accepted advisory in `deny.toml` holds its id, the reason and a date. None is accepted at this ticket's head unless an advisory without a fixed version appeared since 02.
- Two versions of one crate are a warning only.
- A crate with a choice of licences passes when one of them is on the list.
- The advisory database cannot be downloaded: the job fails.

## Scope

Owns: security/workflow, security/dependency-policy.
Touches shared: `security.yml` and the classify script.
Out of scope: updating dependencies (02, 12), and OSV-Scanner.

## Hints (may be stale)

cargo-deny takes its configuration as `--config` before `check`. The levels `-W unmaintained -W unsound` were tried and work. `lru` and `paste` show only with `unsound = "all"` and `unmaintained = "all"`.

## Open questions

None.
