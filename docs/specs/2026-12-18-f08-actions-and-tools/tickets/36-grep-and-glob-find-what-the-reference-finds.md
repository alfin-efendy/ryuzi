---
id: f08-actions-and-tools/36
type: story
title: "Grep and Glob find what the reference finds"
status: ready-for-agent
blocked_by: []
covers: [R14, R15]
areas: [tools/search-results]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 36: Grep and Glob find what the reference finds

## Outcome

Grep finds a match at the end of a line in a file with CRLF line ends, both tools find `src/*.ts` in a folder below the working directory, a Session folder that is gone is named, and an installed `rg` is used where the variable asks for it. Demo path: search `foo$` in a file that Notepad saved.

## Why

Two faults of 2.1.337 are in Ryuzi's code, and two variables are not read. Spec: f08-actions-and-tools R14, R15.

- Line ends. Ryuzi tests each line with its CR (`matching_lines` in `crates/ryuzi-engine/src/adapters/output/search.rs`), so `foo$` misses a line that ends in CRLF. 2.1.346 mended "Grep missing matches at the end of a line in files with Windows (CRLF) line endings".
- Patterns below the working directory. Ryuzi reads a pattern with a slash from the working directory, also when `path` names a folder inside it (`search_base` in `crates/ryuzi-engine/src/application/tools/run.rs`), so `src/*.ts` finds nothing in `packages/a`. 2.1.352 mended this on Windows.
- A missing folder. A given `path` that does not exist is named already. Without one, a Session folder that was removed gives "No files found". 2.1.353 mended both, and names a network or WSL folder too.
- `USE_BUILTIN_RIPGREP` set to false runs the `rg` that is on `PATH` (`chunk-t5nda36a.js`, and 2.1.352 names `USE_BUILTIN_RIPGREP=0`). `EMBEDDED_SEARCH_TOOLS` takes Glob and Grep out of the offer (`chunk-19h2agpx.js`).

- The number of files. Glob lists at most 100 files. 2.1.347 "finds up to 500 files at once" on Bedrock, Vertex and Foundry and with telemetry off. Ryuzi takes the higher number for every Provider (ADR 0106).

The two variables carry no `CLAUDE_` prefix and keep their names ([ADR 0004](../../../adr/0004-own-profile-and-environment-namespace.md)).

## Interfaces

Consumes (exists at this ticket's base):
- Ryuzi's own search, its variables and its deadline (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference build 2.1.358 is recorded under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` as tests/fixtures/context/search-line-ends-and-folders-print.json: `foo$` and `^foo$` in a CRLF file, in an LF file and in a mixed one, in each output mode, with `-o` and with `multiline`; Glob and Grep's `glob` with `src/*.ts`, `*.ts`, `./src/*.ts` and `**/*.ts`, with `path` absent, set to a folder below the working directory and set to a folder outside it; a Session whose folder is removed between two calls; a `path` on a share that does not answer; `USE_BUILTIN_RIPGREP` at `0` with a stub `rg` on the path that writes down its arguments, and with none on the path; `EMBEDDED_SEARCH_TOOLS` set; and Glob in a folder of 101, 500 and 501 files. Each case records the result text and the tools that the request offers. A command that really runs is recorded outside the harness sandbox, as `TASK-HEADER.md` describes. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build.
- [ ] AC2 Given the patterns with `$` and `^`, then Grep finds the recorded lines in each output mode and prints them without the CR. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given each glob and each `path`, then Glob and Grep find the recorded files. Verify: a test at the print seam compares the fixture, and the tests of `tests/fixtures/context/glob-tool-results-print.json` and `tests/fixtures/context/grep-tool-results-print.json` stay green where 2.1.358 did not change the case.
- [ ] AC4 Given a Session folder that is gone, then both tools name it as recorded and do not answer that nothing was found. Verify: a test at the print seam.
- [ ] AC5 Given `USE_BUILTIN_RIPGREP` false and an `rg` on the path, then that program runs, the results equal the recording, and the `Read` deny rules still hide files. Without one on the path, then Ryuzi searches itself. Verify: a test at the print seam with a stub.
- [ ] AC6 Given `EMBEDDED_SEARCH_TOOLS`, then the request offers Glob and Grep or leaves them out as recorded. Verify: a test at the print seam reads the tool list.
- [ ] AC7 Given more files than the recorded limit, then Glob lists as many as the recording and says that it cut the list, as recorded. Verify: a test at the print seam compares the fixture.
- [ ] AC8 The ledger rows of R14 and R15 have the state `delivered` with the new tests as proof and no gap. `make docs-index` has been run. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Edge cases to pin

- A search that its deadline stops says that its result is partial, as today.
- 2.1.354 mended searches that failed with "Refusing to search" under a relative `Read` deny rule. Ryuzi has no such refusal: it leaves the denied files out of the result.

## Scope

Owns: tools/search-results.
Touches shared: none.
Out of scope: the other variables of both tools (06, done), and the macOS form of an online-only file.

## Open questions

None.
