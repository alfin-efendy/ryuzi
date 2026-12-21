---
id: f12-background-and-delegated-work/66
type: story
title: "Continue or copy a conversation with --bg --resume"
status: ready-for-agent
blocked_by: [18]
covers: [R47]
areas: [background-resume]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 66: Continue or copy a conversation with --bg --resume

## Outcome

Demo path: Resume by full id, repeat while running and compare the two journals.

## Why

A busy conversation cannot acquire another writer. Spec: f12-background-and-delegated-work R47.

## Interfaces

Consumes (exists at this ticket's base):
- `A launch request from a client to the service` (from 16)
- `a Client can list the service’s Sessions and stop one by short id` (from 17)
- `A client can ask the service to attach it to a Session, to resize the Session's pseudo terminal, and to wake a stopped Session from its journal` (from 18)
- Journal fork and history consent (existing).
Produces (exact, because later tickets and the ledger build on it):
- `--bg --resume <session-id> [prompt]`

## Acceptance criteria

- [ ] AC1 Resume a free full id with no prompt. Keep the id, idle output, unchanged journal and zero requests. Verify: AS4 compare `bg-resume.json` expected.idle.
- [ ] AC2 Repeat while running with and without a prompt and by partial id. Compare copy notices, new ids, history, first journal write and the untouched original. Verify: AS4 with a mock Provider against expected.running, runningWithPrompt and partialId. Check the copied prompt and history facts.
- [ ] AC3 Resume after stop with a prompt. Preserve creation time and id, append the Turn and update registration. Verify: AS4 against expected.afterStop and agentsJsonOrder.
- [ ] AC4 Given a conversation whose history was sent to another Provider than the Active Model's, when `--bg --resume <S> "prompt"` runs, then the Session waits at the history-transfer question, no request is sent, and an attached client that accepts it releases the prompt (root spec, "History dispatch rule" and "Detached work"). Verify: an AS4 test with two mock Providers, including refusal and an obsolete route under the root history dispatch rule. This consent test is local only.
- [ ] AC5 Add 66 proof for R47 and retain any F06 journal gaps. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use a temporary profile and Workspace at AS4 or AS5. Check one writer per Session, no effects outside owned paths and no surviving workers. End each Session the test started. Stop only owned processes whose ids the test recorded. The detached service can outlive a launch job.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: background-resume.
Touches shared: journal reopen and service launch.
Out of scope: changes to F06 persistence or to Provider consent.

## Open questions

None.
