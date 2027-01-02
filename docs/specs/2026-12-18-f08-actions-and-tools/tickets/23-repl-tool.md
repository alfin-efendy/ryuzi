---
id: f08-actions-and-tools/23
type: story
title: "A print run in REPL mode runs a script that calls the tools"
status: done
blocked_by: []
covers: [R53]
areas: [tools/repl]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: A print run in REPL mode runs a script that calls the tools

## Outcome

With REPL mode on, the Model writes JavaScript, the REPL tool runs it, and each tool that the script calls is decided on its own. Demo path: start `ryuzi -p "Read both files" --settings '{"env":{"RYUZI_EXPERIMENTAL_CODE_MODE":"1"}}'` against the mock, whose reply calls REPL with a script that reads two files, and see both reads and one result.

The mode is built only when it can be seen ([ADR 0107](../../../adr/0107-turn-on-repl-mode-without-the-refusals-that-name-the-vendor.md)). AC1 is a probe. When it shows that the reference does not turn the mode on, this ticket ends with AC1, AC9 and AC8, and 44 and 45 are cancelled. The probe showed this, so the ticket is done, and the demo path above and the criteria from AC2 to AC7 are not built.

## Why

Nothing records the REPL tool or REPL mode, and Ryuzi has none. The reference calls the mode Code Mode on its screen. Spec: f08-actions-and-tools R53.

The probe of 2.1.358 (tests/fixtures/authorization/repl-mode-probe-print.json) found the mode off in the print run and in the shell, with the refusal `provider`: "it isn't offered yet through a gateway or proxy, or with Claude for Government". The reading below stays unconfirmed.

Static reading of 2.1.337, which the probe and the recording confirm or correct (`chunk-q8h9wc1w.js`, `chunk-ar95wx5w.js`, `chunk-kcb2gja9.js`):

- `CLAUDE_CODE_EXPERIMENTAL_CODE_MODE` asks for the mode: a true word is yes, a false word or an empty value is no, anything else is the refusal `bad_value`.
- A print run takes the variable only from the `env` of `--settings`. Found anywhere else, the run is refused with `not_passed`. It needs no answer to the caveats; only the shell asks (45).
- The REPL tool has the inputs `code`, `description` and `timeout`. The context is sealed: no `import`, `require`, `process` or `fetch`, no code made from strings, no WebAssembly. Variables and functions of one call are there in the next. Every tool of the Session is a global async function by its name, and the value of the last expression is the result.
- A built-in tool that fails resolves to an object with `error`; a tool server's tool throws.
- The REPL call is allowed without a question. Each nested call goes through the same rules, modes and hooks as a call of the Model.
- `CLAUDE_CODE_REPL` is a name without a reader in the code.

The engine is there: QuickJS runs the scripts of workflows behind the port `Runner` in `crates/ryuzi-engine/src/application/workflow.rs`, with its bounds in `crates/ryuzi-engine/src/adapters/output/workflow.rs` ([ADR 0088](../../../adr/0088-run-workflow-scripts-in-a-bounded-quickjs-context.md)). That runner makes a new context for each run. A REPL context lives as long as its Session.

## Interfaces

Consumes (exists at this ticket's base):
- QuickJS through `rquickjs`, and the bounds of ADR 0088 (existing).
- The decision of a tool call, its hooks and its records (existing).
- `--settings` with an `env` member, which f09-settings-and-policy/03 builds, a ticket of another spec. AC1 needs nothing of Ryuzi. When 03 has not landed, stop after AC1 and set this ticket to `draft` with that sentence.
Produces (exact, because 44 and 45 build on it):
- `the REPL tool, with a context that lives as long as its Session, a host that runs each nested call under its own decision, and the switch that turns REPL mode on`

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/authorization/repl-mode-probe-print.json holds the print run with the variable in the `env` of `--settings` and the shell with the accepted caveats, each with an unknown and with the default Model name, from 2.1.358. Neither turned the mode on. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [x] AC9 The mode did not come on (all cases of the fixture), so the gap of R53 names what was seen, 44 and 45 are `cancelled`, and the criteria from AC2 to AC7 are not built. Verify: the fixture holds the tool names of each request and every line that names a refusal.
- [ ] AC2 Given the mode comes on, then it is recorded as tests/fixtures/authorization/repl-mode-print.json. (a) The tools of the request with the mode off and on, and the input schema of REPL. (b) Scripts that return a value, log, throw, hold a syntax error, call `eval`, `import()` and `process`, run without end, and return more text than the limit. (c) A Read, two Reads in one `Promise.all`, a Read of a missing file, a tool that does not exist, a tool server's tool, and a variable that the next call reads. (d) A Write in the default mode without a rule, with an allow rule, with a deny rule and with a PreToolUse hook that refuses it. (e) The variable with a false word, an empty value and `perhaps`, set in the environment alone and in the user's settings alone, and with `--tools Read`. Each case records the result text, the decisions, `permission_denials`, the stream records, the requests and the files. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC3 Given the mode is off, then no request offers REPL, and a call to it gets the `No such tool available` result. Given it is on, then the tools that the Model is offered and REPL's input keys and types equal the recording, for an Anthropic Model and for one of an OpenAI-shaped Provider. REPL's description is Ryuzi's own (ADR 0025). Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given each script of AC2, then the result, the error, the logged lines and the records equal the recording, and a variable of one call is there in the next. Verify: a test at the print seam compares the fixture.
- [ ] AC5 Given a script that calls a tool, then the REPL call itself is not asked about. Each nested call is asked about, allowed or refused by the same rules, mode and hooks as a direct call, its refusal reaches the script as recorded and stands in `permission_denials`, and no file is changed by a refused one. Verify: a test at the print seam compares the fixture and reads the files.
- [ ] AC6 Given a reason of the first table of ADR 0107 that a print run can meet (`not_passed`, `bad_value`, `turned_off`, `tools`, `no_bash`, `unprefixed_tools`, `entrypoint`), then the mode stays off as recorded. Given another Provider, an API key, a subscription or any Model that takes tools, then it comes on. Verify: a table test of the switch, and a test at the print seam for `not_passed` and for an OpenAI-shaped Provider.
- [ ] AC7 Given a script that fills the memory, recurses without end or runs on without waiting, then the bounds of ADR 0088 end the script, its result says which bound it was, and the Session goes on. The time that a nested call waits for a person is not counted. Verify: a test of the port for each bound, and a unit test that no name of a file, network or process object is defined in the context.
- [x] AC8 The ledger row of R53 cites the new tests, and its gap names what 44 and 45 hold, or what the probe showed. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies, the stream records and the files left on disk. The port of the script at its own seam for the bounds.

The prose that teaches the Model the mode is text sent to the Provider, so it is Ryuzi's own wording to the same behaviour (ADR 0025). The tests compare names, input keys, types and results.

## Edge cases to pin

- 2.1.340: a file call inside a script may take up to 5 minutes; before, the mode stopped after 20 seconds.
- An administrator can keep the mode off (`admin`, `admin_unread`). Ryuzi reads no managed settings before f09-settings-and-policy/26, so the gap of R53 names these two until then.
- A nested call to REPL itself, and one to a tool that `--disallowedTools` took away.
- The `timeout` input above and below the recorded bounds.
- The engine check of the reference (`engine`, `runtime`) has its counterpart in the start of the context: when it fails, the mode stays off and the run says so.

## Scope

Owns: tools/repl.
Touches shared: the tool registry (one entry), and the QuickJS adapter.
Out of scope: the helper functions of a script and a script that goes on in the background (44); the shell, its question, resume, `/background` and `/fork` (45); Remote Control in the mode, which is hosted (F14).

## Hints (may be stale)

The application names no engine type; the test `only_the_adapter_names_the_engine` keeps it so. The workflow's start script closes `Date.now()` and `Math.random()`, which a REPL script may use where the recording shows it.

## Open questions

None.
