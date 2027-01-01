---
id: f08-actions-and-tools/23
type: story
title: "The REPL tool runs JavaScript in REPL mode"
status: draft
blocked_by: []
covers: [R53]
areas: [tools/repl]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: The REPL tool runs JavaScript in REPL mode

## Outcome

With REPL mode turned on by `RYUZI_EXPERIMENTAL_CODE_MODE` and its start-up opt-in, the REPL tool runs JavaScript with programmatic access to the other tools. Demo path: run a script that calls Read in a print run with the mode on and compare the result with the recording.

In a recording the reference's variable is set under its own name, `CLAUDE_CODE_EXPERIMENTAL_CODE_MODE`. Ryuzi's tests set `RYUZI_EXPERIMENTAL_CODE_MODE` (ADR 0004), and Ryuzi never reads a `CLAUDE_*` variable.

## Why

Nothing records the REPL tool or REPL mode, and Ryuzi has none. Spec: f08-actions-and-tools R53.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's REPL tool and REPL mode are recorded as fixtures, from the reference build 2.1.358, run only through the stock measuring harness (print mode on loopback with a scripted mock Provider; its rules are in the `TASK-HEADER.md` of the stock probe folder, outside the repository). The first case is a probe: with the variable set, the global config seeded with the two caveat acceptances that the opt-in reads, and a loopback model name, the probe shows whether REPL mode comes on. If it does not, the implementer stops and reports the refusal that the recording shows, and AC2 and AC3 are not built. If it does, the recording holds the tool list with the variable unset and set, the REPL definition as the request carries it (input keys `code`, `description` and `timeout`), and a script that calls Read, with the result, the permission decision of the nested call and the records the run writes. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given REPL mode is off, then the request offers no REPL tool, and a call to it gets the `No such tool available` result. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given REPL mode is on and a script that calls Read, then the tool list, the REPL result, the nested call's permission decision in the default mode and the records equal the recording. The REPL call itself is not asked about, and each nested call is decided on its own, as recorded. The classifier path that the reference takes in auto mode is not copied (ADR 0025). Verify: a test at the print seam compares the fixtures.
- [ ] AC4 The ledger row of R53 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

The tool's description and the prose that teaches the model the script's API are text sent to the Provider, so they are Ryuzi's own wording to the same behaviour (ADR 0025). The test compares the tool name, the input keys and types, and the script API as far as the recording's scripts use it, not the prose.

## Edge cases to pin

These cases hold whatever the answers to the open questions are. The changelog of the reference calls the mode Code Mode.

- 2.1.339: the mode works with `/background` and `/fork`. Its third addition, Remote Control, is hosted (F14).
- 2.1.340: a file call inside a script may take up to 5 minutes; before, the mode stopped after 20 seconds.
- 2.1.340: questions and permission prompts of a nested call stay open until the user answers, and a message of the user is not held back while a background agent is busy.
- By the source, a settings file can turn the mode on or off through `env`, and the reference reads each source apart (`chunk-q8h9wc1w.js`). `CLAUDE_CODE_REPL` stands beside the main variable; the recording shows its effect.

## Scope

Owns: tools/repl.
Touches shared: the tool registry (one entry).
Out of scope: the other tools' own rows.

## Hints (may be stale)

The reference's REPL tool is in `chunk-ar95wx5w.js` (it runs the script in a VM context with string code generation and WebAssembly off), the start-up opt-in in `chunk-8wnzpmd9.js` and `chunk-q8h9wc1w.js`. The comparator's source is in `D:\Documents\repo\reference\claude-code-2.1.337\modules`; search single files.

## Open questions

- Which JavaScript engine runs the script? Ryuzi is a Rust program with no JavaScript engine, and no ADR names one. This changes the dependencies and the isolation that the nested calls run in, and it needs an ADR.
- Which refusals of the opt-in does Ryuzi keep? The reference refuses for its own settings, an administrator, a bad value, the entry point, a missing set-up, a tool set that leaves REPL out, an engine self-check, a provider type, credentials, compliance and the model. Several are bound to the vendor, and a Provider-agnostic Ryuzi cannot copy them. This is a deliberate difference and needs an ADR. The same answer settles whether the one-time caveat acceptance stays.
