---
id: f11-peer-and-control-protocols/14
type: story
title: "A large or image tool result is saved and named"
status: ready-for-agent
blocked_by: [48]
covers: [R16]
areas: [mcp/results]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: A large or image tool result is saved and named

## Outcome

A tool result above the output-token limit is saved to a file with a preview, for a stdio and for a Streamable HTTP server, and the limit and the saving follow `MAX_MCP_OUTPUT_TOKENS`, `ENABLE_MCP_LARGE_OUTPUT_FILES` and `MCP_TRUNCATION_PROMPT_OVERRIDE` as recorded. Demo path: set `MAX_MCP_OUTPUT_TOKENS` low, call a peer tool that returns a few thousand characters and read the next request.

## Why

Ryuzi saves a large result and an image result already, but only for a stdio server, only for one text block, and only from 200,000 characters (`crates/ryuzi-engine/src/application/tools/mcp.rs`), and it reads none of the three variables. `mcp_large_result_print` and `mcp_image_result_print` in `apps/cli/tests/common/mcp.rs` compare the two recordings that exist. No recording shows the threshold, a second text block, an error result, an HTTP server or a variable. Spec: f11-peer-and-control-protocols R16, and its surface items `ENABLE_MCP_LARGE_OUTPUT_FILES`, `MAX_MCP_OUTPUT_TOKENS` and `MCP_TRUNCATION_PROMPT_OVERRIDE`.

## Interfaces

Consumes (exists at this ticket's base):
- The Provider's token count on the Anthropic Messages route (`count_tokens` of the Provider port in `crates/ryuzi-engine/src/application/chat.rs`), which `mcp_large_result_print` already compares (existing).
- The text of a saved result, `persisted` in `crates/ryuzi-engine/src/application/tools/bash.rs` (existing).
- A tool result as ordered blocks, and the recordings of pictures from a stdio and a Streamable HTTP server (ticket 48).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as fixtures beside the existing ones, by the measuring rules of `AGENTS.md`, with the peer of `mcp-large-result-print.json`. The cases are (a) a text result just under and just over the default limit; (b) `MAX_MCP_OUTPUT_TOKENS` set below and above the result's size, set to 0 and set to a word; (c) a result of two text blocks, and an error result, both above the limit; (d) the same large and image results from a Streamable HTTP server; (e) `ENABLE_MCP_LARGE_OUTPUT_FILES` set to `false`; (f) `MCP_TRUNCATION_PROMPT_OVERRIDE` set to `legacy` and to another value. Each case records the `count_tokens` requests too. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a text result just under and just over the default limit, from a stdio server and from a Streamable HTTP server, then it stays inline or is saved as recorded in (a) and (d), and the `count_tokens` requests equal the recordings'. Verify: a test at AS5 compares the fixtures.
- [ ] AC3 Given `MAX_MCP_OUTPUT_TOKENS` above 0, then it replaces the default limit, and given 0 or a word, then the default stays, as recorded in (b). Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given the results of (c), then the Model gets what the recording shows. Verify: a test at AS5 compares the fixture.
- [ ] AC5 Given `ENABLE_MCP_LARGE_OUTPUT_FILES` set to `false` and given each value of `MCP_TRUNCATION_PROMPT_OVERRIDE` in (f), then the result is cut or saved as recorded. The functional part of the text is compared verbatim: the wrapper tags, the saved file's path, the sizes and counts, and the format name. The guidance sentences around them are Ryuzi's own wording (ADR 0025) and are compared by the facts they carry. Verify: a test at AS5 compares the facts of the fixtures and checks that no guidance sentence is a copy of the reference's.
- [ ] AC6 The test of each variable sets the variable under its own name, and the recordings were made with the same name, because these variables name no product (the spec's notes on the rows, ADR 0004). Verify: a test at AS5.
- [ ] AC7 The ledger row of R16 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a controlled peer, observed through the requests it receives and the records Ryuzi writes. `mcp_large_result_print` and `mcp_image_result_print` guard what is built and are not edited, except where the recordings of AC1 show a different threshold.

## Edge cases to pin

- A result whose token count is exactly the limit.
- A tool result that holds an image block and a text block above the limit: the recording of `mcp-image-result-print.json` is the base case.

## Scope

Owns: mcp/results.
Touches shared: none.
Out of scope: how a result is drawn on the screen (F02), and a Provider route with no token-count request: such a route keeps today's rule of 200,000 characters until a decision exists (the ADR 0026 rule for `/context` covers only that view).

## Hints (may be stale)

- The reference reads the limit in `tso()` of `chunk-3e9cx4es.js`: the variable when above 0, else a vendor flag, else 25000. The saving is in `chunk-bh762e2f.js`, near `r.ENABLE_MCP_LARGE_OUTPUT_FILES`, and the second prompt in `chunk-apeq4vjx.js`, near `r.MCP_TRUNCATION_PROMPT_OVERRIDE`. Ryuzi has no vendor flag.

## Open questions

None.
