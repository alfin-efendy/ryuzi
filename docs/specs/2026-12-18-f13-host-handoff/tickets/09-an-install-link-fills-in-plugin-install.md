---
id: f13-host-handoff/09
type: story
title: "An install link opens a Session with /plugin install filled in"
status: ready-for-agent
blocked_by: [06]
covers: [R18]
areas: [deep-link/install]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: An install link opens a Session with /plugin install filled in

## Outcome

`--handle-uri` with an `install-plugin` link opens a terminal in the home folder with `/plugin install <plugin> --marketplace <source>` in the draft, not sent. Demo path: run `ryuzi --handle-uri "<scheme>://install-plugin?plugin=demo&marketplace=owner/repo"` with a stub terminal program on `PATH` and read what the stub received.

## Why

Ticket 06 parses the action `install-plugin` and builds nothing for it, because no spec row named it. The reference's code does (chunk-by2mydwv.js, `z3d`, `sAi` and `V6t`; chunk-x2q84p4s.js, `se`; chunk-ze0wt04w.js, `T$r`), and the changelog up to 2.1.358 does not touch it. Spec: f13-host-handoff R18.

## Interfaces

Consumes (exists at this ticket's base):
- `launch_from_link(link) -> Result<(), LinkError>`, which opens the terminal program with the arguments of the launched Session (from 06)
- `DEEP_LINK_SCHEME`, the text of Ryuzi's own link scheme (from 06)
- `/plugin install <plugin> --marketplace <source>` in the shell (existing in F10; this ticket only fills it in).

Produces (exact, because no ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's errors for an `install-plugin` link are recorded as tests/fixtures/cli/handle-uri-install-plugin.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode: every link of AC3 with its standard error and exit status. No case records a launch, because the harness opens no window. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `<scheme>://install-plugin?plugin=demo&marketplace=owner/repo%23v1` and a stub `wt.exe` on `PATH`, then the stub is started in the user's home folder with `--deep-link-origin`, the home folder in `--deep-link-cwd-b64` and `/plugin install demo --marketplace owner/repo#v1` in `--prefill-b64`. The status is 0, and nothing is installed or fetched. Verify: a test at AS1 reads the stub's arguments and finds no request in the mock Provider's log.
- [ ] AC3 Given a link that cannot be used, then standard error holds `Deep link error: <message>` and the status is 1. The messages are: `Invalid deep link: install-plugin has a raw "#"; encode a marketplace ref as %23 (marketplace=owner/repo%23v1)`; `Invalid deep link: install-plugin requires a plugin parameter`; `Invalid plugin in deep link: expected a plugin name of ASCII letters, digits, ".", "_" and "-" (at most 100 characters)`; and for the marketplace, each with its text from chunk-by2mydwv.js: longer than 256 characters, a percent sign, a source that is no `owner/repo`, `https://` address or git SSH address, a `.`, `..` or empty path segment, and a ref with other characters than letters, digits, `.`, `_`, `-` and `/`. Verify: a test at AS1 compares standard error and the status with the fixture for each message.
- [ ] AC4 Given a link with no `marketplace`, then the draft reads `/plugin install <plugin>`. The reference names the vendor's own marketplace there, and Ryuzi contacts none of the vendor's (ADR 0046). Verify: a test at AS1 reads the stub's arguments.
- [ ] AC5 Given the launched Session, then it shows the launch warning and sends nothing before the user presses Enter. Ticket 07 builds both. Verify: the test of 07 that starts the stub's arguments runs once with an install link, when 07 is done; until then the gap of R18 names it.
- [ ] AC6 The ledger row of R18 has the new tests as proof and a gap only for AC5. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes, an isolated profile and a stub terminal program on `PATH`.

## Scope

Owns: deep-link/install.
Touches shared: the link parser of 06 (one action).
Out of scope: `/plugin install` itself (F10), and the refusal of a git address in an `open` link, which 06 builds.

## Open questions

None.
