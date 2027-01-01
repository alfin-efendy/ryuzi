---
id: f11-peer-and-control-protocols/52
type: story
title: "A failed result keeps its pictures, and a tool can raise the limit of its result"
status: ready-for-agent
blocked_by: []
covers: [R16]
areas: [mcp/result-pictures]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 52: A failed result keeps its pictures, and a tool can raise the limit of its result

## Outcome

The Model sees the pictures of a tool result that failed, a result with many pictures arrives whole, and a tool that says how large its result may be is not cut at the default limit. Demo path: call a peer tool that answers with `isError` `true`, a text and a picture, and read the next request.

## Why

- 2.1.339: "Fixed ... Claude not seeing images in failed MCP tool results". Ryuzi drops such a picture on purpose, because 2.1.337 did, and `mcp_image_result_error_keeps_its_text_and_drops_its_picture` in `apps/cli/tests/common/mcp.rs` pins it.
- 2.1.340: "results with many images being cut short". Ryuzi cuts a result with pictures at the output-token limit as 2.1.337 did.
- A server can give a tool the member `anthropic/maxResultSizeChars` in its `_meta` (chunk-mekvcn1j.js: "maxResultSizeChars:"anthropic/maxResultSizeChars""; the changelog of 2.1.346 names it for background results). Nothing in Ryuzi reads it, and the delivered rows of R16 never named it.

Spec: f11-peer-and-control-protocols R16, with ADR 0095.

## Interfaces

Consumes (exists at this ticket's base):
- The conversion of a server's result into ordered blocks, the saved pictures and the token limit with `MAX_MCP_OUTPUT_TOKENS` (existing, `crates/ryuzi-engine/src/application/tools/mcp_result.rs`).
- Each Provider adapter that sends the pictures of a tool result (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as tests/fixtures/protocols/mcp-result-pictures-and-limits-print.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`. The cases are (a) an error result that holds a text and a picture, a picture alone, and two pictures; (b) a result of 5, 20 and 60 small pictures with a text, not an error; (c) a tool whose `_meta` holds `anthropic/maxResultSizeChars`, with a text result below and above the default limit and below and above the named number, and the member set to 0, to a negative number, to a word and to a very large number; (d) case (c) with `MAX_MCP_OUTPUT_TOKENS` set. Each case holds the blocks of the next request, the saved files and the `count_tokens` requests. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the error results of (a), then the next request holds the pictures at the recorded place and form, and the files and notes are as recorded. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given the same result and each other Provider whose adapter sends a tool result's picture, then the picture reaches the Model in the form that the Provider's protocol has for it, beside the mark that the call failed. Verify: a unit test beside each adapter under `crates/ryuzi-engine/src/adapters/output/` that reads the pictures of a tool result.
- [ ] AC4 Given the results of (b), then the next request holds as many pictures as recorded, within the limits of ADR 0095. Verify: a test at AS5 compares the fixture.
- [ ] AC5 Given a tool with `anthropic/maxResultSizeChars`, then its result stays whole, is saved or is cut as (c) and (d) record. Verify: a test at AS5 compares the fixture.
- [ ] AC6 `mcp_image_result_error_keeps_its_text_and_drops_its_picture` is replaced by AC2, and the other tests that the ledger row of R16 names pass without an edit, except where (b) shows another cut. Verify: `cargo test --test tool_loop mcp::` passes.
- [ ] AC7 The ledger row of R16 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a controlled peer, observed through the requests of the mock Provider and the files saved.

## Edge cases to pin

- A Session whose journal holds a failed result with a picture is opened again and sends the same blocks.
- A failed result whose picture the Provider refuses as too large (f05-turns-and-streaming R29).

## Scope

Owns: mcp/result-pictures.
Touches shared: the blocks of a tool result that the Provider adapters and the journal read.
Out of scope: the result of a call that moved to the background, which the same entry of 2.1.346 limits to 50,000 characters (f12/R36), and how a result is drawn on the screen (F02).

## Open questions

None.
