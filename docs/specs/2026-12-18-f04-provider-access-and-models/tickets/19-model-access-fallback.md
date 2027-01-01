---
id: f04-provider-access-and-models/19
type: story
title: "A Model the account cannot use falls back along the recorded ladder"
status: draft
blocked_by: [10]
covers: [R29]
areas: [selection/access-fallback]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: A Model the account cannot use falls back along the recorded ladder

## Outcome

When the account cannot use the selected Model, the run falls back along the recorded ladder, unless `RYUZI_NO_MODEL_FALLBACK` or `RYUZI_DISABLE_MODEL_ACCESS_FALLBACK` turns the fallback off, or `RYUZI_SKIP_MODEL_ACCESS_MEMORY` turns its memory off. Demo path: refuse the Model at the recording endpoint and read the next request.

## Why

Row R29 is unmeasured: nothing records the fallback, and Ryuzi has none. Spec: f04-provider-access-and-models R29 (the overload fallback is F05's).

What the source of 2.1.337 shows (`chunk-48dbct1s.js`, `chunk-z79m1y9t.js`, `chunk-w25k57xn.js`):
- The ladders exist only for the Bedrock and Vertex platforms ("[bedrock-fallback]", "[vertex-fallback]"), one ladder for each tier (opus, sonnet, haiku). Each rung is an older Model ID that the reference takes from its own built-in table, probes through the platform, and remembers as refused for ten minutes (`du=600000`).
- `CLAUDE_CODE_NO_MODEL_FALLBACK` and `CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK` each turn the ladder off (`Y6t()`). They are read as `RYUZI_NO_MODEL_FALLBACK` and `RYUZI_DISABLE_MODEL_ACCESS_FALLBACK` (ADR 0004). `CLAUDE_CODE_SKIP_MODEL_ACCESS_MEMORY` is read as `RYUZI_SKIP_MODEL_ACCESS_MEMORY`.
- The refusal row reads "`<id>` is not available to this account. Ask your cloud admin to enable it, or choose another model."
- Opus 4 and Opus 4.1 are moved to the current Opus with a row that ends `is automatically remapped to <Model>`, also on Anthropic's own API, unless `CLAUDE_CODE_DISABLE_LEGACY_MODEL_REMAP` keeps the requested Model (`TU`, `utl`).

What the changelog adds after it:
- The Default, `opus` and `sonnet` step down when a gateway at `ANTHROPIC_BASE_URL` refuses the newest Model, and `--agent` with a Model family steps down on Anthropic's own API too (2.1.352).
- Three more platforms step down (Anthropic on AWS, Anthropic on Google Cloud and Bedrock Mantle), `--model default` steps down where the default Model is not enabled, a picked Sonnet no longer breaks later Sessions where the newest is missing, and an older version answers when an alias and its whole fallback list are unavailable (2.1.354).
- No Opus and a Sonnet blocked by `deniedModels` do not fail every message (2.1.349).

The entries of the last two points name the cloud platforms only. Only the first point reaches a user of Anthropic's own API or of a gateway.

The ticket waits for 10, because no platform can be selected before it, and for an answer to the question below, because the rungs are built-in Model IDs.

## Interfaces

Consumes (exists at this ticket's base):
- The selection of a cloud platform by its variable and its credentials, region and endpoint, as the recordings hold them (from 10)
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the Model-access fallback on each platform that has a ladder, its rungs, the remembered refusal, each of the three variables and `CLAUDE_CODE_DISABLE_LEGACY_MODEL_REMAP` is recorded on 2.1.358, and the same for a mock Provider at `ANTHROPIC_BASE_URL` that refuses the newest Opus and Sonnet with 404 `not_found_error` and with 403 `permission_error`, for `--model default`, `opus` and `sonnet`, for an agent whose file says `model: opus`, for an alias whose whole `--fallback-model` list is refused, and for `--model claude-opus-4-1`. It is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording, when the platform's endpoint refuses the selected Model, then the next request names the Model of the next rung, and with `RYUZI_NO_MODEL_FALLBACK` or `RYUZI_DISABLE_MODEL_ACCESS_FALLBACK` set it does not, and with `RYUZI_SKIP_MODEL_ACCESS_MEMORY` set a refusal is not remembered for the next request. Verify: a test at the recording endpoint compares the fixture, one case for each variable.
- [ ] AC3 Given `CLAUDE_CODE_NO_MODEL_FALLBACK` set and no `RYUZI_` variable, then the ladder still applies, because Ryuzi never reads `CLAUDE_*` variables (ADR 0004). Verify: a test at the recording endpoint.
- [ ] AC4 The ledger row of R29 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint.

## Edge cases to pin

- Whatever a rung is, it is a Model of the Turn's own Provider: no step leaves the Provider (ADR 0001, ADR 0075).
- An ID that the user names is sent unchanged (ADR 0001). A row tells the user when a request goes to another Model than the one named.

## Scope

Owns: selection/access-fallback.
Touches shared: the fallback Model of a Turn (f05-turns-and-streaming/31), and the Model of an agent's family (f12-background-and-delegated-work R12).
Out of scope: `--fallback-model` and the overload fallback (F05), and the selection of the platforms (10).

## Open questions

- The rungs of a ladder are Model IDs from the reference's built-in table, and ADR 0001 gives Ryuzi no built-in list of Models (the spec's anti-goal says the same). From where does a ladder take its rungs in Ryuzi: from the platform's own listing and the user's pinned-Model variables only, or not at all? Waits for an owner ruling and, if the answer is a deliberate difference, an ADR. Recommended answer: rungs come only from what the user pinned with the default-Model variables (15) and from the platform's listing, and row R29 states `Deviates:` with that ADR.
