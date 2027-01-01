---
id: f08-actions-and-tools/38
type: story
title: "A run that requires a sandbox does not start without one"
status: ready-for-agent
blocked_by: []
covers: [R46]
areas: [sandbox/required]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: A run that requires a sandbox does not start without one

## Outcome

With `sandbox.enabled` and `sandbox.failIfUnavailable` true, a run ends at the start, because Ryuzi has no sandbox that can confine its commands. With `failIfUnavailable` off it goes on and says that commands run without a sandbox. Demo path: put both keys in the user settings and run `ryuzi -p "Hi"`.

## Why

Ryuzi accepts both keys and ignores them (`crates/ryuzi-engine/src/adapters/output/settings.rs` lists `sandbox` among the known keys), so commands run unconfined for a user who made the sandbox a condition. The real sandbox waits until after the first release (product-parity/D52). Until then a setting that asks for one must not pass in silence. Ticket 41 holds the commands, the tool input and the other keys, and 42 the managed settings. Spec: f08-actions-and-tools R46.

Static reading of 2.1.337, which the recording confirms or corrects. The strings of 2.1.358 hold the same texts.

- A run that requires a sandbox ends with exit 1 and two lines on stderr, `Error: sandbox required but unavailable: <reason>` and `  Refusing to start without a working sandbox (see sandbox.failIfUnavailable).` This holds for print mode (`chunk-jweyq8hm.js`), the shell (`chunk-7efwbsvy.js`) and `mcp serve` (`chunk-3ex2y680.js`). A stream-json run also writes a result record with the reason `sandbox_required_unavailable` and the message `Sandbox required but unavailable: <reason>. Set sandbox.failIfUnavailable=false to allow unsandboxed execution.`
- A run that only asks for one goes on. Print mode and `mcp serve` write `⚠ Sandbox disabled: <reason>` and `  Commands will run WITHOUT sandboxing. Network and filesystem restrictions will NOT be enforced.` on stderr. The shell writes `sandbox disabled: <reason>` to the debug log alone, and `/status` lists `Sandbox not running: <reason>` under its diagnostics (`chunk-r6yvf9ss.js`, `ae`).
- The reason on Windows, where the vendor's switch is off for every ordinary user: `sandbox is enabled but the Windows sandbox is not active on this session (feature gate off)` (`chunk-1p5983y6.js`, `xw`).
- Settings given with `--settings` whose `sandbox` object turns the sandbox on and fails the schema also stop the run, unless they allow commands outside the sandbox (`chunk-1p5983y6.js`, `EI`).

## Interfaces

Consumes (exists at this ticket's base):
- The settings sources and their precedence, the start of a print run, of the shell and of `mcp serve`, and the System diagnostics of the Status tab (existing).
Produces (exact, because 41 and 42 build on it):
- `the reason why no sandbox is there, as one text, and the check whether the settings in effect require one`

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/settings/sandbox-required-print.json and its form at 120x40, with `CLAUDE_CODE_NANKEEN_KESTREL` unset. `sandbox.enabled` is true and false, with `failIfUnavailable` unset, false and true, in the user file, in the project file, in the local file over a user file that says the opposite, and in `--settings`; one more `--settings` has `sandbox.enabled` true beside a wrong type. The output formats are text, json and stream-json, and `mcp serve` is run once with a sandbox required and once with one asked for. Each case records stdout, stderr, the exit status, the requests and the files left; the shell's cases also record the grid, the debug log's line and the Status tab. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given settings that require a sandbox, when a print run, the shell or `mcp serve` starts, then it ends with exit 1 and the two recorded lines, sends no request and runs no hook, no tool server and no command. Verify: a test at each seam compares the fixture.
- [ ] AC3 Given `--output-format stream-json` or `json`, then stdout equals the recording, and the record of a stream-json run holds `sandbox_required_unavailable`. Verify: a test at the print seam.
- [ ] AC4 Given `sandbox.enabled` true without `failIfUnavailable`, then the run goes on. Print mode and `mcp serve` write the recorded warning on stderr, and the shell has it in the debug log and in the Status tab as recorded. Verify: a test at each seam compares the fixture.
- [ ] AC5 The reason is one text in every place: `sandbox is enabled but Ryuzi has no sandbox for commands yet`. The recorded one names a switch of the vendor ([ADR 0022](../../../adr/0022-substitute-hosted-service-spans-in-hidden-option-messages.md)). Verify: a unit test, and the comparisons of AC2 to AC4 replace this span alone.
- [ ] AC6 Given `sandbox.enabled` false or unset, also with `failIfUnavailable` true, then nothing changes. Verify: a test at the print seam.
- [ ] AC7 The ledger row of R46 cites the new tests, and its gap names only what 41 and 42 still hold. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, and the shell in a pseudo-console at 120x40 with keys in, and the cell grid, the requests and the Session journal out.

## Edge cases to pin

- Ryuzi reads `--settings` as a source once f09-settings-and-policy/03 has landed. Its cases are recorded here and compared from then on. Until then the gap of R46 names them.
- A project file of a folder that is not trusted: the recording shows whether it can stop a run.
- The exception for the vendor's cloud sessions, which start anyway with a warning, has no counterpart (ADR 0076).

## Scope

Owns: sandbox/required.
Touches shared: the start of a print run, of the shell and of `mcp serve`, and one row of the Status tab.
Out of scope: confining a command (25), `/sandbox`, the `sandbox` subcommands, the tool input and the other keys (41), and managed settings (42).

## Open questions

None.
