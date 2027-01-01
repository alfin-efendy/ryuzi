---
id: f07-context-and-memory/45
type: story
title: "After a compaction the Model waits for the person and knows which skills were cut"
status: ready-for-agent
blocked_by: []
covers: [R35]
areas: [compaction/next-request]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 45: After a compaction the Model waits for the person and knows which skills were cut

## Outcome

After `/compact`, or a compaction just before a new prompt, the Model is not told to go on with its last task. It is told which skills were cut short, so that it can load them again, and the Session's plan goes with it. Demo path: load a long skill, run `/compact`, send a prompt and read the text after the summary in the request.

## Why

Spec: f07-context-and-memory R35. Two entries changed what follows a summary, and two measured differences have no ticket:

- 2.1.347 repaired the model "being told to carry on with its last task and ask you nothing after `/compact`, or when a compaction runs just before your new prompt". Ryuzi has the fault: every summary message ends with `Continue the work without recapping.` (`rewind_summary` in `crates/ryuzi-engine/src/domain/context.rs`).
- 2.1.347 also tells the model "which skills were cut short, so that it can load them again", for every Provider. In 2.1.337 each loaded skill is cut at 5,000 tokens and all of them at 25,000, and a cut is marked with a line that starts `[... skill content truncated for compaction` (chunk-apeq4vjx.js). Ryuzi sends every loaded skill whole, whatever its length.
- A Session with a plan file gets the plan after the summary: its path and its text, with the word to go on with it where it still matters (chunk-apeq4vjx.js, `plan_file_reference`). The recording saves it as a journal entry after the summary, with no stream record (`tests/fixtures/print/stream-json-compact-summary.json`, the plan case). Ryuzi sends no plan and keeps no such entry.
- After one Turn with one reply, or after a second `/compact` with no Turn between, the reference's next request leaves the last reply out. Ryuzi sends it (ledger row of R35).

## Interfaces

Consumes (exists at this ticket's base):
- The summary message, the messages kept after it, and the skills that a compaction carries over (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358 and the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the cases below run, then the request after each compaction is recorded as tests/fixtures/context/after-compaction-requests-print.json, its blocks in order and each block's facts. The cases are (a) `/compact` after two Turns and then a prompt; (b) an automatic compaction before a prompt; (c) one between the rounds of a Turn; (d) `/compact` after one Turn with one reply, and then a prompt; (e) a second `/compact` with no Turn between, and then a prompt; (f) a Session that loaded one skill of 30,000 characters, six of 15,000 and one of 500, compacted, and then a prompt; (g) a Session whose plan was approved, compacted, and then a prompt, and one that is still in plan mode. Verify: manual: the fixture exists, names the build, and `make docs-check` accepts it.
- [ ] AC2 Given the cases (a) and (b), when Ryuzi runs them, then nothing after the summary tells the Model to go on with the last task or to ask nothing. Verify: a test at the executable seam reads the request for both, and a unit test pins the text's facts.
- [ ] AC3 Given case (c), then the Model is told that the Turn goes on where the recording tells it. Verify: the same test.
- [ ] AC4 Given the cases (d) and (e), then the last reply is in the request or left out as recorded. Verify: the same test compares the roles and the kept messages.
- [ ] AC5 Given case (f), then each skill is sent whole or cut at the recorded length, and the request names each skill that was cut and says that it can be loaded again with the `Skill` tool. Verify: the same test compares the names, the lengths and the place.
- [ ] AC6 Given case (g), then the request after the compaction holds the plan's path and its whole text at the recorded place, once, also after a second compaction and after a resume. A Session without a plan gets no such block. The journal keeps the plan in a Ryuzi record kind (ADR 0010). Verify: the same test compares the facts and the place.
- [ ] AC7 Given the new tests, when the ledger is updated, then the gap of R35 in `ledger.md` no longer names these points. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

The executable at AS1 of the root spec: print runs that resume one Session, observed through the requests that the mock Provider records. The prose is Ryuzi's own (ADR 0025, ADR 0079), so texts are compared by their facts and places.

## Edge cases to pin

- The summary of `/rewind` uses the same text, so it changes with it (F06).
- A skill that was loaded twice is carried once, with its latest text.
- A plan file that was changed on disk or deleted after the approval: the recording shows which text goes.

## Scope

Owns: compaction/next-request.
Touches shared: the summary message of `/rewind` (F06).
Out of scope: what the summary itself says, the files that are attached after a compaction (39), loading skills (F10), and the screen (44).

## Open questions

None.
