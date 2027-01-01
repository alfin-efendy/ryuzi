---
id: f08-actions-and-tools/05
type: story
title: "Read takes pages, parts of a notebook and the read limit variables"
status: ready-for-agent
blocked_by: []
covers: [R11]
areas: [tools/read]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: Read takes pages, parts of a notebook and the read limit variables

## Outcome

The Read tool takes a `pages` input for a PDF and follows the file read token limit variable, with `allow_large` as recorded. It reads a part of a notebook that is too large to read whole, and a UTF-16 file as text. Demo path: read a PDF by page range with no `pdftoppm` on the path, and a file over the token limit, in a print run, and compare the results with the recordings.

## Why

Ryuzi's Read has no `pages` input, and the read limit variable is not measured. Spec: f08-actions-and-tools R11.

Two faults that later versions mended are in Ryuzi's code. A notebook is read whole whatever `offset` and `limit` say, and one over the limit is refused (`run_read` in `crates/ryuzi-engine/src/application/tools/run.rs`); since 2.1.346 a part of it can be read, and the published types of 2.1.358 give the result the members `firstCell` and `totalCells`. A UTF-16 file is read as UTF-8, with a byte-order mark and without one (`read_selected` in `crates/ryuzi-engine/src/application/tools/read.rs`), so its text is garbled; 2.1.348 mended "many UTF-16 files that have no byte-order mark". A damaged PNG inside the size limits is sent as it is (ADR 0095), and the Provider then refuses the request; 2.1.354 mended that, and no longer drops the good pictures beside it.

What the harness can record is limited. The comparator renders PDF pages with the system programs `pdftoppm` and `pdfinfo`, and the harness path holds neither and may not install them (`D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, rule 4). So a successful page range, a page count and the two PDF page limits cannot be recorded. `tests/fixtures/context/read-tool-results-more-print.json` already records the one answer that exists there, the case "PDF with pages, pdftoppm absent": an error result whose text opens "pdftoppm is not installed." and goes on to tell the reader to install poppler-utils (the full text is in the fixture). Only the token limit can be recorded with a loopback mock, because the mock answers the Provider's token count with a fixed number (12 in that fixture).

Names, by [ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md): `CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS` becomes `RYUZI_FILE_READ_MAX_OUTPUT_TOKENS`, and Ryuzi never reads the `CLAUDE_` name. A recording sets the comparator's name, and a Ryuzi test sets the Ryuzi name. `CLAUDE_CODE_FILE_READ_MAX_PDF_PAGES_PER_MESSAGE` and `CLAUDE_CODE_FILE_READ_MAX_PDF_PAGES_PER_TURN` would become `RYUZI_FILE_READ_MAX_PDF_PAGES_PER_MESSAGE` and `RYUZI_FILE_READ_MAX_PDF_PAGES_PER_TURN`, but this ticket does not read them.

Words, by [ADR 0025](../../../adr/0025-keep-the-tool-interface-and-offer-modes-without-a-hosted-check.md): the input keys and their JSON types are the interface, and the tool's description is Ryuzi's own. The recorded error texts are short functional texts and are kept.

The token count of a file is a request to the Provider's route. The recording is the Anthropic Messages route's `count_tokens` request, compared exactly as sent (the fixture's `ryuziDifference.decided`). What a route without that request does is not decided by any ADR (the fixture's `ryuziDifference.open`), so this ticket builds the check for the Anthropic Messages route only.

## Interfaces

Consumes (exists at this ticket's base):
- Read's size limit, its `allow_large` input and the error texts for a file over the size limit (`crates/ryuzi-engine/src/application/tools/read.rs`, existing).
- The Provider's token count for the Anthropic Messages route (`count_tokens` of the Provider port in `crates/ryuzi-engine/src/application/chat.rs`, existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference is recorded as fixtures, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, in these cases: (a) a Read of a PDF with `pages` set to a range, to a single page, to an inverted range, to a range past the end, to text that is not a range, and to a blank string, with `pdftoppm` absent; (b) a text file whose token count the mock answers above `CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS`, with and without `allow_large`, and with the variable unset; (c) a notebook over the size limit with `offset` and `limit` absent, inside its cells and past its end, and a small notebook with both; (d) a text file in UTF-16, little and big end first, with and without a byte-order mark, and one of an odd length; (e) a damaged PNG read alone, and beside a good one in the same reply. Each fixture states the result text, `is_error` and the Provider requests the run sent. The PDF page limit variables are not recorded, for the reason above. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a PDF and a `pages` input, when the print run decides the call, then the Read tool's input schema lists `pages` as an optional string, and the result equals the recording for each case of AC1 (a). A blank `pages` counts as not given, as the comparator's schema treats it. The comparison covers the key, its type and the result text, and leaves the tool's description out. Until page rendering is built, a `pages` call returns the recorded error also where `pdftoppm` is found on the path, and AC7 names that as a gap. Verify: a test at the print seam compares the fixtures and the key and type in the request's tool list.
- [ ] AC3 Given a file whose token count is over `RYUZI_FILE_READ_MAX_OUTPUT_TOKENS` on the Anthropic Messages route, then the result is the error of the recording, with and without `allow_large`, and the `count_tokens` request equals the recording's. Given the variable unset or not above 0, then the default limit applies as recorded. Given `CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS` set and `RYUZI_FILE_READ_MAX_OUTPUT_TOKENS` unset, then the result is unchanged. Verify: a test at the print seam compares the fixtures, and a unit test covers the `CLAUDE_` name.
- [ ] AC4 Given a notebook that is too large to read whole, then a Read with `offset` and `limit` returns the recorded cells with the recorded words about the rest, and one without them is refused or cut as recorded. Given a small notebook, then `offset` and `limit` act as recorded. Verify: a test at the print seam compares the fixtures.
- [ ] AC5 Given a UTF-16 file, then Read returns its text, or the recorded answer where the reference does not take it for text. Verify: a test at the print seam compares the fixtures.
- [ ] AC6 Given the damaged PNG of case (e), then the call is answered as recorded, no request holds the damaged picture, and the good one stays. Verify: a test at the print seam compares the requests.
- [ ] AC7 The ledger row of R11 in `ledger.md` has the state `partial`, with the new tests as proof and a gap that names these items: a `pages` call when `pdftoppm` is found on the path (page rendering), the two PDF page limit variables, the token limit on Provider routes other than Anthropic Messages, and the picture items that the gap names today (the recorded 2600x2000 case that no test replays, the bytes of a scaled picture, one limit for every Model and the lossless WebP of ADR 0095). The reason for the two about PDF pages is that the harness has no `pdftoppm` or `pdfinfo` and may not install them. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Edge cases to pin

- A picture that the user sends while the Model works can be opened by Read and by a sub-agent, where its path was told to them. 2.1.347 mended that in the reference.
- Reading the first 10 pages of a long PDF (2.1.347) belongs to page rendering, which stays a gap.

## Scope

Owns: tools/read.
Touches shared: none.
Out of scope: the prompt for a read outside the working directories (16), page rendering, and the PDF page limits.

## Open questions

None.
