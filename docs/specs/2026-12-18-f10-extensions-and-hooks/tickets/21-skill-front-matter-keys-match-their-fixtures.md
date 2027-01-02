---
id: f10-extensions-and-hooks/21
type: story
title: "Skill front matter keys match their fixtures"
status: ready-for-agent
blocked_by: [17, 20]
covers: [R35, R36]
areas: [skills/front-matter]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: Skill front matter keys match their fixtures

## Outcome

A skill's front matter `model`, `effort`, `shell`, `when_to_use`, `paths`, `disallowed-tools` and `version` act as the reference reads them, and the keys of R35 are compared by their fixtures. Demo path: invoke a skill with `model` and `effort` set and read the request.

## Why

Nothing records the second set of keys, and two fixtures of the first set are named by no test. Spec: f10-extensions-and-hooks R35, R36. The `shell` key chooses the shell of a skill's inline shell commands (the reference's schema text: "Shell for `!`-command blocks: `bash` or `powershell`", chunk-pahkf1dq.js), so it waits for the inline shell step of 17. The fixture `skill-front-matter-print.json` runs `-p "/c10-tools alpha"` and `-p "/c10-hidden alpha beta"`, so it waits for the print slash run of 20.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- `-p "/<name> <arguments>"` runs a skill or a custom command (from 20)
- `the grant of allowed-tools`, with the folder's trust (from 20, ADR 0113)
- `the inline shell step of a skill or command` (from 17)
Produces (exact, because 78 builds on it):
- `the tool rules of an active skill`: what `allowed-tools` lets run without a question and what `disallowed-tools` takes away, from the load of the skill to the end of its Turn.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a skill's `model`, `effort`, `shell`, `when_to_use`, `paths`, `disallowed-tools` and `version` keys is recorded as a fixture beside the existing ones. The recording is made through the stock harness under the rules of its `TASK-HEADER.md` (print mode, a loopback mock Provider, no sign-in). It records `shell` with both of its values `bash` and `powershell` on a skill that holds one inline shell command, and that case is run outside the command sandbox, as that file says for cases in which the reference starts a shell. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `tests/fixtures/extensions/skill-front-matter-print.json` and `tests/fixtures/extensions/skill-allowed-tools-120x40.json`, then a test names and compares each of them, the first at AS1 and the second at AS2. The skill listing's lines `- <name>: <description>` and the skill body are compared word for word, with `.claude` read as `.ryuzi` (ADR 0005). The attribution reminder is compared by the facts it carries (ADR 0025, ADR 0079). Verify: `cargo test` passes and a search of `apps/cli/` and `crates/ryuzi-engine/` finds both fixture names in test sources.
- [ ] AC3 Given a skill with `model` and `effort`, then its invocation uses them as the AC1 recording shows. A `model` alias or `inherit` is resolved by the resolver that `--model` uses (ADR 0036), this ticket adds no alias table, and `effort` takes `low`, `medium`, `high`, `max` or an integer as the reference's schema text says. Verify: a test at AS1 compares the request.
- [ ] AC4 Given a skill or a command with `model`, when its Turn has ended, then the next prompt uses the Session's own Model again, also after the Session moved to the background and after `--continue` and `--resume` (2.1.354). Verify: a test at AS1 and one at AS2 read the Model of the next request in each case.
- [ ] AC5 Given `availableModels` that holds only an older version of the family that a skill's `model` alias names, then the skill runs with that version and not with the Session's Model (2.1.354). Verify: a test at AS1 reads the request's Model.
- [ ] AC6 Given `shell`, `when_to_use`, `paths`, `disallowed-tools` and `version`, then each acts as the AC1 recording shows: `shell` chooses the shell of the inline shell step, `when_to_use` becomes part of the skill's entry in the Skill tool's description (chunk-pahkf1dq.js), `paths` loads the skill only once the Model touches a matching file, `disallowed-tools` removes the tools it names while the skill is active, and `version` changes nothing the user or the Model sees. Verify: a test per key at AS1 with skill folders in a temporary profile (AS5).
- [ ] AC7 The ledger row of R36 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. The row of R35 loses its two fixtures from its gap and keeps the `arguments` key until 58 is done. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1, AS2 and AS5 of the root spec: print runs and versioned skill folders in a temporary profile, and the interactive screen on conhost for `skill-allowed-tools-120x40.json`.

## Scope

Owns: skills/front-matter.
Touches shared: none.
Out of scope: Forked skills (22), the `arguments` key and the placeholders of a body (58), and what an inline shell command does (17). This ticket only chooses the shell that 17's step uses.

## Open questions

None.
