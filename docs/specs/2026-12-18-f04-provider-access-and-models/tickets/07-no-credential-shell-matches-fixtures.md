---
id: f04-provider-access-and-models/07
type: story
title: "The shell without a credential matches its recordings"
status: ready-for-agent
blocked_by: []
covers: [R14]
areas: [access/no-credential]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: The shell without a credential matches its recordings

## Outcome

Without a credential the shell opens, keeps a configured Model, tells the user on row 35 that nobody is logged in, and refuses a submitted prompt at once, sending nothing, as the recordings show. Demo path: launch with a configured Model and no credential, submit a prompt, and compare the rows with the fixtures.

## Why

Row R14 is partial: `tests/fixtures/access/no-key-prompt-refusal-120x40.json` and `tests/fixtures/access/no-key-configured-model-launch-120x40.json` are compared by no test. The existing tests check the refusal line, and Ryuzi has no `Not logged in · run /login` notice on row 35. One recorded text is out of date: the strings of 2.1.358 hold the placeholder `Once fixed, send a message` and no longer `Once fixed, resend your message`. Spec: f04-provider-access-and-models R14.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the cases `--model, no key`, `--model, empty key variable`, `https base URL with a key` and `project file, no key` of `tests/fixtures/access/no-key-configured-model-launch-120x40.json`, when the shell is launched as each case says, then the rows the recording lists equal it, and row 35 reads `Not logged in · run /login`, right-aligned as `{padTo118}` says, in the cases with no credential and is absent in the case with a key. Nothing is sent, and no settings file or credential target changes. Verify: a test at the terminal seam compares each case. The placeholders resolve as in the existing replays (`apps/cli/tests/common/shell.rs`), the header's Model label is the one Ryuzi shows for that Model today, and the product name and the version are Ryuzi's (ADR 0003).
- [ ] AC2 Given the case `--model` of `tests/fixtures/access/no-key-prompt-refusal-120x40.json`, when the prompts and keys of its steps are entered, then the rows the recording lists equal it, including the echo and `Not logged in · Please run /login` on rows 6 and 7, the placeholder and its return after Backspace, with `Once fixed, send a message` in place of the recorded text, the second prompt on rows 9 and 10, `Press Ctrl-C again to exit` and the exit status 0 after the second Ctrl+C. The mock Provider has received no request. Verify: a test at the terminal seam compares the rows of each step and reads what the mock Provider recorded.
- [ ] AC3 The ledger row of R14 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. The comparator's own files in the refusal fixture (`history.jsonl`, the `api-request` record and `sessions/{pid}.json`) are not compared, because the journal is Ryuzi's own (ADR 0010, part 4).

## Edge cases to pin

- The case `default model` of the refusal fixture is not replayed. Ryuzi has no default Model of its own (spec, anti-goal on invented Models), and its auto mode notice and footer do not exist in Ryuzi (ADR 0025).
- The resume hint after the exit names Ryuzi's command (ADR 0003).

## Scope

Owns: access/no-credential.
Touches shared: `apps/cli/tests/terminal_model.rs` (new cases), the shell's footer notice (row 35), and the placeholder text, which f05-turns-and-streaming/18 records on 2.1.358 and changes for the other errors: whichever ticket lands second finds it changed.
Out of scope: the Login panel itself (delivered, R6).

## Open questions

None.
