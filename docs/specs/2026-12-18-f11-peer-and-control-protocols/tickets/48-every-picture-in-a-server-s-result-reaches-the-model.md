---
id: f11-peer-and-control-protocols/48
type: bug
title: "Every picture in a server's result reaches the Model"
status: ready-for-agent
blocked_by: []
covers: [R16]
areas: [mcp/results]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 48: Every picture in a server's result reaches the Model

## Outcome

A PNG, JPEG, GIF or WebP picture in a tool server's result reaches the Model as a picture, wherever it stands among the result's blocks, however many there are, and from a stdio and from a Streamable HTTP server. Demo path: call a peer tool that answers with a picture block followed by a text block and read the next request.

## Why

A design tool's server answers its `screenshot` tool with a picture and then a text block that describes it, and Ryuzi refuses the whole result, so the Model cannot look at the design (seen on 2026-12-25 with FigCraft 0.21.0, whose `export` also answers with JPEG and WebP pictures). The reference converts each block on its own, in the server's order. Spec: f11-peer-and-control-protocols R16.

## Current behaviour

`mcp_image` in `crates/ryuzi-engine/src/application/tools/mcp.rs` takes a picture only from a stdio server, only when the result is not an error, and only when the content is exactly one text block followed by one `image/png` block. Any other result with a picture ends as `<tool_use_error>Unsupported MCP content block type: image</tool_use_error>`, and its text is lost too. To reproduce: let a stdio peer answer a call with `[{"type":"image","mimeType":"image/png","data":...},{"type":"text","text":...}]`. `ToolResult` in `crates/ryuzi-engine/src/domain/action.rs` holds one picture at most.

## Interfaces

Consumes (exists at this ticket's base):
- The limits, the note and the refusal text of a picture, `Effects::pictures()` with `crates/ryuzi-engine/src/domain/image.rs` (existing, ADR 0095).
- `save_mcp_png` of the `Effects` port in `crates/ryuzi-engine/src/application/tools/effects.rs` (existing).
Produces:
- The recordings of AC1, and a tool result that carries its text and pictures as ordered blocks. Ticket 14 builds on both.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as fixtures beside `mcp-image-result-print.json`, by the same conditions as that recording. The cases are (a) a picture alone; (b) a picture followed by a text; (c) two pictures with a text between them; (d) a text followed by a JPEG, by a GIF and by a WebP; (e) an error result that holds a text and a picture; (f) case (b) from a Streamable HTTP server. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the results of (a) to (d), then the tool result the Model gets holds the blocks in the recorded order, with the recorded note for each picture, and each saved file holds the picture's bytes as they came, under a name with the recorded extension. No such result is answered with `Unsupported MCP content block type: image`. Verify: a test at AS5 compares the fixtures.
- [ ] AC3 Given the error result of (e), then the Model gets what the recording shows. Verify: a test at AS5 compares the fixture.
- [ ] AC4 Given the result of (f), then the Model gets what the recording shows. Verify: a test at AS5 compares the fixture.
- [ ] AC5 Given a result with two pictures, then the request of each Provider adapter that sends a tool result's picture today carries both, in order. Verify: a unit test beside each of the adapters under `crates/ryuzi-engine/src/adapters/output/` that read the picture of a `ToolResult`.
- [ ] AC6 Given a Session whose journal holds a result with two pictures, when it is reopened, then the next request carries the same blocks. A journal written before this change, with one picture, still opens and sends that picture. Verify: a test beside `crates/ryuzi-engine/src/adapters/output/journal/record.rs`.
- [ ] AC7 What works today does not change: `mcp_image_result_print` and `mcp_image_result_over_the_limit_print` pass without an edit. Verify: both tests in `apps/cli/tests/common/mcp.rs`.
- [ ] AC8 The ledger row of R16 in `ledger.md` names the new tests as proof, and its gap no longer names a picture's place, format or server. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a controlled peer, observed through the requests it receives and the records Ryuzi writes.

## Edge cases to pin

- A picture whose `mimeType` does not match its bytes, and one whose `data` is not base64: the rest of the result still reaches the Model.
- Two pictures saved in the same millisecond get two files.
- A Provider that refuses one of two pictures as too large (f05-turns-and-streaming R29): only the refused one is replaced.

## Scope

Owns: mcp/results.
Touches shared: `ToolResult` in `crates/ryuzi-engine/src/domain/action.rs`, which the Provider adapters and the journal read.
Out of scope: the output-token limit and its variables (ticket 14); how a result is drawn on the screen (F02); a call that moved to the background, which saves its picture to a file (ADR 0095); and the `audio`, `resource` and `resource_link` blocks, which Ryuzi goes on refusing.

## Hints (may be stale)

- The reference converts a block in `qa` and a picture in `$p` of `chunk-bh762e2f.js`; `jp` there joins the converted blocks in order.

## Open questions

None.
