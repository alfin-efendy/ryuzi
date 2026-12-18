---
id: f07-context-and-memory/21
type: story
title: "The Model change notice after a resume matches its recording"
status: ready-for-agent
blocked_by: []
covers: [R31]
areas: [context/model-attribution]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: The Model change notice after a resume matches its recording

## Outcome

A print run that continues a Session with another Model sends a notice of the Model change as the last message of the next request. Demo path: run `ryuzi -p "MODEL_FIRST"`, then `ryuzi -p -c --model haiku "MODEL_SECOND"` against the mock Provider, and read the last message of the second request.

## Why

Ryuzi sends no such notice, and no test compares it with `tests/fixtures/context/resume-model-attribution-print.json`. Ryuzi's environment text and attribution reminder name no Model (`crates/ryuzi-engine/src/domain/context.rs`), so the work is to build the notice, not only to pin it. Spec: f07-context-and-memory R31.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand, including `-c`, `--model` and the Session's last Model on a reopen (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the fixture's launches 1 and 2 (`-p MODEL_FIRST` on Opus 5.5, then `-p -c --model haiku MODEL_SECOND`), when Ryuzi sends request 2, then its Model is `claude-haiku-5-5`, `messages[1]` is request 1's environment text as a plain string, and the last message, `messages[4]`, has the role system and one text block with `cache_control`. That block names the Model `Haiku 5.5`, the exact model ID `claude-haiku-5-5` and the knowledge cutoff `June 2026`. The markers are `system[1]`, `system[2]` and `messages[4].content[0]`. Verify: a test at the executable seam compares the fixture's launches, checking the three facts in the block and not its sentences.
- [ ] AC2 Given launch 3 (`-p -c MODEL_THIRD`), when Ryuzi sends request 3, then its Model is still `claude-haiku-5-5` and no second notice is added. The notice of request 2 stays as `messages[4]`, now a plain string, followed by the assistant text `MODEL_SECOND_DONE` and the prompt `MODEL_THIRD`, and the one message marker is on the last block of the last message. Verify: the same test.
- [ ] AC3 Given launch 1, when Ryuzi sends request 1, then it carries no notice, and its messages are the user message and the environment message only. Verify: the same test.
- [ ] AC4 The ledger row of R31 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). Here that means the notice is compared by its role, its place, its marker and the three facts it carries, not by its sentence, which is Ryuzi's own wording. The recorded block of 177 characters also holds two line feeds and a 49-character token notice, `<total_tokens>15000000 tokens left</total_tokens>`, and request 3 carries the same notice as `messages[7]`. The test leaves both out, because Ryuzi sends no token notice and no ticket of this family builds it. The existing tests of the area stay as guards.

## Edge cases to pin

- For a Model that has no marketing name or no knowledge cutoff in Ryuzi's catalog, the notice carries the facts it has. The reference then writes the exact model ID alone, and leaves the cutoff out (static reading, chunk-apeq4vjx.js, function `q7t`).
- The notice is sent when the Model's identity differs from that of the latest notice in the Session's history, not on every `-c`. `tests/fixtures/sessions/print-reopen-model-usage.json`, case `otherModel`, step 5, records no new notice when the latest one already names the Model.

## Scope

Owns: context/model-attribution.
Touches shared: none.
Out of scope: choosing the Model (F04), the token notice, and the Session's journal and `modelUsage` on a reopen (F06, f06/06).

## Hints (may be stale)

The comparator's sentence in the recording is "You are powered by the model named Haiku 5.5. The exact model ID is claude-haiku-5-5. Assistant knowledge cutoff is June 2026." Ryuzi writes its own sentence with the same facts (ADR 0025).

## Open questions

None.
