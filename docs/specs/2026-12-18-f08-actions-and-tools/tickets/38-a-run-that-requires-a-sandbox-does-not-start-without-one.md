---
id: f08-actions-and-tools/38
type: story
title: "A run that requires a sandbox does not start without one"
status: ready-for-agent
blocked_by: []
covers: [R46]
areas: [sandbox/required]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: A run that requires a sandbox does not start without one

## Outcome

With `sandbox.enabled` and `sandbox.failIfUnavailable` true, a run ends at the start where no sandbox can confine its commands. With `failIfUnavailable` off it goes on and says that commands run without a sandbox. Demo path: put both keys in the user settings and run `ryuzi -p "Hi"`.

## Why

Ryuzi accepts both keys and ignores them (`crates/ryuzi-engine/src/adapters/output/settings.rs` lists `sandbox` among the known keys), so commands run unconfined for a user who made the sandbox a condition. This needs no sandbox, so it does not wait for ticket 19. Spec: f08-actions-and-tools R46.

Static reading of 2.1.337, which the recording confirms or corrects (`chunk-jweyq8hm.js`, `chunk-7efwbsvy.js`, `chunk-1p5983y6.js`): on Windows with the vendor's gate off, which is every ordinary user's case, the run ends with exit 1 and two lines, `Error: sandbox required but unavailable: <reason>` and `Refusing to start without a working sandbox (see sandbox.failIfUnavailable).` A stream-json run also writes a result record with the reason `sandbox_required_unavailable`. Without `failIfUnavailable` a warning is shown and commands run unsandboxed (`chunk-w5hzhzjk.js`, the description of the key).

## Interfaces

Consumes (exists at this ticket's base):
- The settings sources and their precedence, and the start of a print run and of the shell (existing).
Produces:
- Nothing that another ticket builds on. 19 keeps this answer for a computer where its sandbox cannot start.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/settings/sandbox-required-print.json and its form at 120x40, with the gate variable `CLAUDE_CODE_NANKEEN_KESTREL` unset. `sandbox.enabled` is true and false, with `failIfUnavailable` unset, false and true, in the user file, in the project file and in `--settings`; the output formats are text, json and stream-json. Each case records stdout, stderr, the exit status, the requests, the files left and, in the shell, the grid. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given a run that requires a sandbox, when it starts in print mode or in the shell, then it ends with exit 1 and the two recorded lines, sends no request and runs no hook and no command. The reason in the first line is Ryuzi's own, because the recorded one names a switch of the vendor ([ADR 0022](../../../adr/0022-substitute-hosted-service-spans-in-hidden-option-messages.md)). Verify: a test at each seam compares the fixture.
- [ ] AC3 Given stream-json and json output, then the result record equals the recording. Verify: a test at the print seam.
- [ ] AC4 Given `sandbox.enabled` true without `failIfUnavailable`, then the run goes on, and the warning stands where the recording has it. Verify: a test at each seam compares the fixture.
- [ ] AC5 Given `sandbox.enabled` false or unset, then nothing changes. Verify: a test at the print seam.
- [ ] AC6 The ledger row of R46 cites the new tests and no longer names this part in its gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, and the shell in a pseudo-console at 120x40 with keys in, and the cell grid, the requests and the Session journal out.

## Edge cases to pin

- An invalid value in a managed `sandbox` object can stop the start since 2.1.345. Ryuzi has no managed source before f09-settings-and-policy/26, so 19 holds that case.

## Scope

Owns: sandbox/required.
Touches shared: the start of a print run and of the shell.
Out of scope: confining a command (19), `/sandbox` and the subcommands (20), and the exception for the vendor's cloud sessions.

## Open questions

None.
