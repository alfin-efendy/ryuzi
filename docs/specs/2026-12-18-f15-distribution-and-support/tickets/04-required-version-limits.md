---
id: f15-distribution-and-support/04
type: story
title: "Managed version limits stop the start of a version outside the range"
status: draft
blocked_by: []
covers: [R17]
areas: [settings/version-limits]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: Managed version limits stop the start of a version outside the range

## Outcome

With `requiredMinimumVersion` or `requiredMaximumVersion` in the managed settings file of Ryuzi's own system folder, a Ryuzi outside the range stops with the reference's message under Ryuzi's name and starts no Session. `update`, `install` and `doctor` still run. A limit that is not a valid version, and a limit in a user, project, local or `--settings` source, is ignored. Demo path: in the container image of f09-settings-and-policy/26, write `/etc/ryuzi/managed-settings.json` with a minimum above the running version and run `ryuzi`.

## Why

R17 is `unmeasured`: Ryuzi accepts both keys as known setting keys and acts on neither. Spec: f15-distribution-and-support R17. The reference reads the limits from its policy source only (`chunk-0ky9nj1r.js`: `fe("policySettings")`). Managed settings are measured in a disposable Docker container, because the pinned build reads only the system folder of its platform and the harness on this machine cannot write it (ADR 0078, product-parity/D35).

## Interfaces

Consumes (exists at this ticket's base):
- The container image built from tools/managed-settings-container, with the reference's Linux build 2.1.358, Ryuzi's Linux build and the mock Provider, and Ryuzi's reader of `managed-settings.json` and `managed-settings.d` in `/etc/ryuzi` on Linux. Both are built by f09-settings-and-policy/26, a ticket of another spec. This spec cannot hold an edge to it, so that ticket has landed before this one starts.
- The code and tests of the executable as they stand (existing). The known keys are in `crates/ryuzi-engine/src/adapters/output/settings.rs`.

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the container image, when the reference's Linux build 2.1.358 starts in print mode with `/etc/claude-code/managed-settings.json` that holds a limit, then its stdout, stderr, exit status and the number of requests that reach the mock Provider are recorded as a fixture under `tests/fixtures/settings/`, with the spans that name the product marked. The limits are chosen against 2.1.358: a minimum of `2.1.359`, of `2.1.358` and of `2.1.357`; a maximum of `2.1.357`, of `2.1.358` and of `2.1.359`; a minimum of `3.0.0` with a maximum of `1.0.0`; the values `abc`, `2.1` and `v2.1.359`; and the same minimum of `2.1.359` in a user file, a project file, a local file and `--settings`. Each case runs with no subcommand and with `--version`, `--help`, `doctor`, `update` and `install`. Verify: manual: the fixtures exist, and the pull request names the image, the recording steps, the reference build and the checksum of its package.
- [ ] AC2 Given `/etc/ryuzi/managed-settings.json` with `requiredMinimumVersion` above Ryuzi's version, or `requiredMaximumVersion` below it, when `ryuzi` starts in print mode in the container, then it prints the recorded message on the recorded stream and exits with the recorded status, and no request reaches the mock Provider and no Session file is written. The message is the reference's with `Claude Code` replaced by `Ryuzi`, `claude update` by `ryuzi update` and `claude install <version>` by `ryuzi install <version>` (ADR 0003, ADR 0004), and with Ryuzi's own version and the limit as written. Verify: a test at the executable seam inside the container compares the fixture.
- [ ] AC3 Given the same managed settings, when `ryuzi doctor`, `ryuzi update` or `ryuzi install` runs, then each prints its own answer and not the message, and `--version` and `--help` behave as the fixture records. Verify: a test at the executable seam inside the container.
- [ ] AC4 Given a limit that is not a valid version, or a limit in a user, project, local or `--settings` source, when Ryuzi starts, then the limit is ignored as the fixture shows. Verify: a test for each case at the executable seam inside the container.
- [ ] AC5 Given a limit equal to Ryuzi's version, then Ryuzi starts. Given a minimum above and a maximum below, so that the range is empty, then the minimum's message is printed, because the reference checks the minimum first (`chunk-0ky9nj1r.js`). Verify: two tests at the executable seam inside the container.
- [ ] AC6 The ledger row of R17 is `partial` with the new tests and fixtures as proof. Its gap names Windows and macOS, where Ryuzi reads no managed file until an ADR fixes the folders and a disposable Windows machine measures them (f09-settings-and-policy R27, ADR 0078). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec, run inside the container image: print runs with pipes and a fresh profile, observed through stdout, stderr, the exit status, the mock Provider's request count and the files left on disk. Ryuzi's Linux build is only the harness of these comparisons (product-parity/D16).

## Edge cases to pin

- A limit equal to the running version, and the empty range.
- A version string with a `v` prefix or with two parts only: the recording says whether it is valid.
- The message names the limit as written in the file.
- A running version that is no valid version, as a development build can have: the reference skips both checks (`chunk-0ky9nj1r.js`, `l`), and so does Ryuzi. A unit test holds this.
- The message is shown to the user and is not sent to a Provider, so ADR 0025's own-wording rule does not apply and the words are compared as recorded.

## Scope

Owns: settings/version-limits.
Touches shared: the start path of the executable, `crates/ryuzi-engine/src/adapters/output/settings.rs`.
Out of scope: managed settings as a source and the container image (F09), the updater (R15), the interactive shell's start (the container has no terminal harness; the reference runs the same check before every action, `chunk-ht86dyvc.js`).

## Hints (may be stale)

The reference evidence is `chunk-0ky9nj1r.js` (function `l`: the minimum is checked first, and `update`, `install` and `doctor` are the top-level commands that skip the check) and `chunk-ht86dyvc.js` (the check before the action). A limit that is not a valid version is only logged and then ignored.

## Open questions

- Waits for f09-settings-and-policy/26, which builds the container image and Ryuzi's reader of managed settings. The ticket set cannot hold an edge to another spec. This ticket becomes `ready-for-agent` once 26 is done. What the ledger says until Windows and macOS have a managed file is settled in AC6.
